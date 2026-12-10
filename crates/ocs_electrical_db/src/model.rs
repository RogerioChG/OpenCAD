//! Records kept by the three stores and the write operations on them.
//!
//! Every field has a single authoritative source (plan §5.3.1), declared in
//! [`FIELD_AUTHORITY`]. Free-form values live in [`Properties`] maps so later
//! phases (F1, F4, F6) extend the content without a schema change for every
//! new attribute; columns are promoted out of those maps by migrations when a
//! query needs them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::guid::Guid;

/// Free-form, ordered name → value pairs (stored as a JSON object).
pub type Properties = BTreeMap<String, String>;

/// Most catalog parts one device may reference (plan §5.2, `part_refs[≤50]`).
pub const MAX_PARTS_PER_DEVICE: usize = 50;

// ---------------------------------------------------------------------------
// Logical project database (permanent)
// ---------------------------------------------------------------------------

/// A device (EPLAN "Gerät"): the grouping of functions that share one
/// reference designation and one set of catalog parts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub guid: Guid,
    /// Reference designation (tag), e.g. `-K1`. Not a key: tags change on
    /// renumbering, the GUID does not.
    pub refdes: String,
    /// The function that carries the device's shared fields. When a logical
    /// batch closes it must exist and belong to this device: deleting it or
    /// moving it to another device is refused unless the same batch elects
    /// another main function (or clears this one) (plan §5.3.1).
    pub main_function: Option<Guid>,
    pub properties: Properties,
}

/// Role of a function inside its device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FunctionRole {
    Main,
    Aux,
    Standalone,
}

/// Text form stored by SQLite on desktop and in the OPFS worker.
impl FunctionRole {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Aux => "aux",
            Self::Standalone => "standalone",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        match text {
            "main" => Some(Self::Main),
            "aux" => Some(Self::Aux),
            "standalone" => Some(Self::Standalone),
            _ => None,
        }
    }
}

/// Whether a function has a graphical representation.
///
/// While `Unplaced`, the logical database is the authority for every field of
/// the function. Once `Placed`, the drawing owns the represented fields
/// (attributes, XDATA) and [`Function::properties`] keeps only the extra
/// data the drawing has no place for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum Placement {
    Unplaced,
    Placed {
        /// GUID of the sheet (from the project manifest).
        sheet: Guid,
        /// GUID of the main representation (XDATA `ID=` of the block).
        representation: Guid,
    },
}

/// A function (coil, contact, terminal, PLC point...) of a device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Function {
    pub guid: Guid,
    /// Owning device; `None` for a free function not yet grouped.
    pub device: Option<Guid>,
    /// Function definition key (e.g. `coil`, `contact.no`).
    pub definition: String,
    pub role: FunctionRole,
    pub placement: Placement,
    pub properties: Properties,
}

/// One catalog part assigned to a device. The part is identified by the
/// catalog GUID and the part GUID, both preserved when a catalog is copied.
/// A part missing from its catalog is reported, never removed (§5.3.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartRef {
    pub catalog_id: Guid,
    pub part_id: Guid,
    pub quantity: u32,
}

/// Application state of a recoverable cross-file operation (§5.3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    /// Recorded, nothing applied yet.
    Pending,
    /// The drawing side was written; the logical side still has to follow.
    DrawingApplied,
    /// Fully applied; kept until the caller removes it.
    Done,
    /// Gave up; kept for the user to resolve.
    Failed,
}

/// Text form stored by SQLite on desktop and in the OPFS worker.
impl TaskState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::DrawingApplied => "drawing_applied",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        match text {
            "pending" => Some(Self::Pending),
            "drawing_applied" => Some(Self::DrawingApplied),
            "done" => Some(Self::Done),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

/// A recoverable operation spanning drawings and the logical database, or a
/// cross-sheet update still to apply (plan §5.3.2, F1.6). Re-applying a task
/// must be idempotent; the store only keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingTask {
    /// Operation id.
    pub op_id: Guid,
    /// Operation kind key (e.g. `place_function`, `renumber_project`).
    pub kind: String,
    pub state: TaskState,
    /// GUIDs of the objects the operation touches.
    pub objects: Vec<Guid>,
    /// Revision expected per source (sheet GUID or other source key) before
    /// the operation applies.
    pub expected_revisions: Properties,
    /// Operation-specific data, as a JSON document.
    pub payload: String,
}

