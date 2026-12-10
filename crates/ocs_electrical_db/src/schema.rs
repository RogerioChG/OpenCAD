//! Schema versions and the value rules every backend enforces the same way.
//!
//! Version history (bump together with a new SQLite migration step and, for
//! the memory snapshots, a conversion in [`crate::memory`]):
//!
//! - Logical v1: project identity, properties, devices, functions, part
//!   assignments, recoverable tasks, message decisions.
//! - Catalog v1: catalog identity/revision, parts.
//! - Index v1: index state, sheet sources, indexed objects.

use std::collections::BTreeSet;

use crate::error::{Result, StoreError};
use crate::guid::Guid;
use crate::model::{PartRef, SheetIndex, MAX_PARTS_PER_DEVICE};

/// Current logical database schema version.
pub const LOGICAL_SCHEMA_VERSION: u32 = 1;
/// Current catalog database schema version.
pub const CATALOG_SCHEMA_VERSION: u32 = 1;
/// Current index database schema version.
pub const INDEX_SCHEMA_VERSION: u32 = 1;

pub(crate) fn validate_part_refs(parts: &[PartRef]) -> Result<()> {
    if parts.len() > MAX_PARTS_PER_DEVICE {
        return Err(StoreError::Invalid(format!(
            "{} parts assigned, at most {MAX_PARTS_PER_DEVICE} allowed",
            parts.len()
        )));
    }
    if let Some(part) = parts.iter().find(|part| part.quantity == 0) {
        return Err(StoreError::Invalid(format!(
            "part {} has quantity 0",
            part.part_id
        )));
    }
    Ok(())
}

/// Checks one sheet's build on its own: every object names this sheet and no
/// object GUID repeats.
pub(crate) fn validate_sheet_index(sheet: &SheetIndex) -> Result<()> {
    let mut seen = BTreeSet::new();
    for object in &sheet.objects {
        if object.sheet != sheet.source.sheet {
            return Err(StoreError::Invalid(format!(
                "object {} names sheet {} inside the build of sheet {}",
                object.guid, object.sheet, sheet.source.sheet
            )));
        }
        if !seen.insert(&object.guid) {
            return Err(StoreError::Invalid(format!(
                "object {} appears twice",
                object.guid
            )));
        }
    }
    Ok(())
}

/// Checks a full build: each sheet valid, sheet GUIDs unique and each
/// object on one sheet only.
pub(crate) fn validate_full_build(sheets: &[SheetIndex]) -> Result<()> {
    let mut sheet_ids = BTreeSet::new();
    let mut object_ids = BTreeSet::new();
    for sheet in sheets {
        validate_sheet_index(sheet)?;
        if !sheet_ids.insert(&sheet.source.sheet) {
            return Err(StoreError::Invalid(format!(
                "sheet {} appears twice",
                sheet.source.sheet
            )));
        }
        for object in &sheet.objects {
            if !object_ids.insert(&object.guid) {
                return Err(StoreError::Conflict(format!(
                    "object {} is indexed on more than one sheet",
                    object.guid
                )));
            }
        }
    }
    Ok(())
}

/// Error for a device whose main function is missing or not its own,
/// detected when a logical batch closes.
pub(crate) fn main_function_conflict(device: &Guid, function: &Guid) -> StoreError {
    StoreError::Conflict(format!(
        "device {device} names main function {function}, which does not exist or belongs to another device; \
         elect another main function in the same batch"
    ))
}

/// ASCII-case-insensitive substring test, the same rule SQLite's
/// `instr(lower(a), lower(b))` applies.
pub(crate) fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}
