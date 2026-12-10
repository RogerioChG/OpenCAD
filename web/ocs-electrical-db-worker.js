// One queue and one SQLite connection per request. Both the initializer and
// each SQL operation fail explicitly when durable storage is unavailable.
import init, { ocs_db_init, ocs_db_request, ocs_db_shutdown }
  from './sqlite_worker_pkg/ocs_electrical_db_worker.js';

const ready = init().then(() => ocs_db_init());
ready.then(
  () => postMessage({ type: 'ready', protocol: 1, storage: 'sqlite-opfs' }),
  error => { postMessage({ type: 'failed', error: String(error) }); self.close(); },
);

let queue = Promise.resolve();
self.onmessage = ({ data }) => {
  queue = queue.then(async () => {
    const { id, request } = data ?? {};
    if (!Number.isSafeInteger(id) || id < 1) return;
    try {
      await ready;
      if (request?.op === 'shutdown') {
        ocs_db_shutdown();
        postMessage({ id, ok: true, value: null });
        self.close();
        return;
      }
      const response = JSON.parse(await ocs_db_request(JSON.stringify(request)));
      postMessage({ id, ...response });
    } catch (error) {
      postMessage({ id, ok: false, error: { code: 'backend', message: String(error) } });
    }
  });
};
