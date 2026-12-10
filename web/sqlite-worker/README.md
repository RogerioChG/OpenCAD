# Electrical SQLite worker

Desktop and browser use the SQL, models, schemas and migrations from
`crates/ocs_electrical_db`. This package compiles those sources into a separate
WebAssembly module with OPFS persistence in a dedicated worker. IndexedDB and
JSON snapshots are not browser database backends.

The independent Cargo workspace/lock and wasm-bindgen CLI are intentional:
the iced fork pins web-sys 0.3.85, whereas sqlite-wasm-rs 0.6.3 and the OPFS VFS
need web-sys 0.3.105. Do not upgrade the application's JS dependencies to build
this worker, or use the application's older wasm-bindgen CLI on its module.

## Build

Requires Rust's `wasm32-unknown-unknown` target and Clang with the wasm backend.
Install the worker CLI separately (the application's CLI stays on its version):

```sh
cargo install wasm-bindgen-cli --version 0.2.128 --locked --root "$HOME/.cargo/sqlite-wasm-bindgen"
TRUNK_STAGING_DIR=/absolute/output sh scripts/build-sqlite-worker.sh
```

Run from the repository root. `SQLITE_WASM_BINDGEN` may point to another
matching executable, and `SQLITE_CARGO_TARGET_DIR` overrides the separate build
directory. Trunk's post-build hook runs this script automatically. The output
contains the client, worker entry and `sqlite_worker_pkg/` JS/WASM. Serve all of
them from the same origin/subdirectory with normal JS/WASM MIME types.

## Use

```js
import { ElectricalDatabase } from './ocs-electrical-db.js';
const db = await ElectricalDatabase.open();
await db.request({
  op: 'create_logical', path: 'project.ocep.data.db',
  owner: '00000000-0000-4000-8000-000000000001',
});
await db.request({
  op: 'logical', path: 'project.ocep.data.db',
  command: { op: 'apply', ops: [{ SetProperty: { key: 'title', value: 'Panel A' } }] },
});
await db.close();
```

The complete typed wire contract is `crates/ocs_electrical_db/src/protocol.rs`.
Batch operations use the serde representation of `LogicalOp`/`CatalogOp`.
File names are single components ending in `.db` or `.bak`, without SQLite
URIs or `:memory:` aliases. SQLite's journal/WAL/shared-memory/super-journal
names are reserved, including backup destinations.
Missing permanent databases must be created or recovered explicitly; `open`
never recreates them. The index alone is disposable.

Use one shared client per application. Requests are serialized and close their
connection before replying. `close()` drains the queue and releases the OPFS
lease. Another worker/tab trying to use the same pool receives an explicit
lock error; it never falls back to RAM. Initialization requires a secure
context and dedicated-worker OPFS sync access handles. The SAH pool does not
require SharedArrayBuffer or COOP/COEP. Unsupported browsers fail explicitly.

OPFS lives under `.opencad-electrical-sqlite` in the origin's private storage.
It is separate from the app-shell service worker cache. Clearing site data or
losing an origin's storage can remove it; use the backup/export operations for
external copies. Exported bytes are ordinary SQLite files, without the pool's
private slot headers. Import refuses overwriting an existing name and verifies
the SQLite image, application ID and supported schema version.

Backups use `VACUUM INTO`. Migrations preserve verified backups and roll back
failed transactions. Restoring a broken migration closes the connection and
imports the backup through OPFS; the remove/import replacement is not an
atomic rename. The backup remains available on recovery failure. Timeouts or
worker crashes leave the commit outcome unknown: reopen/inspect before retrying
a mutation. No cross-file atomic commit is promised.

This delivers the storage backend and worker API. Connecting it to project
commands, manifest/ZIP management and the F1 UI is a separate integration gate.

## Browser validation

Use a dedicated localhost origin for test data. Build the default bundle, then
serve the real artifacts and test harness (Python 3.9+):

```sh
TRUNK_STAGING_DIR=/absolute/test-output sh scripts/build-sqlite-worker.sh
python3 web/sqlite-worker/tests/serve.py --bundle-dir /absolute/test-output --evidence-dir /absolute/evidence
```

Open the printed page and call `runTests()` in its console. Reload the page and
call `resumeTests()` to verify a fresh heap recovers data solely from OPFS.
The harness posts JSON evidence and an exported SQLite image to the evidence
directory. It checks serialized commands, batch rollback, identity, backups,
import/export, reserved sidecar names, malformed inputs and explicit failure
without OPFS. Read the image with native SQLite to verify interoperability.

For migration and interrupted-transaction probes, build a **separate test
bundle** with `SQLITE_WORKER_FEATURES=browser-tests`, serve it on a different
localhost port, and call `runRecoveryTests()`. It executes the same migration
runner with synthetic v2 steps (success, failure and an invalid internal
COMMIT that requires backup restoration), terminates a worker with a real
uncommitted journal, and checks all four files from a fresh worker. These probes
do not represent a real historical v2 schema or power-loss test. Diagnostic
exports are absent from the default production bundle.

Quota exhaustion, injected write/flush failures, interruption during the
remove/import restore window, other browser families, and full F1 UI/PWA
acceptance need separate evidence. The scripts do not claim those checks.
