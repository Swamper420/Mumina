# ADR 0010 — Shared Files library (protocol v5 compatible)

- **Status:** Accepted, extended by [ADR 0023](0023-folders-in-shared-files.md) (folders)
- **Date:** 2026-12-10

## Context

Users want to share files with each other and look through everything that was shared: images,
videos, songs and documents. Until now, files only existed as chat attachments, which you could
find again only by scrolling through each channel's history. Constraints:

- **No protocol break:** v0.5.0 already forced every server, client and bot to update.
  `PROTOCOL_VERSION` must match exactly, and voice datagrams carry it, so a v6 bump would
  disconnect every older bot again.
- **Reuse what exists:** encrypted chunked media blobs, `MediaUpload`/`MediaDownload`, the native
  lightbox and attachment player.
- **Small groups:** a few thousand files at most, so the whole list fits in memory on the client.

## Decision

1. **A new stream kind, not a new protocol version.** `StreamKind::Files = 0x05` carries CBOR
   `FilesFrame`s. Older clients never open it. An older server drops the unknown stream kind, and
   the new client reports `SharedFilesStatus::Unsupported` ("update the server") instead of
   failing.
2. **One list for library files and chat files.** The attachments table gains a `library` flag.
   A file is listed while it is in the library or a live chat message carries it. Every file
   keeps the channel it was uploaded to, which acts as its folder. Library uploads use the
   ordinary `MediaUpload` stream followed by `AddToLibrary`, so upload limits, quotas and
   at-rest encryption are unchanged.
3. **Server-pushed changes.** The store owns a `tokio::sync::broadcast` change feed. Inserting or
   deleting a message with an attachment, and every library operation, sends `Upsert` or
   `Removed` after the commit. A deleted channel, or a stream that lags behind the feed, gets
   `Resync` and lists again. The client buffers changes that arrive during a listing and applies
   them after the last page, so a change is never overwritten by an older page.
4. **Uploader or admin.** Only the uploader or a server admin may publish, rename or remove a
   file (`can_manage_shared_file`, enforced by the server). Everyone connected may list and
   download, as with chat attachments today.
5. **Removal semantics.** Removing a file from the library clears `library` if a live chat message
   still carries it, so chat history never loses an attachment. Otherwise the row and the
   encrypted blob are deleted. Attachments of deleted chat messages are still never
   garbage-collected, because bots reuse `media_id`s (the music bot's thumbnails).
   *Extended after v10.0.0, see the amendment below.*
6. **Renames are for library files only.** A chat attachment's name is part of what its sender
   posted. A rename re-encrypts the stored filename under a fresh nonce.
7. **Desktop: its own window.** `FilesWindow` is a frameless Slint window like Draw & Guess, with
   a channel filter, Images/Videos/Audio/Files categories, search, sorting, a grid or list
   view and a details pane. Thumbnails are downloaded lazily, at most three at once, into a
   bounded cache.

## Consequences

- Servers must be updated to offer the library. Clients and bots built before it are not
  affected.
- The library counts towards `max_media_storage_bytes` like any other upload.
- Rename and remove act on the shared server copy. Anything already downloaded stays on other
  people's disks.
- The `is_bot` flag of `known_peers` is now persisted, so the list can mark files uploaded by
  bots.

## Amendment (after v10.0.0): deleting files that are posted in chat

Files that were only posted in chat could not be deleted from Files by anybody, not even by an admin.
The button was greyed out, and the server refused.

- `FilesFrame::Remove` has a `from_chat` flag. With it, the server deletes the file from the library
  and from every message that carries it. The uploader or an admin may do this, whoever posted the
  message. A message that has text or other attachments stays, and one with nothing left in it is
  deleted. Everyone's chat is updated at once.
- Files lists the same picture once, however often it was uploaded, so all posts of it that the person
  may delete go together.
- Without the flag nothing changed: a library file that is also in chat stays there. The dialog offers
  *Also delete from the chat*.
- What a bot uploaded leaves the list and the chat, but its content is kept, because the bot may post
  the same `media_id` again.
- The flag is `#[serde(default)]` and needs no new protocol version. Servers up to v10.0.0 ignore it
  and answer that the file is not in the library.
