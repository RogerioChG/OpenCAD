//! The storage contracts.
//!
//! An Electrical project keeps three databases, each with its own file, its
//! own schema version and its own trait (plan §5.3, decision D8):
//!
//! | Trait            | File (provisional, D6)   | Data class                  |
//! |------------------|--------------------------|-----------------------------|
//! | [`LogicalStore`] | `<project>.ocep.data.db` | [`DataClass::Permanent`]    |
//! | [`CatalogStore`] | `catalogo.db`            | [`DataClass::Permanent`]    |
//! | [`IndexStore`]   | `<project>.ocep.db`      | [`DataClass::Derived`]      |
//!
//! Permanent data is the source of truth: it is never recreated silently,
//! its migrations take a backup first and roll back on failure, and a project
//! rebuild never touches it. Derived data is rebuilt from the manifest, the
//! drawings, the logical database and the catalogs; it may be discarded at
//! any time and its schema changes by rebuilding, not by migrating.

use std::fmt;

use crate::error::Result;
use crate::guid::Guid;
use crate::model::{
    CatalogInfo, CatalogOp, Device, Function, IndexStatus, IndexedObject, LogicalOp,
    MessageDecision, Part, PartQuery, PartRef, PendingTask, SheetIndex, SheetSource,
};

/// Whether a database is the source of truth or a rebuildable projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataClass {
    /// Source of truth: must be kept, backed up and copied with the project.
    Permanent,
    /// Rebuildable from the permanent sources; optional in copies and backups.
    Derived,
}

/// Whether a store outlives the process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Durability {
    /// Committed writes survive a restart (SQLite file, browser storage).
    Durable,
    /// Lives in memory: tests and temporary sessions. Persisting it takes an
    /// explicit snapshot export (see [`crate::memory`]).
    Session,
}

/// The three database kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DbKind {
    Logical,
    Catalog,
    Index,
}

impl DbKind {
    /// Permanent or derived.
    pub fn data_class(self) -> DataClass {
        match self {
            Self::Logical | Self::Catalog => DataClass::Permanent,
            Self::Index => DataClass::Derived,
        }
    }

    /// Schema version this build reads and writes.
    pub fn current_schema_version(self) -> u32 {
        match self {
            Self::Logical => crate::schema::LOGICAL_SCHEMA_VERSION,
            Self::Catalog => crate::schema::CATALOG_SCHEMA_VERSION,
            Self::Index => crate::schema::INDEX_SCHEMA_VERSION,
        }
    }

    /// SQLite `application_id` stamped in the file header, so a file of one
    /// kind is never opened as another ("OCEL", "OCEC", "OCEI").
    pub fn application_id(self) -> i32 {
        match self {
            Self::Logical => 0x4F43_454C,
            Self::Catalog => 0x4F43_4543,
            Self::Index => 0x4F43_4549,
        }
    }

    /// Kind stamped with `application_id`, if any.
    pub fn from_application_id(id: i32) -> Option<Self> {
        [Self::Logical, Self::Catalog, Self::Index]
            .into_iter()
            .find(|kind| kind.application_id() == id)
    }

    /// Stable lowercase name (snapshot envelopes, browser storage keys).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Logical => "logical",
            Self::Catalog => "catalog",
            Self::Index => "index",
        }
    }
}

impl fmt::Display for DbKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What every store reports about itself.
pub trait Store {
    /// Which of the three databases this is.
    fn kind(&self) -> DbKind;

    /// Whether committed writes outlive the process.
    fn durability(&self) -> Durability;

    /// Schema version of the open database.
    fn schema_version(&self) -> u32 {
        self.kind().current_schema_version()
    }

    /// Permanent or derived; follows from [`Store::kind`].
    fn data_class(&self) -> DataClass {
        self.kind().data_class()
    }
}

/// The permanent logical project database: data the drawings do not carry
/// (unplaced functions, part assignments, recoverable tasks, message
/// decisions, project properties). **Never a cache.**
///
/// Writes go through [`LogicalStore::apply`], which commits a whole batch or
/// nothing; a project command maps to one batch, which keeps undo/redo and
/// crash recovery on whole commands.
pub trait LogicalStore: Store {
    /// Project GUID this database belongs to.
    fn project_id(&self) -> Result<Guid>;

