//! Test-only probes for the real production migration/recovery implementation.
use crate::sqlite::{
    migrate::{self, Migration},
    schema_sql::LOGICAL_MIGRATIONS,
};
use crate::{DbKind, Guid, LogicalOp, LogicalStore, Result, SqliteLogicalStore, StoreError};
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::{cell::RefCell, path::Path};
use wasm_bindgen::prelude::*;

thread_local! { static CRASH: RefCell<Option<Connection>> = const { RefCell::new(None) }; }

fn raw(path: &str) -> Result<Connection> {
    crate::web::ensure_ready()?;
    Ok(Connection::open_with_flags_and_vfs(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        crate::web::VFS_NAME,
    )?)
}

fn baseline(path: &str) -> Result<()> {
    let mut store = SqliteLogicalStore::create(path, &Guid::from_u128(777))?;
    store.apply(&[LogicalOp::SetProperty {
        key: "nonce".into(),
        value: Some("before".into()),
    }])?;
    store.close()
}

fn v2_ok(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("ALTER TABLE device ADD COLUMN location TEXT NOT NULL DEFAULT ''; UPDATE project_property SET value='after' WHERE key='nonce';")
}
fn v2_fails(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("CREATE TABLE half_done (x INTEGER); UPDATE project_property SET value='BROKEN'; SELECT * FROM missing_table;")
}
fn v2_commits(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("CREATE TABLE half_done (x INTEGER); UPDATE project_property SET value='BROKEN'; COMMIT; SELECT * FROM missing_table;")
}

fn inspect(path: &str) -> Result<Value> {
    let conn = raw(path)?;
    let version: u32 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let nonce: String = conn.query_row(
        "SELECT value FROM project_property WHERE key='nonce'",
        [],
        |row| row.get(0),
    )?;
    let leftovers: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE name IN ('half_done','crash_payload')",
        [],
        |row| row.get(0),
    )?;
    let check: String = conn.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    let journal: String = conn.query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
    conn.close().map_err(|(_, error)| StoreError::from(error))?;
    Ok(
        json!({"version":version,"nonce":nonce,"leftovers":leftovers,"check":check,"journal":journal}),
    )
}

fn run(scenario: &str, path: &str) -> Result<Value> {
    crate::web::ensure_ready()?;
    if scenario == "inspect" {
        return inspect(path);
    }
    if matches!(scenario, "restore_import_error" | "restore_after_remove_trap") && !path.starts_with("opfs-review-") {
        return Err(StoreError::Invalid("private review path required".into()));
    }
    baseline(path)?;
    let scenario = match scenario {
        "restore_import_error" | "restore_after_remove_trap" => {
            if !path.starts_with("opfs-review-") { return Err(StoreError::Invalid("private review path required".into())); }
            crate::web::files::arm_restore_test_fault(if scenario == "restore_import_error" { 1 } else { 2 })?;
            "restore"
        }
        other => other,
    };
    if scenario == "wal_export" {
        let conn=raw(path)?;
        let requested:std::result::Result<String,_>=conn.query_row("PRAGMA journal_mode=WAL",[],|row|row.get(0));
        let requested=requested.map_err(|e|e.to_string());
        let actual:String=conn.query_row("PRAGMA journal_mode",[],|row|row.get(0))?;
        conn.execute("UPDATE project_property SET value='wal-committed' WHERE key='nonce'",[])?;
        conn.close().map_err(|(_,error)|StoreError::from(error))?;
        let direct=migrate::export_image(Path::new(path),DbKind::Logical);
        let exported=match direct {
            Ok(bytes)=>{if actual.eq_ignore_ascii_case("wal"){return Err(StoreError::Invalid("WAL main-file export returned success".into()));}Some(bytes)},
            Err(StoreError::Backend(_)) if actual.eq_ignore_ascii_case("wal")=>None,
            Err(error)=>return Err(error),
        };
        let backup=format!("{path}.consistent.bak");let store=SqliteLogicalStore::open(path)?;store.backup_to(&backup)?;store.close()?;
        let bytes=migrate::export_image(Path::new(&backup),DbKind::Logical)?;
        for (suffix,bytes) in [("backup",bytes),("direct",exported.unwrap_or_default())]{
            if bytes.is_empty(){continue;}
            let dest=format!("{path}.{suffix}.db");crate::protocol::execute(crate::protocol::Request::Import{path:dest.clone().into(),kind:DbKind::Logical,bytes})?;
            if inspect(&dest)?["nonce"]!="wal-committed"{return Err(StoreError::Invalid("Export lost committed data".into()));}
        }
        return Ok(json!({"requested_wal":requested,"actual_mode":actual,"direct_refused":actual.eq_ignore_ascii_case("wal"),"committed_content_preserved":true,"backup_content_preserved":true}));
    }
    if scenario == "crash_begin" {
        let conn = raw(path)?;
        conn.execute_batch("PRAGMA synchronous=FULL; PRAGMA cache_size=1; PRAGMA cache_spill=ON; BEGIN IMMEDIATE; UPDATE project_property SET value='UNCOMMITTED'; CREATE TABLE crash_payload (payload BLOB); WITH RECURSIVE x(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM x WHERE n<128) INSERT INTO crash_payload SELECT zeroblob(8192) FROM x;")?;
        let journal = crate::web::files::exists(Path::new(&format!("{path}-journal")))?;
        CRASH.with(|slot| *slot.borrow_mut() = Some(conn));
        return Ok(json!({"transaction_open":true,"journal_exists":journal}));
    }
    let step: fn(&Connection) -> rusqlite::Result<()> = match scenario {
        "success" => v2_ok,
        "rollback" => v2_fails,
        "restore" => v2_commits,
        _ => return Err(StoreError::Invalid("unknown validation scenario".into())),
    };
    let mut steps = LOGICAL_MIGRATIONS.to_vec();
    steps.push(Migration {
        to_version: 2,
        description: "test-only v2",
        apply: step,
    });
    let outcome = migrate::open_permanent(Path::new(path), DbKind::Logical, &steps);
    let result = match outcome {
        Ok((conn, report)) => {
            conn.close().map_err(|(_, error)| StoreError::from(error))?;
            json!({"migrated":true,"backup":report.map(|report|report.backup)})
        }
        Err(StoreError::Migration {
            backup,
            restored_from_backup,
            ..
        }) => json!({"migrated":false,"backup":backup,"restored":restored_from_backup}),
        Err(error) => return Err(error),
    };
    Ok(json!({"migration":result,"state":inspect(path)?}))
}

#[wasm_bindgen]
pub fn ocs_db_validate(scenario: &str, path: &str) -> String {
    crate::protocol::response(run(scenario, path)).to_string()
}
