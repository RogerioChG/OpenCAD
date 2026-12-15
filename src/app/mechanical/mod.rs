//! Camada de integração mecânica: operações diretas e síncronas da Session, vinculadas ao id de uma aba.
use crate::app::{Message, OpenCADStudio};
use crate::command::{CadCommand, CmdResult};
use crate::modules::mechanical::{
    interactive::{Apply, EditTarget, MechanicalCommand, PartFields},
    COMMANDS,
};
use document::Handle;
use iced::Task;
use ocs_session::mechanical;
use std::collections::{BTreeMap, BTreeSet};
pub(in crate::app) mod errors;
mod erase;
pub(in crate::app) use erase::expand_balloon_erase;

fn fields(input: mechanical::PartInput) -> PartFields {
    PartFields {
        code: input.code,
        description: input.description,
        material: input.material,
        revision: input.revision,
        variant: input.variant,
    }
}
fn input(fields: PartFields) -> mechanical::PartInput {
    mechanical::PartInput {
        code: fields.code,
        description: fields.description,
        material: fields.material,
        revision: fields.revision,
        variant: fields.variant,
    }
}

fn start(app: &mut OpenCADStudio, text: &str, i: usize) -> Option<Task<Message>> {
    let name = COMMANDS
        .iter()
        .copied()
        .find(|name| text.eq_ignore_ascii_case(name))?;
    if matches!(name, "OCMBOM" | "OCMAUDIT") {
        return Some(report(app, i, name));
    }
    let session = &app.tabs[i].scene.session;
    let parts = if matches!(
        name,
        "OCMEDIT" | "OCMCOPY" | "OCMPARTEDIT" | "OCMVIEWREF" | "OCMBALLOON" | "OCMITEMNUMBER"
    ) {
        match mechanical::part_inputs_by_handle(session) {
            Ok(parts) if !parts.is_empty() || name == "OCMEDIT" => parts
                .into_iter()
                .map(|(handle, p)| (handle.value(), fields(p)))
                .collect(),
            Ok(_) => {
                app.command_line.push_error(
                    crate::t!("No mechanical part references exist. Create one with OCMPARTREF.")
                        .as_ref(),
                );
                return Some(Task::none());
            }
            Err(error) => {
                app.command_line
                    .push_error(&errors::text(&error.to_string()));
                return Some(Task::none());
            }
        }
    } else {
        BTreeMap::new()
    };
    let selected = app.tabs[i].scene.selected_handles_in_order();
    let first = selected.first().copied();
    let mut cmd = MechanicalCommand::new(name, app.tabs[i].id, selected, parts);
    if matches!(name, "OCMEDIT" | "OCMBALLOON") {
        if let Ok(mechanical::LoadedDocument::Known(model)) =
            mechanical::load_document(&session.document)
        {
            if name == "OCMEDIT" {
                let mut targets = BTreeMap::new();
                for list in &model.parts_lists {
                    if matches!(
                        session.document.get_entity(Handle::new(list.entity_id)),
                        Some(document::EntityType::Table(_))
                    ) {
                        targets.insert(list.entity_id, EditTarget::PartsList);
                    }
                }
                for (id, members) in mechanical::linked_balloons(&session.document, &model) {
                    let part = model
                        .balloons
                        .iter()
                        .find(|b| b.id == id)
                        .and_then(|b| model.occurrences.iter().find(|o| o.id == b.occurrence_id))
                        .and_then(|o| o.entity_ids.first());
                    if let Some(&part) = part {
                        targets.extend(members.map(|h| (h.value(), EditTarget::Balloon(part))));
                    }
                }
                cmd.set_edit_targets(targets);
            } else if session.current_layout != "Model" && session.active_viewport.is_none() {
                // No papel a peça não é selecionável pela viewport. Liste um identificador por ocorrência.
                app.command_line
                    .push_output(&crate::t!("Part handle / Code / Description"));
                for occurrence in &model.occurrences {
                    let definition = model
                        .definitions
                        .iter()
                        .find(|d| d.id == occurrence.definition_id);
                    let handle = occurrence
                        .entity_ids
                        .iter()
                        .find(|&&h| session.document.get_entity(Handle::new(h)).is_some());
                    if let (Some(h), Some(d)) = (handle, definition) {
                        app.command_line.push_output(&format!(
                            "{h:X} / {} / {}",
                            d.properties.code, d.properties.description
                        ));
                    }
                }
            }
        }
    }
    if matches!(name, "OCMEDIT" | "OCMCENTER") {
        if let Some(h) = first {
            match cmd.on_entity_pick(h, glam::DVec3::ZERO) {
                CmdResult::Dispatch(line) => return apply(app, &line, i),
                CmdResult::ReportError(error) => {
                    app.command_line.push_error(&error);
                    return Some(Task::none());
                }
                _ => {}
            }
        }
    }
    if name == "OCMVIEWREF" {
        // A referência de origem já foi capturada. Reúna só a geometria da nova vista.
        app.tabs[i].scene.replace_selection_exact(&[]);
    }
    app.command_line.push_info(&cmd.prompt());
    app.tabs[i].active_cmd = Some(Box::new(cmd));
    Some(app.finish_dispatch(text))
}

