//! The one error type every store returns.

use std::fmt;
use std::path::PathBuf;

use crate::store::DbKind;

/// Result alias used across the crate.
pub type Result<T, E = StoreError> = std::result::Result<T, E>;

/// Why a store operation failed.
///
/// The variants are part of the contract: callers tell "the file is not
/// there" ([`StoreError::Missing`]) from "the file is damaged"
/// ([`StoreError::Corrupt`]) because the plan forbids silently recreating a
/// missing or damaged permanent database (§5.3.2).
#[derive(Debug)]
pub enum StoreError {
    /// Opening a database that does not exist. Permanent databases are never
    /// created implicitly on open.
    Missing(PathBuf),
    /// Creating a database over an existing file.
    AlreadyExists(PathBuf),
    /// The file is a database of another kind (or not one of ours at all).
    /// `found` is `None` when it carries no OpenCAD Studio application id.
    WrongKind {
        expected: DbKind,
        found: Option<DbKind>,
    },
    /// The file is not a readable SQLite database, or a snapshot is malformed.
    Corrupt(String),
    /// The database was written by a newer schema than this build knows.
    NewerSchema {
        kind: DbKind,
        found: u32,
        supported: u32,
    },
    /// The derived index belongs to another project.
    ProjectMismatch { expected: String, found: String },
    /// A schema migration failed. The database was rolled back (and, when the
    /// transaction alone could not guarantee that, restored from `backup`);
    /// it is still at version `from`.
    Migration {
        kind: DbKind,
        from: u32,
        to: u32,
        message: String,
        backup: Option<PathBuf>,
        restored_from_backup: bool,
    },
    /// A migration broke its transaction and automatic restoration failed.
    /// The permanent file may be missing/damaged; keep the verified backup
    /// and require explicit recovery, never create an empty replacement.
    Recovery {
        path: PathBuf,
        backup: PathBuf,
        message: String,
    },
    /// A record named by an operation does not exist.
    NotFound { what: &'static str, key: String },
    /// An operation would break an invariant (dangling reference, a
    /// dependent record, a duplicate unique key). Nothing was written.
    Conflict(String),
    /// An operation carries an invalid value. Nothing was written.
    Invalid(String),
    /// A text that should be a GUID is not one.
    InvalidGuid(String),
    /// File-system failure around the database (backups, restores).
    Io(std::io::Error),
    /// Any other backend failure.
    Backend(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(path) => write!(f, "database not found: {}", path.display()),
            Self::AlreadyExists(path) => write!(f, "database already exists: {}", path.display()),
            Self::WrongKind { expected, found } => match found {
                Some(found) => write!(f, "expected a {expected} database, found a {found} database"),
                None => write!(f, "expected a {expected} database, found a file of another application"),
            },
            Self::Corrupt(message) => write!(f, "database is damaged: {message}"),
            Self::NewerSchema {
                kind,
                found,
                supported,
            } => write!(
                f,
                "{kind} database schema version {found} is newer than the supported version {supported}"
            ),
            Self::ProjectMismatch { expected, found } => {
                write!(f, "index belongs to project {found}, expected {expected}")
            }
            Self::Migration {
                kind,
                from,
                to,
                message,
                backup,
                restored_from_backup,
            } => {
                write!(f, "{kind} database migration {from} -> {to} failed: {message}")?;
                if *restored_from_backup {
                    write!(f, " (restored from backup)")?;
                }
                if let Some(backup) = backup {
                    write!(f, "; backup kept at {}", backup.display())?;
                }
                Ok(())
            }
            Self::NotFound { what, key } => write!(f, "{what} not found: {key}"),
            Self::Recovery { path, backup, message } => write!(f,
                "database {} requires recovery from {}: {message}", path.display(), backup.display()),
            Self::Conflict(message) => write!(f, "conflict: {message}"),
            Self::Invalid(message) => write!(f, "invalid value: {message}"),
            Self::InvalidGuid(text) => write!(f, "invalid GUID: {text:?}"),
            Self::Io(error) => write!(f, "I/O error: {error}"),
            Self::Backend(message) => write!(f, "storage backend error: {message}"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        Self::Corrupt(error.to_string())
    }
}
