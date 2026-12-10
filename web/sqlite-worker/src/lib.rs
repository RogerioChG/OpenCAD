//! Dedicated SQLite/WASM worker. Shared storage sources; isolated JS ABI.
//!
//! Do not copy SQL, schemas, migration or model implementations into this
//! package. Keeping their modules here makes both builds use the same code.

#[path = "../../../crates/ocs_electrical_db/src/error.rs"]
pub mod error;
#[path = "../../../crates/ocs_electrical_db/src/guid.rs"]
pub mod guid;
#[path = "../../../crates/ocs_electrical_db/src/memory.rs"]
pub mod memory;
#[path = "../../../crates/ocs_electrical_db/src/model.rs"]
pub mod model;
#[path = "../../../crates/ocs_electrical_db/src/protocol.rs"]
pub mod protocol;
#[path = "../../../crates/ocs_electrical_db/src/schema.rs"]
pub mod schema;
#[path = "../../../crates/ocs_electrical_db/src/sqlite/mod.rs"]
pub mod sqlite;
#[path = "../../../crates/ocs_electrical_db/src/store.rs"]
pub mod store;
#[cfg(target_arch = "wasm32")]
#[path = "../../../crates/ocs_electrical_db/src/web.rs"]
pub mod web;

#[cfg(all(target_arch = "wasm32", feature = "browser-tests"))]
#[path = "../tests/wasm.rs"]
mod validation;

pub use error::{Result, StoreError};
pub use guid::Guid;
pub use model::*;
pub use sqlite::{MigrationReport, SqliteCatalogStore, SqliteIndexStore, SqliteLogicalStore};
pub use store::{CatalogStore, DataClass, DbKind, Durability, IndexStore, LogicalStore, Store};
