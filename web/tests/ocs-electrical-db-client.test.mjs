// Controlled Worker/timers only. Real browser startup is a separate test gate.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import vm from 'node:vm';

const source = await readFile(process.env.OCS_DB_CLIENT_SOURCE ?? new URL('../ocs-electrical-db.js', import.meta.url), 'utf8');
const generic = 'SQLite worker failed: worker unavailable (no error details provided)';
async function setup() {
  const workers = [], timers = new Map();
  let nextTimer = 0;
  class Worker {
    constructor(url, options) { this.url = url; this.options = options; this.sent = []; this.terminations = 0; workers.push(this); }
    postMessage(message) { this.sent.push(message); }
    terminate() { this.terminations++; }
    message(data) { this.onmessage({ data }); }
    error(event) { this.onerror(event); }
  }
  const context = vm.createContext({ Worker, URL,
    setTimeout(fn, delay) { const id = ++nextTimer; timers.set(id, { fn, delay }); return id; },
    clearTimeout(id) { timers.delete(id); },
  });
  const module = new vm.SourceTextModule(source, { context, initializeImportMeta(meta) { meta.url = 'file:///fixture/web/ocs-electrical-db.js'; } });
  await module.link(() => { throw new Error('Client must not add dependencies'); });
  await module.evaluate();
  const API = module.namespace.ElectricalDatabase;
  return { API, workers, timers,
    create() { return new API('fixture-worker.js', 73); },
    ready(db) { db.worker.message({ type: 'ready', protocol: 1, storage: 'sqlite-opfs' }); },
    fireTimer() { assert.equal(timers.size, 1); const [id, timer] = timers.entries().next().value; timers.delete(id); timer.fn(); },
    drained(db) { assert.equal(timers.size, 0, 'all client timers cleared'); assert.equal(db.pending.size, 0); assert.equal(db.worker.terminations, 1); assert.equal(workers.length, 1, 'no worker retry'); },
  };
}

for (const [label, event] of [
  ['missing message', {}], ['undefined message', { message: undefined }],
  ['empty message', { message: '' }], ['whitespace message', { message: ' \n\t' }],
  ['null message/error', { message: null, error: null }],
]) {
  test(`startup ${label} has explicit generic diagnostic`, async () => {
    const api = await setup(), db = api.create();
    const rejection = assert.rejects(db.ready, error => error.message === generic);
    db.worker.error(event); await rejection; api.drained(db);
  });
}
for (const [label, event, message] of [
  ['event.error.message', { error: { message: 'SyntaxError: missing export ocs_db_validate (/app/ação.js:3)' } }, 'SyntaxError: missing export ocs_db_validate (/app/ação.js:3)'],
  ['empty event.message uses error.message', { message: '', error: { message: 'NetworkError: /worker.js' } }, 'NetworkError: /worker.js'],
  ['exact named error', { message: "SyntaxError: The requested module '/sqlite/worker.js' does not provide an export named 'ocs_db_validate'" }, "SyntaxError: The requested module '/sqlite/worker.js' does not provide an export named 'ocs_db_validate'"],
  ['literal string', 'NetworkError: /app/worker.js', 'NetworkError: /app/worker.js'],
  ['message priority and original whitespace', { message: '  /projeto/ação.js:2 unavailable  ', error: { message: 'other cause' } }, '  /projeto/ação.js:2 unavailable  '],
]) {
  test(`startup preserves ${label}`, async () => {
    const api = await setup(), db = api.create();
    const rejection = assert.rejects(db.ready, error => error.message === `SQLite worker failed: ${message}`);
    db.worker.error(event); await rejection; api.drained(db);
  });
}
test('static open rejects startup failure and does not retry', async () => {
  const api = await setup();
  const promise = api.API.open({ workerUrl: 'bad-worker.js', timeoutMs: 73 });
  const rejected = assert.rejects(promise, error => error.message === generic);
  api.workers[0].error({}); await rejected;
  assert.equal(api.workers.length, 1); assert.equal(api.workers[0].terminations, 1); assert.equal(api.timers.size, 0);
});
test('invalid ready protocol is rejected and drains startup timer', async () => {
  const api = await setup(), db = api.create();
  const rejected = assert.rejects(db.ready, /Unsupported SQLite worker protocol/);
  db.worker.message({ type: 'ready', protocol: 2, storage: 'sqlite-opfs' });
  await rejected; api.drained(db);
});
test('worker error rejects all pending requests and terminates once', async () => {
  const api = await setup(), db = api.create(); api.ready(db); await db.ready;
  const first = db.request({ op: 'exists', path: 'original.db' });
  const second = db.request({ op: 'exists', path: 'other.db' });
  const rejected = [assert.rejects(first, error => error.message === generic), assert.rejects(second, error => error.message === generic)];
  await Promise.resolve(); assert.equal(db.pending.size, 2);
  assert.equal(db.worker.sent[0].request.path, 'original.db');
  db.worker.error({}); db.worker.error({ message: 'late' });
  await Promise.all(rejected); await db.close(); api.drained(db);
  await assert.rejects(db.request({ op: 'exists' }), /worker is closed/);
});
test('RPC timeout keeps outcome_unknown and never retries mutation', async () => {
  const api = await setup(), db = api.create(); api.ready(db); await db.ready;
  const rejected = assert.rejects(db.request({ op: 'logical', path: 'original.db' }), error => error.code === 'outcome_unknown' && error.message === 'SQLite worker timed out; commit outcome is unknown');
  await Promise.resolve(); api.fireTimer(); await rejected;
  assert.equal(db.worker.sent.length, 1); api.drained(db);
});
test('startup timeout retains its original diagnostic', async () => {
  const api = await setup(), db = api.create();
  const rejected = assert.rejects(db.ready, /SQLite OPFS initialization timed out/);
  api.fireTimer(); await rejected; api.drained(db);
});
test('close drains earlier request before shutdown and concurrent close terminates once', async () => {
  const api = await setup(), db = api.create(); api.ready(db); await db.ready;
  const request = db.request({ op: 'exists', path: 'kept.db' }); await Promise.resolve();
  const close = db.close(), concurrent = db.close(); await Promise.resolve();
  assert.deepEqual(db.worker.sent.map(x => x.request.op), ['exists', 'shutdown']);
  await assert.rejects(db.request({ op: 'exists' }), /worker is closed/);
  db.worker.message({ id: 1, ok: true, value: false }); assert.equal(await request, false);
  db.worker.message({ id: 2, ok: true, value: null }); await Promise.all([close, concurrent]);
  api.drained(db);
});
test('close timeout retains outcome_unknown and clears all timers', async () => {
  const api = await setup(), db = api.create(); api.ready(db); await db.ready;
  const rejected = assert.rejects(db.close(), error => error.code === 'outcome_unknown');
  await Promise.resolve(); api.fireTimer(); await rejected; api.drained(db);
});
test('postMessage throw and messageerror retain existing behavior', async () => {
  const api = await setup(), db = api.create(); api.ready(db); await db.ready;
  db.worker.postMessage = () => { throw new Error('structured clone rejected'); };
  await assert.rejects(db.request({ op: 'exists' }), /structured clone rejected/);
  assert.equal(api.timers.size, 0); assert.equal(db.pending.size, 0);
  db.worker.onmessageerror(); await db.close(); api.drained(db);
});
