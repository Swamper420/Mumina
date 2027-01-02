// IndexedDB Ed25519 device key storage + JSON Export/Import + local preferences.
const DB_NAME = 'mumina-web-db';
const STORE = 'kv';
const KEY_SEED = 'device_ed25519_seed';

function openDb() {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, 1);
    req.onupgradeneeded = () => {
      if (!req.result.objectStoreNames.contains(STORE)) {
        req.result.createObjectStore(STORE);
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function idbGet(key) {
  const db = await openDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE, 'readonly');
    const req = tx.objectStore(STORE).get(key);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function idbSet(key, value) {
  const db = await openDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE, 'readwrite');
    tx.objectStore(STORE).put(value, key);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
}

export async function loadOrCreateDeviceSeed(wasm) {
  const existing = await idbGet(KEY_SEED);
  if (existing instanceof Uint8Array && existing.length === 32) {
    return existing;
  }
  const fresh = new Uint8Array(wasm.generate_device_key());
  await idbSet(KEY_SEED, fresh);
  return fresh;
}

export async function saveDeviceSeed(seed) {
  if (!(seed instanceof Uint8Array) || seed.length !== 32) {
    throw new Error('Device key must be 32 bytes');
  }
  await idbSet(KEY_SEED, seed);
}

export function exportSeedDownload(seed, fingerprint) {
  const payload = JSON.stringify(
    {
      format: 'mumina-device-key-v9',
      fingerprint,
      seed_hex: bytesToHex(seed),
    },
    null,
    2,
  );
  const blob = new Blob([payload], { type: 'application/json' });
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = 'mumina-device-key.json';
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 2000);
}

export async function parseImportedSeedFile(file) {
  const text = await file.text();
  const obj = JSON.parse(text);
  if (!obj || typeof obj.seed_hex !== 'string' || !/^[0-9a-fA-F]{64}$/.test(obj.seed_hex)) {
    throw new Error('Invalid Mumina device key file');
  }
  return hexToBytes(obj.seed_hex);
}

export function bytesToHex(bytes) {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

export function hexToBytes(hex) {
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

export function loadPrefs() {
  try {
    const prefs = JSON.parse(localStorage.getItem('mumina-prefs') || '{}');
    return prefs && typeof prefs === 'object' && !Array.isArray(prefs) ? prefs : {};
  } catch {
    return {};
  }
}

export function savePrefs(prefs) {
  try {
    localStorage.setItem('mumina-prefs', JSON.stringify(prefs));
  } catch {
    // The active tab still retains mute, deafen and gain choices in private browsing.
  }
}
