// Lazy client for the dedicated SQLite/WASM + OPFS worker. Opening another
// client while one owns the OPFS pool fails; callers share one client per app.
export class ElectricalDatabase {
  static async open({ workerUrl = new URL('./ocs-electrical-db-worker.js', import.meta.url), timeoutMs = 30000 } = {}) {
    const db = new ElectricalDatabase(workerUrl, timeoutMs);
    await db.ready;
    return db;
  }

  constructor(workerUrl, timeoutMs) {
    this.worker = new Worker(workerUrl, { type: 'module', name: 'OpenCAD SQLite OPFS' });
    this.timeoutMs = timeoutMs;
    this.pending = new Map();
    this.nextId = 0;
    this.closed = false;
    this.closing = false;
    this.ready = new Promise((resolve, reject) => {
      this.resolveReady = resolve;
      this.rejectReady = reject;
    });
    this.startupTimer = setTimeout(() => this.fail(new Error('SQLite OPFS initialization timed out')), timeoutMs);
    this.worker.onmessage = ({ data }) => {
      if (data.type === 'ready') {
        if (data.protocol !== 1 || data.storage !== 'sqlite-opfs') {
          this.fail(new Error('Unsupported SQLite worker protocol'));
          return;
        }
        clearTimeout(this.startupTimer);
        this.resolveReady();
      } else if (data.type === 'failed') {
        this.fail(new Error(`SQLite OPFS unavailable: ${data.error}`));
      } else {
        const pending = this.pending.get(data.id);
        if (!pending) return;
        this.pending.delete(data.id);
        clearTimeout(pending.timer);
        if (data.ok) pending.resolve(data.value);
        else pending.reject(Object.assign(new Error(data.error?.message ?? 'SQLite operation failed'), data.error));
      }
    };
    this.worker.onerror = event => {
      const message = [typeof event === 'string' ? event : event?.message, event?.error?.message]
        .find(value => typeof value === 'string' && value.trim());
      this.fail(new Error(`SQLite worker failed: ${message ?? 'worker unavailable (no error details provided)'}`));
    };
    this.worker.onmessageerror = () => this.fail(new Error('SQLite worker response could not be read'));
  }

  fail(error) {
    if (this.closed) return;
    this.closed = true;
    clearTimeout(this.startupTimer);
    this.rejectReady(error);
    for (const pending of this.pending.values()) {
      clearTimeout(pending.timer);
      pending.reject(error);
    }
    this.pending.clear();
    this.worker.terminate();
  }

  async request(request) {
    if (this.closed || this.closing) throw new Error('SQLite worker is closed');
    await this.ready;
    if (this.closed || this.closing) throw new Error('SQLite worker is closed');
    return this.send(request);
  }

  send(request) {
    const id = ++this.nextId;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        // A lost reply does not prove rollback. Never retry a mutation here.
        this.fail(Object.assign(new Error('SQLite worker timed out; commit outcome is unknown'), { code: 'outcome_unknown' }));
      }, this.timeoutMs);
      this.pending.set(id, { resolve, reject, timer });
      try { this.worker.postMessage({ id, request }); }
      catch (error) {
        clearTimeout(timer);
        this.pending.delete(id);
        reject(error);
      }
    });
  }

  async close() {
    if (this.closed) return;
    if (this.closing) return this.closePromise;
    this.closing = true;
    this.closePromise = (async () => {
      try {
        await this.ready;
        // The worker queue drains earlier requests before releasing OPFS.
        await this.send({ op: 'shutdown' });
      } finally {
        this.fail(new Error('SQLite worker is closed'));
      }
    })();
    return this.closePromise;
  }
}
