// Simulation of File System Access handles. This does not run a real browser.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import vm from 'node:vm';
import { webcrypto } from 'node:crypto';

const source = await readFile(new URL('../ocs-electrical-project.js', import.meta.url), 'utf8');
const missing = () => Object.assign(new Error('missing directory'), { name: 'NotFoundError' });
function file(text, size = Buffer.byteLength(text)) { return { type: 'file', text, size }; }
function dir(entries = {}) { return { type: 'directory', entries }; }

async function setup(tree, { absent = false, unavailable = false, storageError } = {}) {
  const calls = { directories: [], reads: [], textReads: [], mutations: [], sqlOpen: 0, sqlRequest: 0, sqlClose: 0 };
  function handle(node, path = '') {
    return {
      kind: node.type,
      async *entries() { for (const [name, child] of Object.entries(node.entries ?? {})) yield [name, handle(child, `${path}/${name}`)]; },
      async getDirectoryHandle(name, options) {
        calls.directories.push({ path: `${path}/${name}`, create: options?.create });
        if (options?.create) { calls.mutations.push('create directory'); throw new Error('read-only test'); }
        const child = node.entries?.[name];
        if (!child || child.type !== 'directory') throw missing();
        return handle(child, `${path}/${name}`);
      },
      async getFile() {
        calls.reads.push(path);
        return { size: node.size, async text() { calls.textReads.push(path); return node.text; }, async arrayBuffer() { throw new Error('list must use bounded manifest text only'); } };
      },
      async createWritable() { calls.mutations.push('write'); throw new Error('read-only test'); },
      async removeEntry() { calls.mutations.push('remove'); throw new Error('read-only test'); },
    };
  }
  const storage = { async getDirectory() {
    if (storageError) throw storageError;
    return handle(dir(absent ? {} : { 'opencad-electrical-projects': tree }));
  } };
  const context = vm.createContext({ navigator: unavailable ? {} : { storage }, TextEncoder, Uint8Array,
    crypto: webcrypto, structuredClone, console });
  const dependency = new vm.SourceTextModule(`export const ElectricalDatabase = globalThis.testDatabase;`, { context });
  context.testDatabase = { async open() {
    calls.sqlOpen++;
    return { async request() { calls.sqlRequest++; return true; }, async close() { calls.sqlClose++; } };
  } };
  const module = new vm.SourceTextModule(source, { context });
  await module.link(() => dependency);
  await module.evaluate();
  return { calls, request: request => module.namespace.projectRequest(request) };
}
const list = api => api.request({ op: 'list_projects' });
const plain = value => JSON.parse(JSON.stringify(value));

test('lists Unicode human names and homonyms in name/path order; invalid JSON remains visible', async () => {
  const api = await setup(dir({
    b: dir({ 'main.OCEP': file('{"name":"Painel ação"}'), 'drawing.dwg': file('do not read'), 'logical.db': file('do not read') }),
    a: dir({ 'main.ocep': file('{"name":"Painel ação"}'), 'first.ocep': file('{"name":"Alfa"}') }),
    nested: dir({ inner: dir({ 'broken.ocep': file('{bad JSON'), 'missing-name.ocep': file('{"name":42}') }) }),
    trash: dir({ 'recovery.zip': file('never read ZIP'), 'date:recovery.zip': file('unrelated names are not project paths') }),
  }));
  assert.deepEqual(plain(await list(api)), [
    ['opfs/a/first.ocep', 'Alfa'], ['opfs/nested/inner/broken.ocep', 'broken.ocep'],
    ['opfs/nested/inner/missing-name.ocep', 'missing-name.ocep'],
    ['opfs/a/main.ocep', 'Painel ação'], ['opfs/b/main.OCEP', 'Painel ação'],
  ]);
  assert.equal(api.calls.reads.length, 5);
  assert.ok(api.calls.reads.every(path => path.toLowerCase().endsWith('.ocep')));
  assert.deepEqual(api.calls.mutations, []);
  assert.ok(api.calls.directories.every(call => call.create === false));
  assert.equal(api.calls.sqlOpen, 0);
});

