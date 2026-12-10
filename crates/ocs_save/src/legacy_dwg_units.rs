//! R14 has no native INSUNITS header slot. Carry the explicit source value in
//! an owned, versioned XRecord, rather than guessing millimeters from a profile
//! or MEASUREMENT. The pinned raw codec remains unchanged.

use document::objects::{ObjectType, XRecord, XRecordEntry, XRecordValue};
use document::{Document, DxfVersion, Handle};

const KEY: &str = "OCS_HEADER_INSUNITS";
const VERSION: i16 = 1;

fn record(doc: &Document) -> Result<Option<(Handle, i16)>, String> {
    let Some(root) = doc.named_objects_dictionary() else {
        return if doc.header.named_objects_dict_handle.is_null() {
            Ok(None)
        } else {
            Err("Cannot preserve R14 INSUNITS: invalid named objects dictionary".into())
        };
    };
    let mut entries = root
        .entries
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case(KEY));
    let Some((_, handle)) = entries.next() else {
        return Ok(None);
    };
    if entries.next().is_some() {
        return Err("Cannot preserve R14 INSUNITS: duplicate compatibility record".into());
    }
    let Some(ObjectType::XRecord(record)) = doc.objects.get(handle) else {
        return Err("Cannot preserve R14 INSUNITS: compatibility record has the wrong type".into());
    };
    if !record.entries_complete || record.owner != root.handle {
        return Err(
            "Cannot preserve R14 INSUNITS: incomplete or orphaned compatibility record".into(),
        );
    }
    match record.entries.as_slice() {
        [XRecordEntry { code: 70, value: XRecordValue::Int16(VERSION) },
         XRecordEntry { code: 71, value: XRecordValue::Int16(units) }] => Ok(Some((*handle, *units))),
        _ => Err("Cannot preserve R14 INSUNITS: unknown or corrupt compatibility record; original payload preserved".into()),
    }
}

fn entries(units: i16) -> Vec<XRecordEntry> {
    vec![
        XRecordEntry::new(70, XRecordValue::Int16(VERSION)),
        XRecordEntry::new(71, XRecordValue::Int16(units)),
    ]
}

/// Call on a save snapshot before passing it to the raw DWG writer. Does not
/// change units, geometry, MEASUREMENT, or any preexisting handles. Future or
/// corrupt records are rejected before mutation, including before allocation.
pub fn prepare_legacy_dwg_units(doc: &mut Document) -> Result<(), String> {
    if doc.version != DxfVersion::AC1014 {
        return Ok(());
    }
    if let Some((handle, saved)) = record(doc)? {
        if saved != doc.header.insertion_units {
            let units = doc.header.insertion_units;
            if let Some(ObjectType::XRecord(record)) = doc.objects.get_mut(&handle) {
                record.entries = entries(units);
            }
        }
        return Ok(());
    }
    let root = doc.ensure_named_objects_dictionary();
    let handle = doc.allocate_handle();
    let mut record = XRecord::named(KEY);
    record.handle = handle;
    record.owner = root;
    record.entries = entries(doc.header.insertion_units);
    doc.objects.insert(handle, ObjectType::XRecord(record));
    if let Some(ObjectType::Dictionary(root)) = doc.objects.get_mut(&root) {
        root.insert(KEY, handle);
        root.hard_owner_entries.push(KEY.into());
    }
    Ok(())
}

/// Restore only an explicit value written by OpenCAD. An ordinary R14 drawing
/// without this record retains the codec's unitless value. R2000+ native header
/// values take precedence over any older compatibility record.
pub fn restore_legacy_dwg_units(doc: &mut Document) -> Result<(), String> {
    if doc.version != DxfVersion::AC1014 {
        return Ok(());
    }
    if let Some((_, units)) = record(doc)? {
        doc.header.insertion_units = units;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