inventory::submit!(crate::app::commands::AppCommandStart::new(COMMANDS, start));

fn report(app: &mut OpenCADStudio, i: usize, name: &str) -> Task<Message> {
    let mut task = Task::none();
    let result: Result<Vec<String>, String> = if name == "OCMBOM" {
        mechanical::bom(&app.tabs[i].scene.session)
            .map(|rows| {
                let mut lines = vec![crate::t!(
                    "Item | Code | Revision | Description | Quantity | Material | Variant"
                )
                .into_owned()];
                for row in rows {
                    lines.push(format!(
                        "{} | {} | {} | {} | {} | {} | {}",
                        row.item_number,
                        row.code,
                        row.revision,
                        row.description,
                        row.quantity,
                        row.material,
                        row.variant
                    ));
                }
                lines
            })
            .map_err(|e| e.to_string())
    } else {
        mechanical::audit(&app.tabs[i].scene.session)
            .map(|diagnostics| {
                let scene = &app.tabs[i].scene;
                let layouts: BTreeMap<_, _> = scene.layout_names().into_iter()
                    .map(|name| (scene.layout_block_handle(&name), name))
                    .filter(|(owner, _)| owner.is_valid())
                    .collect();
                let mut by_layout: BTreeMap<String, BTreeSet<Handle>> = BTreeMap::new();
                let mut lines = vec![];
                for d in diagnostics {
                    let label = match d.code.as_str() {
                        "MEC_DUPLICATE_ID" => crate::t!("Duplicate mechanical identity."),
                        "MEC_ORPHAN_REFERENCE" => crate::t!("Orphan mechanical reference."),
                        "MEC_MISSING_CODE" => crate::t!("Part code is missing."),
                        "MEC_STALE_PARTS_LIST" => {
                            crate::t!("Mechanical parts list is out of date.")
                        }
                        "MEC_STALE_BALLOON" => crate::t!("Mechanical balloon is out of date."),
                        "MEC_UNSUPPORTED_SCHEMA" => crate::t!(
                            "Unsupported mechanical data version; original data is preserved."
                        ),
                        "MEC_INVALID_UNITS" => crate::t!("Invalid mechanical units or lengths."),
                        "MEC_OCCURRENCE_CYCLE" => crate::t!("Cycle in physical part occurrences."),
                        "MEC_INVALID_ITEM_NUMBER" => {
                            crate::t!("Invalid or conflicting mechanical item number.")
                        }
                        "MEC_UNSUPPORTED_COPY" => crate::t!("Copied mechanical geometry is not a new physical occurrence. Reassociate it explicitly."),
                        _ => crate::t!("Mechanical diagnostic:"),
                    };
                    let locations = d
                        .handles
                        .iter()
                        .map(|&h| {
                            let label = format!("{:X}", h.value());
                            let Some(entity) = scene.session.document.get_entity(h) else {
                                return label;
                            };
                            let Some(name) = layouts.get(&entity.common().owner_handle) else {
                                return label;
                            };
                            by_layout.entry(name.clone()).or_default().insert(h);
                            format!("{label} ({name})")
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    lines.push(format!("{}  {label} [{}]", d.code, locations));
                }
                if lines.is_empty() {
                    lines.push(
                        crate::t!("No mechanical problems found in the supported F1 checks.")
                            .into_owned(),
                    );
                }
                // A seleção exata evita que grupos ou chamadas tragam entidades de outra aba.
                if by_layout.len() == 1 && app.tabs[i].active_block_edit.is_none() {
                    let target = by_layout.keys().next().unwrap();
                    if scene.session.current_layout != *target || scene.session.active_viewport.is_some() {
                        task = app.on_layout_switch(target.clone());
                    }
                }
                let scene = &mut app.tabs[i].scene;
                let mut handles = vec![];
                if scene.block_edit.block_edit_block.is_none() && scene.session.active_viewport.is_none() {
                    let walk = scene.current_space_walk_visible();
                    let scale = scene.displayed_annotation_scale_handle();
                    if let Some(candidates) = by_layout.get(&scene.session.current_layout) {
                        handles.extend(candidates.iter().copied().filter(|&h| {
                            scene.entity_belongs_to_active_space(h)
                                && scene.session.document.get_entity(h).is_some_and(|entity| {
                                    scene.entity_visible_for_offscreen(entity, false, scale, walk.as_ref(), None)
                                })
                        }));
                    }
                }
                scene.replace_selection_exact(&handles);
                if !handles.is_empty() {
                    scene.zoom_to_entities(&handles);
                }
                app.refresh_properties();
                lines
            })
            .map_err(|e| e.to_string())
    };
    match result {
        Ok(lines) => {
            for line in lines {
                app.command_line.push_output(&line);
            }
        }
        Err(e) => app.command_line.push_error(&errors::text(&e)),
    }
    task
}

fn apply_operation(
    app: &mut OpenCADStudio,
    i: usize,
    request: Apply,
    captured: bool,
) -> Result<Option<mechanical::RepresentationReport>, String> {
    if request.document != app.tabs[i].id {
        return Err(crate::t!("The mechanical command belongs to another drawing.").into_owned());
    }
    let handles: Vec<_> = request.handles.into_iter().map(Handle::new).collect();
    let session = &mut app.tabs[i].scene.session;
    let occurrence = |session: &ocs_session::Session| {
        let h = request
            .target
            .ok_or_else(|| crate::t!("Select an existing mechanical part.").into_owned())?;
        mechanical::occurrence_for_handle(session, Handle::new(h)).map_err(|e| e.to_string())
    };
    let position = || {
        request
            .position
            .filter(|p| p.iter().all(|v| v.is_finite()))
            .ok_or_else(|| crate::t!("Specify a finite mechanical insertion point.").into_owned())
    };
    let result = match request.command.as_str() {
        "OCMSETUP" => {
            let profile = if request.company_metric {
                mechanical::MechanicalProfile::company_metric()
            } else {
                mechanical::MechanicalProfile::metric()
            };
            (if captured {
                mechanical::apply_profile_captured
            } else {
                mechanical::apply_profile
            })(session, profile)
            .map(|_| ())
        }
        "OCMCOPY" => {
            let id = occurrence(session)?;
            let base = request.anchor.ok_or("Missing base point")?;
            let dest = position()?;
            let offset = std::array::from_fn(|axis| dest[axis] - base[axis]);
            if offset == [0.; 3] {
                return Err("Specify distinct mechanical points".into());
            }
            mechanical::copy_occurrence(session, &id, offset).map(|_| ())
        }
        "OCMCENTER" => if let Some(h) = request.target {
            mechanical::center_mark(session, Handle::new(h))
        } else {
            mechanical::center_line(
                session,
                request.anchor.ok_or("Missing first point")?,
                position()?,
            )
        }
        .map(|_| ()),
        "OCMCONSTRUCTION" => {
            let base = request.anchor.unwrap_or(position()?);
            mechanical::construction_line(
                session,
                base,
                request.direction.ok_or("Missing construction direction")?,
            )
            .map(|_| ())
        }
        "OCMPARTREF" => (if captured {
            mechanical::reference_part_captured
        } else {
            mechanical::reference_part
        })(session, &handles, input(request.fields))
        .map(|_| ()),
        "OCMPARTEDIT" => {
            let id = occurrence(session)?;
            (if captured {
                mechanical::edit_part_captured
            } else {
                mechanical::edit_part
            })(session, &id, input(request.fields))
        }
        "OCMVIEWREF" => {
            let id = occurrence(session)?;
            (if captured {
                mechanical::add_view_captured
            } else {
                mechanical::add_view
            })(session, &id, &handles)
            .map(|_| ())
        }
        "OCMPARTSLIST" => (if captured {
            mechanical::create_parts_list_with_headers_captured
        } else {
            mechanical::create_parts_list_with_headers
        })(
            session,
            position()?,
            [
                "Item",
                "Code",
                "Description",
                "Material",
                "Revision",
                "Variant",
                "Quantity",
            ]
            .map(|source| crate::t!(source).into_owned()),
        )
        .map(|_| ()),
        "OCMBALLOON" => {
            let id = occurrence(session)?;
            let anchor = request
                .anchor
                .filter(|p| p.iter().all(|v| v.is_finite()))
                .ok_or_else(|| crate::t!("Specify a finite balloon arrow point.").into_owned())?;
            (if captured {
                mechanical::create_balloon_captured
            } else {
                mechanical::create_balloon
            })(session, &id, anchor, position()?)
            .map(|_| ())
        }
        "OCMRENUMBER" => (if captured {
            mechanical::renumber_captured
        } else {
            mechanical::renumber
        })(session),
        "OCMITEMNUMBER" => {
            let id = occurrence(session)?;
            (if captured {
                mechanical::set_item_number_captured
            } else {
                mechanical::set_item_number
            })(session, &id, request.item_number)
        }
        "OCMUPDATE" if captured => {
            return mechanical::update_captured(session)
                .map(Some)
                .map_err(|e| e.to_string())
        }
        "OCMUPDATE" => mechanical::update(session),
        _ => return Err(crate::t!("Unknown mechanical operation.").into_owned()),
    };
    result.map(|_| None).map_err(|e| e.to_string())
}

fn apply(app: &mut OpenCADStudio, text: &str, i: usize) -> Option<Task<Message>> {
    let result = text
        .split_once(' ')
        .and_then(|(_, json)| serde_json::from_str::<Apply>(json).ok());
    let Some(request) = result else {
        app.command_line
            .push_error(crate::t!("Invalid mechanical command input.").as_ref());
        return Some(Task::none());
    };
    // Verifica a origem antes de abrir o histórico, inclusive quando o payload vem de automação.
    if request.document != app.tabs[i].id {
        app.command_line
            .push_error(crate::t!("The mechanical command belongs to another drawing.").as_ref());
        return Some(Task::none());
    }
    let name = request.command.clone();
    app.finish_pending_history(i);
    let depth = app.tabs[i].history.undo_stack.len();
    let structure_before = app.tabs[i].scene.session.document.snapshot_structure();
    let entities_before: BTreeMap<_, _> = app.tabs[i]
        .scene
        .session
        .document
        .entities()
        .map(|e| {
            (
                e.common().handle,
                app.tabs[i]
                    .scene
                    .session
                    .document
                    .get_entity_arc(e.common().handle)
                    .unwrap(),
            )
        })
        .collect();
    // O nascimento da captura é provado de forma síncrona; um Some pendente herdado de um
    // escopo externo/de plugin/de grafo nunca é permissão para novo reparo ou renovação.
    let pending_was_none = app.tabs[i].history.pending.is_none();
    let drawing = app.tabs[i].id;
    let dirty_before = app.tabs[i].dirty;
    let layout_before = app.tabs[i].scene.session.current_layout.clone();
    let selected_before: std::collections::BTreeSet<_> = app.tabs[i].scene.session.selection_set.selected.iter().copied().collect();
    let graph_before = app.graph_undo_open;
    app.push_undo_snapshot(i, name.clone());
    let own_recorder = app.tabs[i].history.pending.as_ref().filter(|pending| {
        pending_was_none && !graph_before && !app.graph_undo_open
            && app.tabs[i].id == drawing && request.document == drawing
            && !pending.plugin_owned && !pending.held && pending.graph_before.is_none()
            && pending.structure_before == structure_before
            && pending.dirty_before == dirty_before && pending.current_layout == layout_before
            && pending.selected_before.iter().copied().collect::<std::collections::BTreeSet<_>>() == selected_before
    }).map(|pending| pending.recorder.clone());
    let captured = own_recorder.as_ref().is_some_and(|recorder| {
        app.tabs[i].history.pending.as_ref().is_some_and(|pending| std::sync::Arc::ptr_eq(recorder, &pending.recorder))
    });
    let result = apply_operation(app, i, request, captured);
    // As operações próprias geraram todas as imagens no candidato da Session antes
    // do commit. Mantenha só o caminho antigo de autoria para operações unidas/externas;
    // seu auxiliar genérico estreito não pode reparar/renovar uma prova própria de mesma receita.
    if result.is_ok() && !captured {
        // A Session deixa as TABLEs alteradas em modo de células. Gere as imagens
        // derivadas delas dentro deste mesmo instantâneo, sem acomodação/ajuste automático de autoria.
        // Um Arc clonado igual não é mudança de conteúdo e precisa continuar sem efeito.
        let changed_tables: Vec<_> = app.tabs[i]
            .scene
            .session
            .document
            .entities()
            .filter_map(|entity| match entity {
                document::EntityType::Table(_) => {
                    let handle = entity.common().handle;
                    entities_before
                        .get(&handle)
                        .is_none_or(|before| before.as_ref() != entity)
                        .then_some(handle)
                }
                _ => None,
            })
            .collect();
        if !changed_tables.is_empty() {
            app.tabs[i].scene.refresh_derived_tables(&changed_tables);
        }
    }
    if result.is_ok() && captured {
        // A Session já gerou a representação persistente sob captura.
        // Mantém a contabilidade normal de Save-live da Scene sem acionar outra
        // passada de autoria/geração após a publicação.
        let modified_tables: Vec<_> = app.tabs[i].scene.session.document.entities()
            .filter_map(|entity| match entity {
                document::EntityType::Table(_) => {
                    let h = entity.common().handle;
                    entities_before.get(&h).is_none_or(|before| before.as_ref() != entity).then_some(h)
                }
                _ => None,
            }).collect();
        app.tabs[i].scene.note_tables_modified(&modified_tables);
    }
    let structure_after = app.tabs[i].scene.session.document.snapshot_structure();
    let document = &app.tabs[i].scene.session.document;
    let changed = structure_before != structure_after
        || document.entities().count() != entities_before.len()
        || entities_before.iter().any(|(h, before)| {
            document
                .get_entity(*h)
                .is_none_or(|after| before.as_ref() != after)
        });
    // dirty_after faz parte do instantâneo. Defina-o antes de fechar um passo bem-sucedido.
    if result.is_ok() && changed {
        app.tabs[i].dirty = true;
    }
    app.finish_pending_history(i);
    match result {
        Ok(report) => {
            if let Some(report) = report {
                for (handle, reason) in report.not_applicable {
                    app.command_line.push_output(&format!("MEC_REPRESENTATION_NOT_APPLICABLE [{handle}]: {reason}"));
                }
            }
            if changed {
                // A Session altera o Document diretamente: atualize também a época de renderização.
                app.tabs[i].scene.rebuild_derived_caches();
                app.refresh_layer_panel();
            }
            app.command_line.push_output(&format!(
                "{name}  {}",
                crate::t!("Mechanical operation completed.")
            ));
        }
        Err(error) => {
            // A Session prepara as mutações; defenda também contra uma futura falha parcial.
            let steps = app.tabs[i].history.undo_stack.len().saturating_sub(depth);
            if steps > 0 {
                app.undo_entries_reported(steps, false);
                drop(app.tabs[i].history.take_redo());
            }
            app.command_line.push_error(&errors::text(&error));
        }
    }
    Some(Task::none())
}
inventory::submit!(crate::app::commands::AppCommandPrefix {
    prefix: "_OCMAPPLY ",
    start: apply
});

#[cfg(test)]
mod tests;
