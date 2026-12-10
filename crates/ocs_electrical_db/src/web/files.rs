//! Management of closed SQLite images in the OPFS VFS namespace.

use super::{backend, pool};
use crate::{Result, StoreError};
use rsqlite_vfs::{transfer::DbTransfer, VfsFilesManager};
use std::path::Path;

fn name(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| StoreError::Invalid("OPFS filename is not UTF-8".into()))
}

pub(crate) fn exists(path: &Path) -> Result<bool> {
    pool()?.contains(name(path)?).map_err(backend)
}

pub(crate) fn remove(path: &Path) -> Result<()> {
    pool()?.remove(name(path)?).map_err(backend)?;
    Ok(())
}

pub(crate) fn export(path: &Path) -> Result<Vec<u8>> {
    pool()?.export_db(name(path)?).map_err(backend)
}

pub(crate) fn import(path: &Path, bytes: &[u8]) -> Result<()> {
    #[cfg(feature = "browser-tests")]
    if IMPORT_TEST_FAILURE.with(|flag| flag.replace(false)) {
        return Err(backend("test-only restore import failure after remove"));
    }
    pool()?.import_db(name(path)?, bytes).map_err(backend)
}

pub(crate) fn restore(backup: &Path, path: &Path) -> Result<()> {
    // Both connections are closed. Preserve the verified backup even if the
    // destination cannot be restored (quota/I/O), so recovery stays possible.
    let bytes = export(backup)?;
    remove(path)?;
    #[cfg(feature = "browser-tests")]
    restore_test_checkpoint(backup, path)?;
    import(path, &bytes)
}

// Diagnostic restore boundary, compiled only in the isolated test worker.
#[cfg(feature = "browser-tests")]
thread_local! {
    static RESTORE_TEST_FAULT: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    static IMPORT_TEST_FAILURE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(feature = "browser-tests")]
pub(crate) fn arm_restore_test_fault(mode: u8) -> Result<()> {
    if !(1..=2).contains(&mode) {
        return Err(StoreError::Invalid("unknown restore test fault".into()));
    }
    IMPORT_TEST_FAILURE.with(|flag| flag.set(false));
    RESTORE_TEST_FAULT.with(|flag| flag.set(mode));
    Ok(())
}

#[cfg(feature = "browser-tests")]
fn restore_test_checkpoint(backup: &Path, path: &Path) -> Result<()> {
    use wasm_bindgen::{JsCast, JsValue};
    let mode = RESTORE_TEST_FAULT.with(|flag| flag.replace(0));
    if mode == 0 { return Ok(()); }
    let notice = js_sys::Object::new();
    for (key, value) in [
        ("type", "restore-checkpoint"),
        ("phase", "after-remove-before-import"),
        ("path", name(path)?),
        ("backup", name(backup)?),
        ("action", if mode == 1 { "import-error" } else { "trap" }),
    ] {
        js_sys::Reflect::set(&notice, &JsValue::from_str(key), &JsValue::from_str(value))
            .map_err(|error| backend(format!("{error:?}")))?;
    }
    let global = js_sys::global();
    let post: js_sys::Function = js_sys::Reflect::get(&global, &JsValue::from_str("postMessage"))
        .map_err(|error| backend(format!("{error:?}")))?
        .dyn_into().map_err(|_| backend("worker postMessage unavailable"))?;
    post.call1(&global, &notice).map_err(|error| backend(format!("{error:?}")))?;
    if mode == 1 {
        // Consume this inside import(), after the real remove() returned.
        IMPORT_TEST_FAILURE.with(|flag| flag.set(true));
        Ok(())
    } else {
        // Merely posting/closing is insufficient: the synchronous caller could
        // continue to import before the parent receives the event. A trap
        // prevents any import; the parent then terminates this test worker.
        core::arch::wasm32::unreachable()
    }
}
