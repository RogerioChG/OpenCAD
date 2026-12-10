//! SQLite/WebAssembly with durable OPFS files, confined to a dedicated worker.
//!
//! Initialize before using any Sqlite*Store. A missing/unavailable OPFS VFS is
//! an error: SQLite's default memory VFS is never used by these stores.
//! SAH pools own their directory exclusively; a second worker fails to acquire
//! it. Requests in `ocs-electrical-db-worker.js` are serialized, and each
//! request closes its connection before the next one starts.

use crate::{Result, StoreError};
use rsqlite_vfs::VfsFilesManager;
use sqlite_wasm_vfs::sahpool::{install, OpfsSAHPoolCfgBuilder, OpfsSAHPoolUtil};
use std::cell::{Cell, RefCell};
use wasm_bindgen::prelude::*;

#[path = "web/files.rs"]
pub(crate) mod files;

pub const VFS_NAME: &str = "ocs-electrical-opfs";
pub const OPFS_DIRECTORY: &str = ".opencad-electrical-sqlite";

thread_local! {
    static POOL: RefCell<Option<OpfsSAHPoolUtil>> = const { RefCell::new(None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn backend(error: impl std::fmt::Display) -> StoreError {
    StoreError::Backend(error.to_string())
}

pub(crate) fn pool() -> Result<OpfsSAHPoolUtil> {
    POOL.with(|pool| pool.borrow().clone())
        .ok_or_else(|| backend("SQLite OPFS is not initialized in this worker"))
}

pub(crate) fn ensure_ready() -> Result<()> {
    let pool = pool()?;
    // Querying the namespace also refuses paused/uninstalled/recovery states.
    pool.len().map_err(backend)?;
    Ok(())
}

struct BusyGuard;
impl BusyGuard {
    fn acquire() -> Result<Self> {
        if BUSY.with(|busy| busy.replace(true)) {
            return Err(backend("another SQLite OPFS operation is in progress"));
        }
        Ok(Self)
    }
}
impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.with(|busy| busy.set(false));
    }
}

/// Installs OPFS without clearing existing data. Requires a secure context
/// and FileSystemSyncAccessHandle in a dedicated Worker; no SAB/COOP required.
pub async fn initialize() -> Result<()> {
    let _guard = BusyGuard::acquire()?;
    if POOL.with(|pool| pool.borrow().is_some()) {
        return ensure_ready();
    }
    let config = OpfsSAHPoolCfgBuilder::new()
        .vfs_name(VFS_NAME)
        .directory(OPFS_DIRECTORY)
        .initial_capacity(16)
        .clear_on_init(false)
        .build();
    let pool = install::<sqlite_wasm_rs::WasmOsCallback>(&config, true)
        .await
        .map_err(backend)?;
    POOL.with(|slot| *slot.borrow_mut() = Some(pool));
    Ok(())
}

#[wasm_bindgen]
pub async fn ocs_db_init() -> std::result::Result<(), JsValue> {
    initialize()
        .await
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

/// Called after the worker queue drains. Close all stores before releasing
/// the pool lease, so another tab/worker can acquire it immediately.
#[wasm_bindgen]
pub fn ocs_db_shutdown() -> std::result::Result<(), JsValue> {
    let result = (|| {
        let _guard = BusyGuard::acquire()?;
        pool()?.pause().map_err(backend)
    })();
    result.map_err(|error: StoreError| JsValue::from_str(&error.to_string()))
}

/// JSON RPC envelope. Database failures keep their contract error code;
/// initialization/capacity failures are also returned as failures, never RAM.
#[wasm_bindgen]
pub async fn ocs_db_request(request: &str) -> String {
    let outcome = async {
        let _guard = BusyGuard::acquire()?;
        let pool = pool()?;
        let used = pool.len().map_err(backend)?;
        // Reserve slots for a new DB, rollback journal, migration backup and
        // VACUUM's temporary files. Permanent files/backups are never evicted.
        pool.ensure_capacity(used + 8).await.map_err(backend)?;
        let request = serde_json::from_str(request)
            .map_err(|error| StoreError::Invalid(error.to_string()))?;
        crate::protocol::execute(request)
    }
    .await;
    crate::protocol::response(outcome).to_string()
}