    /// Applies `ops` atomically, in order. On error nothing is written.
    fn apply(&mut self, ops: &[LogicalOp]) -> Result<()>;

    fn property(&self, key: &str) -> Result<Option<String>>;
    fn properties(&self) -> Result<Vec<(String, String)>>;

    fn device(&self, guid: &Guid) -> Result<Option<Device>>;
    /// All devices, ordered by GUID.
    fn devices(&self) -> Result<Vec<Device>>;

    fn function(&self, guid: &Guid) -> Result<Option<Function>>;
    /// All functions, ordered by GUID.
    fn functions(&self) -> Result<Vec<Function>>;
    /// Functions of one device, ordered by GUID.
    fn functions_of_device(&self, device: &Guid) -> Result<Vec<Function>>;

    /// Parts assigned to a device, in assignment order.
    fn part_assignments(&self, device: &Guid) -> Result<Vec<PartRef>>;

    fn task(&self, op_id: &Guid) -> Result<Option<PendingTask>>;
    /// All tasks, ordered by operation id.
    fn tasks(&self) -> Result<Vec<PendingTask>>;

    /// All message decisions, ordered by code then object.
    fn decisions(&self) -> Result<Vec<MessageDecision>>;
}

/// A permanent part catalog (company or project catalog, plan F4).
pub trait CatalogStore: Store {
    fn catalog_info(&self) -> Result<CatalogInfo>;

    /// Applies `ops` atomically. A non-empty committed batch increases the
    /// catalog revision by one.
    fn apply(&mut self, ops: &[CatalogOp]) -> Result<()>;

    fn part(&self, guid: &Guid) -> Result<Option<Part>>;

    /// Parts matching `query`, ordered by manufacturer, catalog number,
    /// assembly code and GUID.
    fn find_parts(&self, query: &PartQuery) -> Result<Vec<Part>>;

    fn part_count(&self) -> Result<usize>;
}

/// The derived project index: consolidated, queryable copies of what the
/// drawings and the permanent databases hold. **May be discarded**; nothing
/// written here is ever the only copy of anything.
pub trait IndexStore: Store {
    fn index_status(&self) -> Result<IndexStatus>;

    /// Flags the index as untrustworthy until the next full rebuild.
    fn mark_stale(&mut self, reason: &str) -> Result<()>;

    /// Replaces the whole index with a complete build and marks it fresh.
    /// Atomic: on error the previous index stays as it was. Callers only
    /// pass complete builds; with a source missing they keep the previous
    /// index and call [`IndexStore::mark_stale`] instead (§5.3.2).
    fn replace_all(&mut self, sheets: &[SheetIndex]) -> Result<()>;

    /// Replaces one sheet's contribution (incremental update after its
    /// source was confirmed). Atomic. Leaves the index state unchanged.
    fn replace_sheet(&mut self, sheet: &SheetIndex) -> Result<()>;

    /// Drops one sheet's contribution. Removing an absent sheet is a no-op.
    fn remove_sheet(&mut self, sheet: &Guid) -> Result<()>;

    /// Drops everything; the state becomes [`crate::IndexState::Empty`].
    fn clear(&mut self) -> Result<()>;

    fn sheet_source(&self, sheet: &Guid) -> Result<Option<SheetSource>>;
    /// All sheet sources, ordered by sheet GUID.
    fn sheets(&self) -> Result<Vec<SheetSource>>;

    fn object(&self, guid: &Guid) -> Result<Option<IndexedObject>>;
    /// Objects of one sheet, ordered by GUID.
    fn objects_on_sheet(&self, sheet: &Guid) -> Result<Vec<IndexedObject>>;
    /// Representations of one function, ordered by GUID.
    fn objects_of_function(&self, function: &Guid) -> Result<Vec<IndexedObject>>;
    /// Objects with exactly this tag, ordered by GUID.
    fn objects_with_tag(&self, tag: &str) -> Result<Vec<IndexedObject>>;
}
