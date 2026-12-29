// Authenticated browser side panels share the connection's request ID sequence.
export function panelsUi({ state, $, mkBtn, esc, wasm, showGlobalError }) {
  // --- Files ---

  async function requestFilesList() {
    if (!state.filesStream) return;
    state.files = [];
    const requestId = state.reqSeq++;
    state.filesRequest = requestId;
    await state.filesStream.send(wasm.encode_files_json(JSON.stringify({ List: { request_id: requestId } })));
  }

  function handleFilesFrame(frame) {
    if (frame.Listing && frame.Listing.request_id === state.filesRequest) {
      state.files.push(...frame.Listing.files);
      if (frame.Listing.done) renderFiles();
    } else if (frame === 'Resync' || frame.Upsert || frame.Removed) {
      requestFilesList().catch((e) => showGlobalError(e.message));
    } else if (frame.Error) {
      showGlobalError(frame.Error.message);
    }
  }

  function renderFiles() {
    const list = $('files-list');
    list.innerHTML = '';
    if (!state.files.length) {
      list.innerHTML = '<div class="dim">No shared files yet.</div>';
      return;
    }
    for (const { meta: f } of state.files) {
      const row = document.createElement('div');
      row.className = 'row';
      const kb = Math.max(1, Math.round((f.byte_len || 0) / 1024));
      row.innerHTML = `<span class="grow">${esc(f.filename)} <span class="dim">(${kb} KiB)</span></span>`;
      if (state.mediaToken) {
        const a = document.createElement('a');
        a.className = 'btn small';
        a.textContent = 'Open';
        a.href = `/api/media/${encodeURIComponent(f.media_id)}?token=${encodeURIComponent(state.mediaToken)}`;
        a.target = '_blank';
        row.append(a);
      }
      list.append(row);
    }
  }

  // --- Music Bot Panel ---

  function handleBotPanelFrame(frame) {
    if (frame.Error || frame.Reply?.response?.Failed) {
      showGlobalError((frame.Error || frame.Reply.response.Failed).message);
    } else if (frame.Snapshot) {
      state.botPanels.clear();
      for (const entry of frame.Snapshot.panels) {
        state.botPanels.set(entry.bot_session_id, entry.panel);
      }
      renderBotPanels();
    } else if (frame.Updated) {
      state.botPanels.set(frame.Updated.bot_session_id, frame.Updated.panel);
      renderBotPanels();
    } else if (frame.Removed) {
      state.botPanels.delete(frame.Removed.bot_session_id);
      renderBotPanels();
    }
  }

  function renderBotPanels() {
    const el = $('music-panels');
    el.innerHTML = '';
    if (state.botPanels.size === 0) {
      el.innerHTML = '<div class="dim">No music bot panel active.</div>';
      return;
    }
    for (const [botSid, panel] of state.botPanels.entries()) {
      const card = document.createElement('div');
      card.className = 'panel col';
      const music = panel.Music;
      if (!music) continue;
      const title = music.current?.title || `Bot #${botSid}`;
      card.innerHTML = `<strong>${esc(title)}</strong><div class="dim">${esc(music.status)}</div>`;
      const actions = document.createElement('div');
      actions.className = 'row';
      for (const [label, action] of [
        music.status === 'Playing' ? ['Pause', 'Pause'] : ['Play', 'Resume'],
        ['Skip', 'Next'],
        ['Stop', 'Stop'],
      ]) {
        actions.append(
          mkBtn(label, 'small', () =>
            state.botStream?.send(
              wasm.encode_bot_panel_json(
                JSON.stringify({
                  Request: {
                    request_id: state.reqSeq++,
                    bot_session_id: botSid,
                    request: { Music: action },
                  },
                }),
              ),
            ),
          ),
        );
      }
      card.append(actions);
      el.append(card);
    }
  }

  return { requestFilesList, renderFiles, handleFilesFrame, handleBotPanelFrame };
}
