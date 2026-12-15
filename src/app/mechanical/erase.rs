//! A seleção de qualquer parte do balão apaga o conjunto no instantâneo do ERASE.
use super::*;
use mechanical::{linked_balloons, load_document, LoadedDocument, MechanicalDocument};
use std::collections::BTreeSet;

pub(in crate::app) fn expand_balloon_erase(
    app: &mut OpenCADStudio,
    i: usize,
    handles: &mut Vec<Handle>,
) -> Result<Option<MechanicalDocument>, ()> {
    let scene = &app.tabs[i].scene;
    let doc = &scene.session.document;
    if !handles.iter().any(|h| {
        matches!(
            doc.get_entity(*h),
            Some(
                document::EntityType::Text(_)
                    | document::EntityType::Circle(_)
                    | document::EntityType::Leader(_)
            )
        )
    }) {
        return Ok(None);
    }
    let Ok(LoadedDocument::Known(mut model)) = load_document(doc) else {
        return Ok(None);
    };
    let selected: BTreeSet<_> = handles.iter().copied().collect();
    let mut extra = BTreeSet::new();
    for (id, members) in linked_balloons(doc, &model) {
        if !members.iter().any(|h| selected.contains(h)) {
            continue;
        }
        if members.iter().any(|&h| {
            scene.is_layer_locked(h)
                || scene.session.is_reference_only(h)
                || scene.native_edit_disabled(h)
        }) {
            app.command_line
                .push_error(&crate::t!("Unlock all balloon components before erasing."));
            return Err(());
        }
        model.remove_balloon(id);
        extra.extend(members);
    }
    if extra.is_empty() {
        return Ok(None);
    }
    handles.extend(extra.difference(&selected).copied());
    Ok(Some(model))
}
