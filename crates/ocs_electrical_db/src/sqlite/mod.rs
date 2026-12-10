//! SQLite stores: native files on desktop, OPFS files on WebAssembly.
//!
//! - [`SqliteLogicalStore`] and [`SqliteCatalogStore`] are permanent: `open`
//!   never creates a file, migrations back up first and roll back on
//!   failure (see [`migrate`]).
//! - [`SqliteIndexStore`] is derived: `open` creates it when absent and
//!   resets it when its schema version differs; it reports
//!   [`crate::IndexState::Empty`] until rebuilt.
//!
//! Files use SQLite's default rollback journal, so a closed database is a
//! single self-contained file. Copies for backups and project ZIPs go through
//! `backup_to` (`VACUUM INTO`), never through copying a file in use.

mod catalog;
pub(crate) mod files;
mod index;
mod logical;
pub(crate) mod migrate;
pub(crate) mod schema_sql;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, Type, ValueRef};
use rusqlite::{Row, ToSql};
use serde::de::DeserializeOwned;
use serde::Serialize;

pub use catalog::SqliteCatalogStore;
pub use index::SqliteIndexStore;
pub use logical::SqliteLogicalStore;
pub use migrate::MigrationReport;

use crate::guid::Guid;

impl ToSql for Guid {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self.as_str()))
    }
}

impl FromSql for Guid {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        Guid::parse(value.as_str()?).map_err(|error| FromSqlError::Other(Box::new(error)))
    }
}

/// Reads a JSON text column.
pub(crate) fn json_column<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    let text: String = row.get(index)?;
    serde_json::from_str(&text).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(index, Type::Text, Box::new(error))
    })
}

/// Reads a text column through a parser of a closed set of values.
pub(crate) fn enum_column<T>(
    row: &Row<'_>,
    index: usize,
    parse: fn(&str) -> Option<T>,
) -> rusqlite::Result<T> {
    let text: String = row.get(index)?;
    parse(&text).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            Type::Text,
            format!("unexpected value {text:?}").into(),
        )
    })
}

/// Serializes a value for a JSON text column.
pub(crate) fn to_json<T: Serialize>(value: &T) -> String {
    // Maps of strings and lists of GUIDs always serialize.
    serde_json::to_string(value).unwrap_or_default()
}
