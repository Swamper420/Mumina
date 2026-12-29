// Run from the repository root with node --test apps/web/tests/panels.test.mjs (Node 22+).
import test from 'node:test';
import assert from 'node:assert/strict';
import { panelsUi } from '../js/panels.js';

function setup() {
  const list = { rows: [], append(...rows) { this.rows.push(...rows); }, set innerHTML(_) { this.rows = []; } };
  globalThis.document = { createElement: () => ({ append() {} }) };
  const sent = [];
  const state = {
    channels: [{ id: 1, name: 'lobby' }],
    filesStream: { send: async (json) => sent.push(JSON.parse(json).List.request_id) },
    reqSeq: 1,
  };
  const errors = [];
  const ui = panelsUi({
    state, $: () => list, mkBtn: null, esc: (s) => s, wasm: { encode_files_json: (json) => json },
    showGlobalError: (e) => errors.push(e),
  });
  return { ui, list, sent, errors };
}

const folder = (folder_id, parent_id, name) => ({ folder_id, parent_id, name, channel_id: 1 });
const file = (filename, folder_id, in_library = true) => (
  { meta: { media_id: filename, filename, byte_len: 2048 }, channel_id: 1, folder_id, in_library });
const text = (row) => row.textContent ?? row.innerHTML.replace(/<[^>]+>/g, '');

test('files are listed by folder', async () => {
  const { ui, list, sent } = setup();
  await ui.requestFilesList();
  const request_id = sent[0];
  ui.handleFilesFrame({ Folders: { request_id, folders: [folder(1, null, 'Trip'), folder(3, 1, 'Day 10')] } });
  ui.handleFilesFrame({ Folders: { request_id, folders: [folder(2, 1, 'Day 2')] } });
  ui.handleFilesFrame({ Listing: { request_id, files: [file('c.jpg', 3), file('b.jpg', 2)], done: false } });
  ui.handleFilesFrame({ Listing: { request_id, files: [file('a.txt', null), file('chat.png', null, false)], done: true } });
  assert.deepEqual(list.rows.map(text), [
    '#lobby', 'a.txt (2 KiB)',
    '#lobby / Posted in chat', 'chat.png (2 KiB)',
    '#lobby / Trip / Day 2', 'b.jpg (2 KiB)',
    '#lobby / Trip / Day 10', 'c.jpg (2 KiB)',
  ]);
});

test('many changes at once list again once', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { ui, sent, errors } = setup();
  await ui.requestFilesList();
  for (let i = 0; i < 50; i += 1) ui.handleFilesFrame({ Upsert: file(`${i}`, null) });
  ui.handleFilesFrame({ FolderUpsert: folder(1, null, 'Trip') });
  ui.handleFilesFrame('Resync');
  assert.equal(sent.length, 1);
  t.mock.timers.tick(300);
  assert.equal(sent.length, 2);
  assert.deepEqual(errors, []);
});