/// The author's decision on an audit message for one object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionState {
    /// Accepted as intentional; the justification explains why.
    Accepted,
    /// Acknowledged, to be fixed later.
    Deferred,
}

/// Text form stored by SQLite on desktop and in the OPFS worker.
impl DecisionState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Deferred => "deferred",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        match text {
            "accepted" => Some(Self::Accepted),
            "deferred" => Some(Self::Deferred),
            _ => None,
        }
    }
}

/// A recorded decision on an audit message (`CCCNNN` code) for one object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageDecision {
    pub code: String,
    pub object: Guid,
    pub state: DecisionState,
    pub justification: String,
}

/// One write to the logical database. A batch of operations is applied
/// atomically by [`crate::LogicalStore::apply`]: all of it or none of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogicalOp {
    /// Sets (`Some`) or removes (`None`) a project property. Removing an
    /// absent property is not an error.
    SetProperty { key: String, value: Option<String> },
    /// Inserts or replaces a device.
    PutDevice(Device),
    /// Deletes a device and its part assignments. Refused while functions
    /// still belong to it: deleting a device is an explicit operation on its
    /// dependents, never a cascade.
    DeleteDevice(Guid),
    /// Inserts or replaces a function. Its device must exist, and a function
    /// still named as a device's main function must stay in that device
    /// when the batch closes.
    PutFunction(Function),
    /// Deletes a function. The batch is refused if, when it closes, the
    /// function is still some device's main function.
    DeleteFunction(Guid),
    /// Replaces the parts assigned to a device (an empty list clears them).
    SetPartAssignments { device: Guid, parts: Vec<PartRef> },
    /// Inserts or replaces a recoverable task.
    PutTask(PendingTask),
    /// Deletes a task.
    DeleteTask(Guid),
    /// Inserts or replaces a message decision.
    PutDecision(MessageDecision),
    /// Deletes a message decision.
    DeleteDecision { code: String, object: Guid },
}

// ---------------------------------------------------------------------------
// Catalog (permanent, shared by projects)
// ---------------------------------------------------------------------------

/// Identity and revision of a catalog database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogInfo {
    pub catalog_id: Guid,
    pub name: String,
    /// Increases by one with every committed write batch; projects record
    /// it to tell whether their index is current.
    pub revision: u64,
}

/// A commercial part model (not a device used in a project).
///
/// The ACADE `default_cat` columns map to: `MANUFACTURER` → `manufacturer`,
/// `CATALOG` → `catalog`, `ASSEMBLYCODE` → `assembly_code`, the table name
/// → `family`, `DESCRIPTION` → `description`; `TYPE`, `RATING`,
/// `MISCELLANEOUS1-2`, `WDBLKNAM`... go to `attributes` until F4 promotes
/// them to columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub guid: Guid,
    pub family: String,
    pub manufacturer: String,
    pub catalog: String,
    pub assembly_code: String,
    pub description: String,
    pub attributes: Properties,
}

/// One write to a catalog, applied atomically per batch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CatalogOp {
    /// Inserts or replaces a part. `(manufacturer, catalog, assembly_code)`
    /// must stay unique.
    PutPart(Part),
    /// Deletes a part.
    DeletePart(Guid),
    /// Renames the catalog.
    SetName(String),
}

/// Filters for [`crate::CatalogStore::find_parts`]. All set filters must
/// match. Every comparison (the `family` and `manufacturer` equalities and
/// the `text` substring) folds ASCII case only, the same in every backend
/// (SQLite `NOCASE`/`lower()` fold ASCII only as well).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartQuery {
    pub family: Option<String>,
    pub manufacturer: Option<String>,
    /// Substring of the catalog number, manufacturer or description.
    pub text: Option<String>,
    pub limit: Option<usize>,
}

