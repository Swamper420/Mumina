import { sameId } from './admin.js';
import { Outbox } from './delivery.js';

export function chatUi({ state, $, mkBtn, esc, wasm, showGlobalError, admin }) {
  // The WebSocket transport learns the current certificate during its handshake.
  const boxes = new Map();
  let outbox = null;
  let messages = [];
  let latestRequest = null;
  let isTailRequest = false;
  let live = false;
  let following = true;
  let unseen = 0;
  let confirmed = 0;
  let pending = 0;
  let markTimer;
  const list = $('chat-messages');
  const input = $('chat-input');

  function connect() {
    const cert = state.transport?.certSha256 || state.serverInfo.cert_sha256;
    const key = JSON.stringify([Array.from(cert), state.accountId, state.fingerprint]);
    if (!boxes.has(key)) boxes.set(key, new Outbox(wasm, renderDraft));
    outbox = boxes.get(key);
    select(state.selectedChannelId);
  }

  function disconnect() {
    clearTimeout(markTimer);
    outbox?.disconnect();
    outbox = null;
    messages = [];
    live = false;
    list.replaceChildren();
    $('chat-outbox').replaceChildren();
    input.value = '';
    $('reply-preview').textContent = '';
    $('chat-search-in').value = '';
  }

  function select(id) {
    clearTimeout(markTimer);
    confirmed = pending = unseen = 0;
    state.selectedChannelId = id;
    messages = [];
    list.replaceChildren();
    $('chat-search-in').value = '';
    input.disabled = id == null;
    renderDraft();
    historyPage();
  }

  function renderDraft() {
    if (!outbox) return;
    const channel = state.selectedChannelId;
    const draft = outbox.draft(channel);
    if (input.value !== draft.text) input.value = draft.text;
    const reply = draft.reply;
    $('reply-bar').classList.toggle('hidden', !reply);
    $('reply-preview').textContent = reply ? `Replying to ${reply.sender_nickname}: ${reply.body.slice(0, 48)}` : '';
    const queue = $('chat-outbox');
    queue.replaceChildren();
    for (const item of outbox.items) {
      if (item.post.channel_id !== channel) continue;
      const row = document.createElement('div');
      row.className = 'row';
      const text = document.createElement('span');
      text.className = 'grow';
      const status = item.error || (item.file ? 'Uploading…' : 'Sending…');
      text.textContent = [status, item.filename, item.post.body.slice(0, 64)].filter(Boolean).join(' · ');
      row.append(text);
      if (item.error) row.append(mkBtn('Retry', 'small primary', () => deliver(item)),
        mkBtn('Dismiss', 'small', () => outbox.discard(item)));
      queue.append(row);
    }
  }

  function replyTo(reply) {
    outbox.edit(state.selectedChannelId, input.value, reply);
    renderDraft();
  }

  async function sendChat(frame) {
    if (!state.chatStream) throw new Error('Chat stream closed');
    await state.chatStream.send(wasm.encode_chat_json(JSON.stringify(frame)));
  }

  function deliver(item) {
    if (!state.chatStream) return showGlobalError('Chat unavailable. Reconnect and retry.');
    return outbox.deliver(item, state.transport, state.reqSeq++, sendChat);
  }

  function submit(file) {
    if (!outbox || state.selectedChannelId == null) return;
    if (!state.chatStream) return showGlobalError('Waiting for chat to connect. Try again shortly.');
    if (file && (file.size === 0 || file.size > state.maxUploadBytes)) {
      return showGlobalError('The file is empty or exceeds this server’s upload limit.');
    }
    const item = outbox.stage(state.selectedChannelId, file);
    if (file && item?.file !== file) return showGlobalError('This draft is already queued. Edit the message or dismiss the previous send.');
    if (item) {
      deliver(item);
      if (document.activeElement === input) input.select();
    }
  }

  function historyPage(query = { Before: null }) {
    const channel = state.selectedChannelId;
    const name = state.channels.find((c) => c.id === channel)?.name;
    $('chat-channel-title').textContent = name ? `# ${name}` : 'No channel';
    live = false;
    latestRequest = state.reqSeq++;
    if (channel == null || !state.chatStream) return updateJump();
    const id = latestRequest;
    isTailRequest = 'Before' in query;
    if (isTailRequest) $('chat-search-in').value = '';
    following = isTailRequest;
    sendChat({ FetchHistory: { request_id: id, channel_id: channel, query, limit: 32 } })
      .catch((e) => { if (latestRequest === id) showGlobalError(e.message); });
  }

  function handle(frame) {
    if (frame.Committed || frame.Error) {
      if (!outbox?.receipt(frame) && frame.Error) {
        showGlobalError(frame.Error.message);
        if (frame.Error.request_id == null) pending = 0;
        if (frame.Error.request_id === latestRequest) updateJump();
      }
      return;
    }
    const channel = state.selectedChannelId;
    if (frame.Social?.ReadState) {
      const cursor = frame.Social.ReadState.find((x) => x.channel_id === channel);
      if (cursor) {
        confirmed = Math.max(confirmed, cursor.last_read_message_id);
        if (confirmed >= pending) pending = 0;
      }
    } else if (frame.HistoryPage) {
      const page = frame.HistoryPage;
      if (page.request_id !== latestRequest || page.channel_id !== channel) return;
      live = isTailRequest;
      messages = page.messages;
      render(true);
    } else if (frame.MessageBroadcast) {
      const message = frame.MessageBroadcast;
      if (message.channel_id !== channel || messages.some((m) => m.id === message.id)) return;
      if (!live || !visible() || !following) unseen++;
      // Keep the user's old window intact. A jump fetches the latest page.
      if (live && !following && messages.length >= 200) live = false;
      if (live) {
        messages.push(message);
        list.append(messageRow(message));
        if (following) {
          if (messages.length > 200) {
            messages.shift();
            list.firstElementChild.remove();
          }
          list.scrollTop = list.scrollHeight;
        }
      }
      visibility();
    } else {
      const update = frame.MessageUpdated || frame.MessageDeleted || frame.Social?.Reactions || frame.PinChanged;
      if (!update || update.channel_id !== channel) return;
      const i = messages.findIndex((m) => m.id === (update.id ?? update.message_id));
      if (i < 0) return;
      if (frame.MessageDeleted) {
        messages.splice(i, 1);
        list.children[i].remove();
      } else {
        messages[i] = { ...messages[i], ...update };
        list.children[i].replaceWith(messageRow(messages[i]));
      }
      visibility();
    }
  }

  function visible() {
    return !document.hidden && document.hasFocus() && list.clientHeight > 0;
  }

  function visibility() {
    if (live && following && visible() && messages.length) {
      list.scrollTop = list.scrollHeight;
      const rect = list.lastElementChild.getBoundingClientRect();
      const bounds = $('app-view').getBoundingClientRect();
      if (rect.bottom > bounds.bottom + 1 || rect.bottom < bounds.top) return updateJump();
      unseen = 0;
      const id = messages.at(-1).id;
      if (id > Math.max(confirmed, pending)) {
        const channel = state.selectedChannelId;
        pending = id;
        clearTimeout(markTimer);
        markTimer = setTimeout(() => { pending = 0; }, 10_000);
        sendChat({ MarkRead: { channel_id: channel, last_read_message_id: id } })
          .catch(() => { if (channel === state.selectedChannelId && pending === id) pending = 0; });
      }
    }
    updateJump();
  }

  function updateJump() {
    const jump = $('btn-chat-latest');
    jump.classList.toggle('hidden', state.selectedChannelId == null || (live && following && !unseen));
    jump.textContent = unseen ? `${unseen} new · Jump to latest` : 'Jump to latest';
  }

  function render(reset = false) {
    const top = list.scrollTop;
    list.replaceChildren(...messages.map(messageRow));
    list.scrollTop = reset || following ? list.scrollHeight : top;
    visibility();
  }

  function wire() {
    $('btn-send-chat').onclick = () => submit();
    input.oninput = () => {
      const channel = state.selectedChannelId;
      outbox.edit(channel, input.value, outbox.draft(channel).reply);
    };
    input.onkeydown = (e) => {
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && !e.repeat) {
        e.preventDefault();
        submit();
      }
    };
    $('btn-cancel-reply').onclick = () => replyTo(null);
    $('btn-upload-chat').onclick = () => $('file-upload-chat').click();
    $('file-upload-chat').onchange = (e) => {
      const file = e.target.files?.[0];
      if (file) submit(file);
      e.target.value = '';
    };
    $('btn-chat-latest').onclick = () => historyPage();
    $('btn-chat-pins').onclick = () => historyPage({ Pinned: null });
    $('chat-search-in').onkeydown = (e) => {
      if (e.key !== 'Enter' || e.isComposing) return;
      const query = e.target.value.trim();
      historyPage(query ? { Search: { query, before: null } } : undefined);
    };
    list.onscroll = () => {
      if (!live || !list.clientHeight) return;
      following = list.scrollHeight - list.scrollTop - list.clientHeight <= 2;
      visibility();
    };
    $('app-view').addEventListener('scroll', visibility);
    list.addEventListener('load', visibility, true);
    list.addEventListener('loadedmetadata', visibility, true);
    window.addEventListener('focus', visibility);
    document.addEventListener('visibilitychange', visibility);
  }

  function askDelete(m) {
    const excerpt = m.body.trim().slice(0, 80);
    admin.ask({
      title: 'Delete Message',
      body: `Delete this message from ${m.sender_nickname} for everyone?${excerpt ? ` “${excerpt}”` : ''}`,
      confirm: 'Delete',
    }, () => {
      admin.close();
      sendChat({ DeleteMessage: { message_id: m.id } }).catch((e) => showGlobalError(e.message));
    });
  }

  function messageRow(m) {
    const el = document.createElement('div');
    el.className = 'msg';
    const time = new Date(m.created_at_unix_ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });

    if (m.reply) {
      const r = document.createElement('div');
      r.className = 'msg-reply';
      r.textContent = `↪ ${m.reply.author}: ${m.reply.excerpt || '(deleted)'}`;
      el.append(r);
    }

    const head = document.createElement('div');
    head.className = 'msg-head';
    head.innerHTML = `<span class="msg-author">${esc(m.sender_nickname)}${m.pinned ? ' 📌' : ''}</span><span class="dim">${time}</span>`;
    const replyBtn = mkBtn('Reply', 'small', () => replyTo(m));
    const actions = document.createElement('div');
    actions.className = 'row';
    actions.append(replyBtn);
    if (admin && (admin.isAdmin() || sameId(m.sender_pubkey, state.accountId))) {
      actions.append(mkBtn('Delete', 'small', () => askDelete(m)));
    }
    head.append(actions);
    el.append(head);

    const body = document.createElement('div');
    body.className = 'msg-body';
    body.textContent = m.body;
    el.append(body);

    if (m.attachments?.length && state.mediaToken) {
      const attWrap = document.createElement('div');
      attWrap.className = 'msg-attach';
      for (const att of m.attachments) {
        const url = `/api/media/${encodeURIComponent(att.media_id)}?token=${encodeURIComponent(state.mediaToken)}`;
        if (att.mime_type.startsWith('image/')) {
          const img = document.createElement('img');
          img.src = url;
          img.alt = att.filename;
          img.loading = 'lazy';
          attWrap.append(img);
        } else if (att.mime_type.startsWith('video/')) {
          const vid = document.createElement('video');
          vid.src = url;
          vid.poster = `/api/thumbnail/${encodeURIComponent(att.media_id)}?token=${encodeURIComponent(state.mediaToken)}`;
          vid.controls = true;
          vid.preload = 'none';
          vid.playsInline = true;
          attWrap.append(vid);
        } else if (att.mime_type.startsWith('audio/')) {
          const aud = document.createElement('audio');
          aud.src = url;
          aud.controls = true;
          aud.preload = 'none';
          attWrap.append(aud);
        } else {
          const a = document.createElement('a');
          a.href = url;
          a.className = 'btn small';
          a.textContent = `📎 ${att.filename}`;
          a.target = '_blank';
          a.rel = 'noopener noreferrer';
          attWrap.append(a);
        }
      }
      el.append(attWrap);
    }

    if (m.reactions?.length) {
      const rWrap = document.createElement('div');
      rWrap.className = 'msg-reactions';
      for (const rx of m.reactions) {
        const pill = document.createElement('span');
        pill.className = 'react-pill';
        pill.textContent = `:${rx.emoji}: ${rx.users.length}`;
        pill.onclick = () =>
          sendChat({
            SetReaction: {
              channel_id: m.channel_id,
              message_id: m.id,
              emoji: rx.emoji,
              selected: true,
            },
          }).catch((e) => showGlobalError(e.message));
        rWrap.append(pill);
      }
      el.append(rWrap);
    }
    return el;
  }

  return { connect, disconnect, handle, render, wire, select, visibility, historyPage };
}