test('absent project directory returns empty without creating it; OPFS unavailable is explicit', async () => {
  const absent = await setup(dir(), { absent: true });
  assert.deepEqual(plain(await list(absent)), []);
  assert.deepEqual(absent.calls.mutations, []);
  assert.ok(absent.calls.directories.every(call => call.create === false));
  const unavailable = await setup(dir(), { unavailable: true });
  await assert.rejects(list(unavailable), /OPFS.*unavailable/i);
});

test('listing neither opens nor closes an already active SQLite service', async () => {
  const api = await setup(dir({ a: dir({ 'main.ocep': file('{"name":"Active"}') }) }));
  const query = { op: 'database', manifest: 'opfs/a/main.ocep', request: { op: 'exists', path: 'logical.db' } };
  await api.request(query);
  assert.equal(api.calls.sqlOpen, 1);
  assert.equal(api.calls.sqlRequest, 1);
  await list(api);
  assert.equal(api.calls.sqlOpen, 1);
  assert.equal(api.calls.sqlRequest, 1);
  assert.equal(api.calls.sqlClose, 0);
  await api.request(query);
  assert.equal(api.calls.sqlOpen, 1);
  assert.equal(api.calls.sqlRequest, 2);
  assert.deepEqual(api.calls.mutations, []);
});

test('root-level legacy manifest reports its filename and recovery direction without reading it', async () => {
  const api = await setup(dir({ 'legacy.OCEP': file('{"name":"Legacy"}') }));
  await assert.rejects(list(api), /legacy\.OCEP.*import.*package/i);
  assert.deepEqual(api.calls.reads, []);
  assert.equal(api.calls.sqlOpen, 0);
});

test('depth limit is explicit and does not silently omit nested projects', async () => {
  let tree = dir({ 'main.ocep': file('{"name":"Deep"}') });
  for (let i = 0; i < 9; i++) tree = dir({ child: tree });
  const api = await setup(tree);
  await assert.rejects(list(api), /depth.*limit/i);
  assert.equal(api.calls.sqlOpen, 0);
});

test('enumeration volume limit includes non-project entries but never reads their bytes', async () => {
  const api = await setup(dir(Object.fromEntries(Array.from({ length: 4097 }, (_, i) => [`${i}.zip`, file('do not read')]))));
  await assert.rejects(list(api), /entry.*limit/i);
  assert.deepEqual(api.calls.reads, []);
});

test('manifest count and single-file byte limits fail explicitly before excessive reads', async () => {
  const many = await setup(dir({ a: dir(Object.fromEntries(Array.from({ length: 257 }, (_, i) => [`${i}.ocep`, file('{}')])) ) }));
  await assert.rejects(list(many), /project.*limit/i);
  assert.equal(many.calls.reads.length, 256);
  const large = await setup(dir({ a: dir({ 'large.ocep': file('{}', 512 * 1024 + 1) }) }));
  await assert.rejects(list(large), /manifest.*byte.*limit/i);
  assert.deepEqual(large.calls.textReads, []);
});

test('total manifest byte budget and title/path bounds fail explicitly', async () => {
  const total = await setup(dir({ a: dir(Object.fromEntries(Array.from({ length: 17 }, (_, i) => [`${i}.ocep`, file('{}', 512 * 1024)]))) }));
  await assert.rejects(list(total), /total.*byte.*limit/i);
  assert.equal(total.calls.textReads.length, 16);
  const title = await setup(dir({ a: dir({ 'large-title.ocep': file(JSON.stringify({ name: 'x'.repeat(4097) })) }) }));
  await assert.rejects(list(title), /title.*limit/i);
  const path = await setup(dir({ ['x'.repeat(4097)]: dir() }));
  await assert.rejects(list(path), /path.*limit/i);
});

test('directory read errors propagate and a failed listing does not poison the shared request queue', async () => {
  const denied = await setup(dir(), { storageError: Object.assign(new Error('storage access denied'), { name: 'NotAllowedError' }) });
  await assert.rejects(list(denied), /storage access denied/);
  assert.equal(denied.calls.sqlOpen, 0);
  const api = await setup(dir({ 'legacy.ocep': file('{}') }));
  await assert.rejects(list(api), /legacy/i);
  assert.equal(await api.request({ op: 'exists', manifest: 'opfs/a/main.ocep', path: 'not-there.dwg' }), false);
  assert.equal(api.calls.sqlOpen, 0);
});
