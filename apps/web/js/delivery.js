// In-memory only. Retry the original post, including its idempotency key and uploaded media ID.
import { FrameReader, STREAM_KIND } from './transport.js';

const SLICE_BYTES = 64 * 1024;
const TIMEOUT_MS = 30_000;

export class Outbox {
  constructor(wasm, changed) {
    this.wasm = wasm;
    this.changed = changed;
    this.drafts = new Map();
    this.items = new Set();
  }

  draft(channel) {
    if (!this.drafts.has(channel)) this.edit(channel, '', null);
    return this.drafts.get(channel);
  }

  edit(channel, text, reply) {
    // Object identity distinguishes edits, even when the new text matches an old draft.
    this.drafts.set(channel, { text, reply });
  }

  stage(channel, file) {
    const draft = this.draft(channel);
    const existing = [...this.items].find((item) => item.draft === draft);
    if (existing) return existing;
    const body = draft.text.trim();
    if (!body && !file) return;
    const post = {
      client_id: Array.from(this.wasm.new_client_msg_id()),
      channel_id: channel,
      body,
      attachment_ids: [],
      reply_to: draft.reply?.id ?? null,
      mentions: [],
    };
    const item = { draft, post, file, filename: file?.name, attempts: new Set() };
    this.items.add(item);
    // Nothing in the composer belongs to a bare file, so the next one starts from a new draft.
    if (!body && !draft.reply) this.drafts.delete(channel);
    return item;
  }

  async deliver(item, transport, requestId, send) {
    if (!item || item.controller || !this.items.has(item)) return;
    item.error = '';
    const controller = item.controller = new AbortController();
    this.changed();
    try {
      if (item.file) {
        const id = await uploadFile(this.wasm, transport, item.file, item.post.channel_id, controller.signal);
        if (controller.signal.aborted) return;
        item.post.attachment_ids = [id];
        item.file = null;
        this.changed();
      }
      item.attempts.add(requestId);
      item.timer = setTimeout(() => this.fail(item, 'Delivery unconfirmed'), TIMEOUT_MS);
      await send({ SendMessage: { request_id: requestId, post: item.post } });
    } catch (error) {
      if (!controller.signal.aborted) this.fail(item, error.message || String(error));
    }
  }

  receipt(frame) {
    const requestId = (frame.Committed || frame.Error)?.request_id;
    const item = [...this.items].find((x) => x.attempts.has(requestId));
    if (!item) return false;
    if (frame.Committed) {
      const channel = item.post.channel_id;
      if (this.drafts.get(channel) === item.draft) this.drafts.delete(channel);
      this.discard(item);
    } else if (requestId === [...item.attempts].at(-1)) {
      this.fail(item, frame.Error.message || 'Rejected');
    }
    return true;
  }

  fail(item, error) {
    clearTimeout(item.timer);
    item.controller?.abort();
    item.controller = null;
    item.error = error;
    this.changed();
  }

  disconnect() {
    for (const item of this.items) {
      if (item.controller) this.fail(item, 'Disconnected');
    }
  }

  discard(item) {
    clearTimeout(item.timer);
    item.controller?.abort();
    this.items.delete(item);
    this.changed();
  }
}

async function hashFile(wasm, file, signal) {
  const hasher = new wasm.UploadHasher();
  try {
    for (let offset = 0; offset < file.size; offset += SLICE_BYTES) {
      const bytes = await file.slice(offset, offset + SLICE_BYTES).arrayBuffer();
      signal.throwIfAborted();
      hasher.update(new Uint8Array(bytes));
    }
  } catch (error) {
    hasher.free();
    throw error;
  }
  return Array.from(hasher.finish());
}

export async function uploadFile(wasm, transport, file, channel, signal) {
  const init = {
    options: { library: false, details: { modified_ms: file.lastModified || null, dimensions: null, duration_ms: null } },
    channel_id: channel,
    filename: file.name,
    mime_type: file.type || 'application/octet-stream',
    byte_len: file.size,
    content_sha256: await hashFile(wasm, file, signal),
    chunk_size: SLICE_BYTES,
    resume_upload_id: null,
  };
  signal.throwIfAborted();
  let resolveResponse, rejectResponse, ended;
  const reader = new FrameReader((payload) => resolveResponse?.(payload));
  const stream = await transport.openStream(
    STREAM_KIND.MediaUploadChunked,
    (chunk) => reader.push(chunk),
    (err) => {
      ended = err || new Error('Upload stream closed');
      rejectResponse?.(ended);
    },
  );

  // Install the waiter *before* writing. A fast peer can reply before the write resolves.
  async function exchange(bytes) {
    signal.throwIfAborted();
    if (ended) throw ended;
    const response = new Promise((resolve, reject) => {
      resolveResponse = resolve;
      rejectResponse = reject;
    });
    const abort = () => rejectResponse(signal.reason);
    signal.addEventListener('abort', abort);
    const timer = setTimeout(() => rejectResponse(new Error('Upload timed out')), TIMEOUT_MS);
    try {
      stream.send(bytes).catch(rejectResponse);
      return await response;
    } finally {
      clearTimeout(timer);
      signal.removeEventListener('abort', abort);
      resolveResponse = rejectResponse = null;
    }
  }

  try {
    const response = await exchange(wasm.encode_upload_init_json(JSON.stringify(init)));
    const { Ready, Deduplicated, Err } = JSON.parse(wasm.decode_upload_init_response(response));
    if (Deduplicated) return Deduplicated.media_id;
    if (!Ready) throw new Error(Err?.reason || 'Upload rejected');
    const size = Ready.chunk_size;
    let offset = Ready.next_offset;
    if (!Number.isInteger(size) || size <= 0 || size > 4 * 1024 * 1024 ||
        !Number.isSafeInteger(offset) || offset < 0) throw new Error('Invalid upload parameters');
    while (offset < file.size) {
      signal.throwIfAborted();
      const slice = new Uint8Array(await file.slice(offset, offset + size).arrayBuffer());
      const header = wasm.encode_upload_chunk_header_json(JSON.stringify({
        offset, len: slice.length, chunk_sha256: Array.from(wasm.sha256_bytes(slice)),
      }));
      const bytes = new Uint8Array(header.length + slice.length);
      bytes.set(header);
      bytes.set(slice, header.length);
      const ack = JSON.parse(wasm.decode_upload_chunk_ack(await exchange(bytes)));
      if (ack.Complete) return ack.Complete.media_id;
      if (ack.Accepted?.next_offset !== offset + slice.length || !slice.length) {
        throw new Error(ack.Err?.reason || 'Unexpected upload offset');
      }
      offset = ack.Accepted.next_offset;
    }
    throw new Error('Upload ended without a receipt');
  } finally {
    stream.close().catch(() => {});
  }
}
