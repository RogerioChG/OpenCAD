// Authorized WDP source acquisition. No OPFS staging, SQLite, or basename lookup.
const WDP_LIMIT = 512 * 1024, SOURCE_LIMIT = 256, RAW_LIMIT = 64 * 1024 * 1024;
const selections = new Map();
const encoder = new TextEncoder();
async function digest(bytes) {
  return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes)),byte=>byte.toString(16).padStart(2,'0')).join('');
}
function relative(path) {
  if (typeof path !== 'string' || !path || encoder.encode(path).length > 4096 ||
      /[\\:\x00-\x1f]/.test(path) || path.split('/').some(p => !p || p === '.' || p === '..')) {
    throw new Error(`Unsafe WDP source path: ${String(path)}`);
  }
  return path;
}
function active(token) {
  const selection = selections.get(token);
  if (!selection) throw new Error('WDP source selection expired or was released');
  return selection;
}
async function bounded(file, maxBytes, path) {
  if (!Number.isSafeInteger(file.size) || file.size < 0 || file.size > maxBytes) {
    throw new Error(`WDP source exceeds byte budget: ${path}`);
  }
  const bytes = new Uint8Array(await file.arrayBuffer());
  if (bytes.length > maxBytes || bytes.length !== file.size) throw new Error(`WDP source size changed while reading: ${path}`);
  return Array.from(bytes);
}
export async function registerWdpFiles(files, selectedWdpPath) {
  const byPath = new Map(), folded = new Set();
  for (const file of files) {
    const path = relative(file.webkitRelativePath);
    if (path.split('/').at(-1) !== file.name) throw new Error(`Inconsistent selected WDP file path: ${path}`);
    const key = path.toLowerCase();
    if (folded.has(key)) throw new Error(`Ambiguous selected WDP source path: ${path}`);
    folded.add(key); byPath.set(path, file);
  }
  for (const path of byPath.keys()) {
    const parts = path.split('/'); parts.pop();
    while (parts.length) {
      if (folded.has(parts.join('/').toLowerCase())) throw new Error(`WDP file/directory path conflict: ${path}`);
      parts.pop();
    }
  }
  const candidates = [...byPath.keys()].filter(path => path.toLowerCase().endsWith('.wdp')).sort();
  if (!candidates.length) throw new Error('Select a directory containing a WDP and its referenced files');
  const path = selectedWdpPath === undefined
    ? (candidates.length === 1 ? candidates[0] : undefined) : relative(selectedWdpPath);
  if (!path || !candidates.includes(path)) throw new Error(`Choose one WDP explicitly from: ${candidates.join(', ')}`);
  const bytes = await bounded(byPath.get(path), WDP_LIMIT, path);
  const token = crypto.randomUUID();
  const base = path.slice(0, path.lastIndexOf('/') + 1);
  selections.set(token, { byPath, base, captured: new Map(), total: bytes.length, queue: Promise.resolve() });
  return { token, name: byPath.get(path).name.replace(/\.wdp$/i, ''), wdp_path: path, bytes };
}
export function readWdpSource(token, path, maxBytes) {
  let selection;
  try { selection = active(token); } catch (error) { return Promise.reject(error); }
  const result = selection.queue.then(async () => {
    if (active(token) !== selection) throw new Error('WDP source selection was replaced');
    relative(path);
    if (!Number.isSafeInteger(maxBytes) || maxBytes < 0 || maxBytes > RAW_LIMIT) throw new Error('Invalid WDP source byte budget');
    const file = selection.byPath.get(selection.base + path);
    if (!file) throw Object.assign(new Error(`Authorized WDP source is missing: ${path}`), { code: 'wdp_source_missing' });
    const known = selection.captured.has(path);
    if (!known && selection.captured.size >= SOURCE_LIMIT) throw new Error('WDP source count exceeds 256');
    const captured = selection.captured.get(path);
    const remaining = RAW_LIMIT - selection.total + (known ? captured.size : 0);
    const bytes = await bounded(file, Math.min(maxBytes, remaining), path);
    active(token); // Revocation while arrayBuffer was pending must reject too.
    const hash = await digest(new Uint8Array(bytes));
    active(token);
    if (known && (bytes.length !== captured.size || hash !== captured.hash)) throw new Error(`Captured WDP source changed: ${path}`);
    if (!known) { selection.captured.set(path, {size:bytes.length,hash}); selection.total += bytes.length; }
    return bytes;
  });
  selection.queue = result.catch(() => {});
  return result;
}
export function releaseWdpSources(token) { selections.delete(token); }

export async function pickWdpSources() {
  const input = document.createElement('input');
  if (!('webkitdirectory' in input) || !('oncancel' in input)) throw new Error('This browser cannot select a WDP directory with relative paths and cancellation; use a supported directory picker');
  input.type = 'file'; input.multiple = true; input.webkitdirectory = true; input.hidden = true;
  (document.body ?? document.documentElement).append(input);
  try {
    const files = await new Promise((resolve, reject) => {
      input.addEventListener('change', () => resolve(Array.from(input.files ?? [])), { once: true });
      input.addEventListener('cancel', () => resolve([]), { once: true });
      try { input.click(); } catch (error) { reject(error); }
    });
    return files.length ? await registerWdpFiles(files) : null;
  } finally { input.remove(); }
}