// ---------------------------------------------------------------------------
// Project index (derived, rebuildable)
// ---------------------------------------------------------------------------

/// Freshness key of one sheet's contribution to the index (hash + mtime).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetSource {
    pub sheet: Guid,
    pub content_hash: String,
    pub mtime_ms: i64,
}

/// One object extracted from a drawing. Every field is a copy: the drawing
/// (or the logical database, for `function`) stays authoritative.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexedObject {
    /// GUID of the representation (XDATA `ID=`).
    pub guid: Guid,
    pub sheet: Guid,
    /// Function this representation belongs to, when it has one.
    pub function: Option<Guid>,
    /// Object kind key (e.g. `component`, `wire`, `terminal`).
    pub kind: String,
    pub tag: String,
    pub attributes: Properties,
}

/// Everything the index holds for one sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetIndex {
    pub source: SheetSource,
    pub objects: Vec<IndexedObject>,
}

/// State of the derived index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum IndexState {
    /// Never built (new, cleared or reset after a schema change).
    Empty,
    /// Built from every source and kept current since.
    Fresh,
    /// Must be rebuilt before it is trusted (an indexing failure, a missing
    /// source, an edit not yet indexed).
    Stale { reason: String },
}

/// What [`crate::IndexStore::index_status`] reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexStatus {
    pub project_id: Guid,
    pub state: IndexState,
    pub sheet_count: usize,
}

// ---------------------------------------------------------------------------
// Field authority
// ---------------------------------------------------------------------------

/// Where the authoritative value of a field lives (plan §5.3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authority {
    /// The permanent logical project database.
    LogicalStore,
    /// The drawing (DWG attributes/XDATA) while the function is placed; the
    /// logical database while it is unplaced. Placing transfers ownership,
    /// unplacing copies the values back before the representation goes.
    DrawingWhenPlaced,
    /// The catalog database.
    Catalog,
    /// The drawing; the index only copies it.
    Drawing,
}

/// `(record, field, authority)` for every stored field. Fields of
/// [`IndexedObject`] and [`SheetSource`] are copies whose authority is the
/// drawing (or the record they point to).
pub const FIELD_AUTHORITY: &[(&str, &str, Authority)] = &[
    ("project", "project_id", Authority::LogicalStore),
    ("project", "properties", Authority::LogicalStore),
    ("device", "guid", Authority::LogicalStore),
    ("device", "refdes", Authority::DrawingWhenPlaced),
    ("device", "main_function", Authority::LogicalStore),
    ("device", "properties", Authority::LogicalStore),
    ("device", "part_assignments", Authority::LogicalStore),
    ("function", "guid", Authority::LogicalStore),
    ("function", "device", Authority::LogicalStore),
    ("function", "definition", Authority::DrawingWhenPlaced),
    ("function", "role", Authority::LogicalStore),
    ("function", "placement", Authority::LogicalStore),
    ("function", "properties", Authority::LogicalStore),
    ("pending_task", "*", Authority::LogicalStore),
    ("message_decision", "*", Authority::LogicalStore),
    ("catalog", "*", Authority::Catalog),
    ("part", "*", Authority::Catalog),
    ("sheet_source", "*", Authority::Drawing),
    ("indexed_object", "*", Authority::Drawing),
];

/// Authority of `record.field`, falling back to the record's `*` entry.
pub fn authority_of(record: &str, field: &str) -> Option<Authority> {
    let exact = FIELD_AUTHORITY
        .iter()
        .find(|(r, f, _)| *r == record && *f == field);
    let any = || {
        FIELD_AUTHORITY
            .iter()
            .find(|(r, f, _)| *r == record && *f == "*")
    };
    exact.or_else(any).map(|(_, _, authority)| *authority)
}
