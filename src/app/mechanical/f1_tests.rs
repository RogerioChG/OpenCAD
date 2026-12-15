use super::*;
use mechanical::{LoadedDocument, MechanicalDocument, MechanicalProfile};

fn state(app: &OpenCADStudio) -> MechanicalDocument {
    let LoadedDocument::Known(model) =
        mechanical::load_document(&app.tabs[app.active_tab].scene.session.document).unwrap()
    else {
        panic!("estado mecânico ausente")
    };
    model
}

fn clean(app: &OpenCADStudio) {
    assert_eq!(
        mechanical::audit(&app.tabs[app.active_tab].scene.session).unwrap(),
        vec![]
    );
}

fn setup(app: &mut OpenCADStudio, keyword: &str) {
    let _ = app.dispatch_ribbon_command("OCMSETUP");
    text(app, keyword);
}

fn documented() -> (OpenCADStudio, Handle) {
    let mut app = app();
    setup(&mut app, "METRIC");
    let h = line(&mut app, 0.);
    reference(&mut app, h, "P1");
    let _ = app.dispatch_command("OCMPARTSLIST");
    point(&mut app, 50., 80.);
    for y in [20., 40.] {
        select(&mut app, h);
        let _ = app.dispatch_command("OCMBALLOON");
        point(&mut app, 5., 0.);
        point(&mut app, 20., y);
    }
    clean(&app);
    assert_eq!(state(&app).balloons.len(), 2);
    (app, h)
}

#[test]
fn erase_balloon_or_single_member_is_one_step_including_state() {
    for selected in [None, Some(0), Some(1), Some(2)] {
        let (mut app, _) = documented();
        let i = app.active_tab;
        let model = state(&app);
        let doc = &app.tabs[i].scene.session.document;
        let parts = mechanical::linked_balloons(doc, &model)[0].1;
        let table = Handle::new(model.parts_lists[0].entity_id);
        let original_table = doc.get_entity_arc(table).unwrap();
        let depth = app.tabs[i].history.undo_stack.len();
        if let Some(k) = selected {
            select(&mut app, parts[k]);
        } else {
            app.tabs[i].scene.replace_selection_exact(&parts);
        }
        let _ = app.dispatch_command("ERASE");
        app.finish_pending_history(i);
        assert_eq!(app.tabs[i].history.undo_stack.len(), depth + 1);
        let erased = |app: &OpenCADStudio| {
            let doc = &app.tabs[i].scene.session.document;
            assert!(parts.iter().all(|h| doc.get_entity(*h).is_none()));
            assert_eq!(doc.get_entity(table), Some(original_table.as_ref()));
            assert_eq!(state(app).balloons, model.balloons[1..]);
            assert_eq!(rows(app)[0].quantity, 1);
            clean(app);
        };
        erased(&app);
        app.undo_active_tab();
        assert_eq!(state(&app), model);
        clean(&app);
        app.redo_active_tab();
        erased(&app);
    }
}

#[test]
fn company_profile_preserves_old_entities_and_undo_restores_profile() {
    let (mut app, h) = documented();
    let i = app.active_tab;
    let before = app.tabs[i].scene.session.document.clone();
    setup(&mut app, "COMPANY");
    assert_eq!(
        state(&app).profile,
        Some(MechanicalProfile::company_metric())
    );
    for entity in before.entities() {
        assert_eq!(
            app.tabs[i]
                .scene
                .session
                .document
                .get_entity(entity.common().handle),
            Some(entity)
        );
    }
    let depth = app.tabs[i].history.undo_stack.len();
    let company = app.tabs[i].scene.session.document.clone();
    setup(&mut app, "COMPANY");
    assert_eq!(app.tabs[i].history.undo_stack.len(), depth);
    assert!(app.tabs[i].scene.session.document == company);
    app.undo_active_tab();
    assert_eq!(state(&app).profile, Some(MechanicalProfile::metric()));
    assert!(!app.tabs[i]
        .scene
        .session
        .document
        .layers
        .contains("OCM_EMP_CENTER"));
    app.redo_active_tab();
    select(&mut app, h);
    let _ = app.dispatch_ribbon_command("OCMBALLOON");
    point(&mut app, 1., 1.);
    point(&mut app, 45., 45.);
    let _ = app.dispatch_ribbon_command("OCMPARTSLIST");
    point(&mut app, 0., 120.);
    let model = state(&app);
    assert_eq!((model.balloons.len(), model.parts_lists.len()), (3, 2));
    let doc = &app.tabs[i].scene.session.document;
    let Some(EntityType::Text(label)) = doc.get_entity(Handle::new(model.balloons[2].entity_id))
    else {
        panic!()
    };
    assert_eq!(label.common.layer, "OCM_EMP_BALLOON");
    assert_eq!(label.style, "OCM_EMP_1");
    assert_eq!(label.height, 3.5);
    let Some(EntityType::Table(table)) =
        doc.get_entity(Handle::new(model.parts_lists[1].entity_id))
    else {
        panic!()
    };
    assert_eq!(table.common.layer, "OCM_EMP_PARTSLIST");
    assert_eq!(
        table.base_style.as_ref().unwrap().text_style_name,
        "OCM_EMP_1"
    );
    clean(&app);
}

#[test]
fn contextual_edit_routes_parts_balloons_and_lists_and_rejects_plain_geometry() {
    let (mut app, h) = documented();
    let i = app.active_tab;
    select(&mut app, h);
    let _ = app.dispatch_ribbon_command("OCMEDIT");
    text(&mut app, "P2");
    for _ in 0..4 {
        enter(&mut app);
    }
    assert_eq!(rows(&app)[0].code, "P2");
    let model = state(&app);
    let circle = mechanical::linked_balloons(&app.tabs[i].scene.session.document, &model)[0].1[1];
    app.tabs[i].scene.replace_selection_exact(&[]);
    let _ = app.dispatch_command("OCMEDIT");
    let _ = app.feed_command(StepInput::EntityPick(circle, DVec3::ZERO));
    text(&mut app, "17");
    assert_eq!(rows(&app)[0].item_number, 17);
    clean(&app);
    let table = Handle::new(model.parts_lists[0].entity_id);
    let Some(EntityType::Table(t)) = app.tabs[i].scene.session.document.get_entity_mut(table)
    else {
        panic!()
    };
    t.set_cell_text(1, 1, "stale");
    select(&mut app, table);
    let _ = app.dispatch_command("OCMEDIT");
    text(&mut app, "APPLY");
    clean(&app);
    let plain = line(&mut app, 4.);
    select(&mut app, plain);
    app.command_line.last_error = None;
    let _ = app.dispatch_command("OCMEDIT");
    assert!(app.command_line.last_error.is_some());
    assert!(app.tabs[i].active_cmd.is_none());
}

#[test]
fn semantic_copy_translates_a_shared_definition_in_one_step() {
    let (mut app, h) = documented();
    let i = app.active_tab;
    let before = state(&app);
    select(&mut app, h);
    let depth = app.tabs[i].history.undo_stack.len();
    let _ = app.dispatch_ribbon_command("OCMCOPY");
    point(&mut app, 2., 3.);
    point(&mut app, 32., 13.);
    let after = state(&app);
    assert_eq!(after.definitions, before.definitions);
    assert_eq!(after.occurrences.len(), 2);
    let copy = &after.occurrences[1];
    assert_ne!(copy.id, before.occurrences[0].id);
    assert_eq!(copy.definition_id, before.occurrences[0].definition_id);
    let Some(EntityType::Line(line)) = app.tabs[i]
        .scene
        .session
        .document
        .get_entity(Handle::new(copy.entity_ids[0]))
    else {
        panic!()
    };
    assert_eq!(line.start, Vector3::new(30., 10., 0.));
    assert_eq!(rows(&app)[0].quantity, 2);
    assert_eq!(app.tabs[i].history.undo_stack.len(), depth + 1);
    clean(&app);
    app.undo_active_tab();
    assert_eq!(state(&app), before);
    clean(&app);
    app.redo_active_tab();
    assert_eq!(state(&app), after);
    clean(&app);
}

#[test]
fn center_marks_and_two_point_axis_use_company_layer_and_single_undo() {
    let mut app = app();
    let i = app.active_tab;
    setup(&mut app, "COMPANY");
    let count = |app: &OpenCADStudio| {
        app.tabs[i]
            .scene
            .session
            .document
            .entities()
            .filter(|e| matches!(e,EntityType::Line(l) if l.common.layer=="OCM_EMP_CENTER"))
            .count()
    };
    for entity in [
        EntityType::Circle(document::entities::Circle::from_center_radius(
            Vector3::ZERO,
            5.,
        )),
        EntityType::Arc(document::entities::Arc::new()),
    ] {
        let h = app.tabs[i].scene.add_entity(entity);
        select(&mut app, h);
        let _ = app.dispatch_ribbon_command("OCMCENTER");
        assert_eq!(count(&app), 2);
        app.undo_active_tab();
        assert_eq!(count(&app), 0);
    }
    app.tabs[i].scene.replace_selection_exact(&[]);
    let _ = app.dispatch_command("OCMCENTER");
    text(&mut app, "LINE");
    point(&mut app, 2., 3.);
    point(&mut app, 5., 6.);
    assert_eq!(count(&app), 1);
    app.undo_active_tab();
    assert_eq!(count(&app), 0);
}

#[test]
fn construction_directions_create_nonplotting_xlines() {
    let mut app = app();
    setup(&mut app, "METRIC");
    let i = app.active_tab;
    for (mode, expected) in [
        ("H", Vector3::UNIT_X),
        ("V", Vector3::UNIT_Y),
        ("A", Vector3::new(1., 1., 0.).normalize()),
        ("2P", Vector3::new(3., 4., 0.).normalize()),
    ] {
        let _ = app.dispatch_ribbon_command("OCMCONSTRUCTION");
        text(&mut app, mode);
        if mode == "A" {
            text(&mut app, "45");
        }
        point(&mut app, 1., 2.);
        if mode == "2P" {
            point(&mut app, 4., 6.);
        }
        let doc = &app.tabs[i].scene.session.document;
        let line = doc
            .entities()
            .find_map(|e| {
                if let EntityType::XLine(x) = e {
                    Some(x)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(line.common.layer, "OCM_CONSTRUCTION");
        assert!(!doc.layers.get(&line.common.layer).unwrap().is_plottable);
        assert_eq!(line.base_point, Vector3::new(1., 2., 0.));
        assert!((line.direction - expected).length() < 1e-10);
        app.undo_active_tab();
        assert!(!app.tabs[i]
            .scene
            .session
            .document
            .entities()
            .any(|e| matches!(e, EntityType::XLine(_))));
    }
}

#[test]
fn paper_balloon_uses_explicit_model_part_handle() {
    let mut app = app();
    setup(&mut app, "METRIC");
    let i = app.active_tab;
    let h = line(&mut app, 0.);
    reference(&mut app, h, "PAPER");
    let b = line(&mut app, 10.);
    reference(&mut app, b, "B");
    let side = line(&mut app, 20.);
    select(&mut app, h);
    let _ = app.dispatch_command("OCMVIEWREF");
    let _ = app.feed_command(StepInput::SelectionComplete(vec![side]));
    enter(&mut app);
    app.tabs[i]
        .scene
        .session
        .document
        .add_layout("Folha")
        .unwrap();
    app.tabs[i].scene.set_current_layout("Folha".into());
    app.tabs[i].scene.replace_selection_exact(&[]);
    let _ = app.dispatch_command("OCMPARTSLIST");
    point(&mut app, 20., 50.);
    let _ = app.dispatch_command("OCMBALLOON");
    let handle = format!("{:X}", h.value());
    assert!(app
        .command_line
        .history_plain_text()
        .contains(&format!("{handle} / PAPER")));
    text(&mut app, &handle);
    point(&mut app, 1., 1.);
    point(&mut app, 10., 10.);
    let _ = app.dispatch_command("OCMBALLOON");
    text(&mut app, &format!("{:X}", b.value()));
    point(&mut app, 1., 20.);
    point(&mut app, 10., 30.);
    let _ = app.dispatch_command("OCMRENUMBER");
    text(&mut app, "APPLY");
    let model = state(&app);
    let session = &app.tabs[i].scene.session;
    let owner = session
        .find_layout(|name| name == "Folha")
        .unwrap()
        .1
        .block_record;
    for id in [model.balloons[0].entity_id, model.parts_lists[0].entity_id] {
        assert_eq!(
            session
                .document
                .get_entity(Handle::new(id))
                .unwrap()
                .common()
                .owner_handle,
            owner
        );
    }
    assert_eq!(
        (
            model.occurrences.len(),
            model.views.len(),
            model.parts_lists.len(),
            model.balloons.len()
        ),
        (2, 1, 1, 2)
    );
    let expected = rows(&app);
    assert_eq!(
        expected.iter().map(|r| r.quantity).collect::<Vec<_>>(),
        [1, 1]
    );
    clean(&app);
    let dir = tempfile::tempdir().unwrap();
    for format in ["dwg", "dxf"] {
        for pass in 1..=2 {
            let path = dir.path().join(format!("folha-{pass}.{format}"));
            let saved =
                app.automation_op(&serde_json::json!({"op":"save","path":path}).to_string());
            assert_eq!(saved["ok"], true, "{saved}");
            close_saved_mechanical_editor(&mut app, &path);
            // Cada reabertura usa um editor limpo, sem cache de documentos ou de requisições.
            app = OpenCADStudio::new_for_test();
            let opened =
                app.automation_op(&serde_json::json!({"op":"open","path":path}).to_string());
            assert_eq!(opened["ok"], true, "{opened}");
            assert_reopened_mechanical_editor(&app, &path, &opened);
            let s = &app.tabs[app.active_tab].scene.session;
            assert_eq!(s.document.version, document::DxfVersion::AC1032);
            assert_eq!(state(&app), model);
            assert_eq!(rows(&app), expected);
            assert_eq!(
                mechanical::occurrence_for_handle(s, h).unwrap(),
                mechanical::occurrence_for_handle(s, side).unwrap()
            );
            clean(&app);
            app.command_line.last_error = None;
            let _ = app.dispatch_command("OCMUPDATE");
            text(&mut app, "APPLY");
            assert!(app.command_line.last_error.is_none());
            assert_eq!(state(&app), model);
            clean(&app);
        }
    }
}

#[test]
fn protected_balloon_component_prevents_partial_erase() {
    let (mut app, _) = documented();
    let i = app.active_tab;
    let model = state(&app);
    let doc = &mut app.tabs[i].scene.session.document;
    let members = mechanical::linked_balloons(doc, &model)[0].1;
    doc.get_entity_mut(members[1]).unwrap().common_mut().layer = "OCM_CENTER".into();
    doc.layers.get_mut("OCM_CENTER").unwrap().flags.locked = true;
    let before = doc.clone();
    select(&mut app, members[2]);
    app.command_line.last_error = None;
    let depth = app.tabs[i].history.undo_stack.len();
    let _ = app.dispatch_command("ERASE");
    assert!(app.command_line.last_error.is_some());
    assert_eq!(app.tabs[i].history.undo_stack.len(), depth);
    assert!(app.tabs[i].scene.session.document == before);
    clean(&app);
}

fn two_lists() -> (OpenCADStudio, Handle, Handle) {
    let mut app = app();
    setup(&mut app, "METRIC");
    let h = line(&mut app, 0.);
    reference(&mut app, h, "P1");
    for (space, x) in [("Model", 400.), ("Layout1", 20.)] {
        let _ = app.on_layout_switch(space.into());
        let _ = app.dispatch_command("OCMPARTSLIST");
        point(&mut app, x, 80.);
    }
    clean(&app);
    let lists = state(&app).parts_lists;
    (
        app,
        Handle::new(lists[0].entity_id),
        Handle::new(lists[1].entity_id),
    )
}

fn damage(app: &mut OpenCADStudio, h: Handle) {
    let Some(EntityType::Table(table)) = app.tabs[app.active_tab]
        .scene
        .session
        .document
        .get_entity_mut(h)
    else {
        panic!()
    };
    table.set_cell_text(1, 2, "AVARIA");
}

#[test]
fn audit_switches_to_the_only_owner_and_limits_mixed_selection() {
    let (mut app, model, paper) = two_lists();
    let i = app.active_tab;
    for (from, to, h) in [("Model", "Layout1", paper), ("Layout1", "Model", model)] {
        damage(&mut app, h);
        let _ = app.on_layout_switch(from.into());
        let _ = app.dispatch_command("OCMAUDIT");
        let scene = &app.tabs[i].scene;
        assert_eq!(scene.session.current_layout, to);
        assert_eq!(scene.selected_handles_in_order(), [h]);
        assert!(scene.entity_belongs_to_active_space(h));
        assert_eq!(scene.view_state.camera.borrow().target.x > 400., h == model);
        public_update(&mut app);
        clean(&app);
    }
    damage(&mut app, model);
    damage(&mut app, paper);
    for (space, h) in [("Layout1", paper), ("Model", model)] {
        let _ = app.on_layout_switch(space.into());
        let _ = app.dispatch_command("OCMAUDIT");
        assert_eq!(app.tabs[i].scene.session.current_layout, space);
        assert_eq!(app.tabs[i].scene.selected_handles_in_order(), [h]);
        assert!(app
            .command_line
            .history_plain_text()
            .contains(&format!("{:X} (Layout1)", paper.value())));
    }
    let _ = app.dispatch_command("ERASE");
    assert!(app.tabs[i]
        .scene
        .session
        .document
        .get_entity(model)
        .is_none());
    assert!(app.tabs[i]
        .scene
        .session
        .document
        .get_entity(paper)
        .is_some());
}

#[test]
fn audit_of_a_deleted_list_clears_selection_before_erase() {
    let (mut app, model, paper) = two_lists();
    let i = app.active_tab;
    select(&mut app, paper);
    let _ = app.dispatch_command("ERASE");
    let _ = app.on_layout_switch("Model".into());
    select(&mut app, model);
    let _ = app.dispatch_command("OCMAUDIT");
    assert!(app
        .command_line
        .history_plain_text()
        .contains("MEC_ORPHAN_REFERENCE"));
    assert!(app.tabs[i].scene.selected_handles_in_order().is_empty());
    let _ = app.dispatch_command("ERASE");
    assert!(app.tabs[i]
        .scene
        .session
        .document
        .get_entity(model)
        .is_some());
}

#[test]
fn audit_from_third_layout_leaves_no_invisible_erase_target() {
    let (mut app, model, paper) = two_lists();
    let i = app.active_tab;
    damage(&mut app, model);
    damage(&mut app, paper);
    app.tabs[i]
        .scene
        .session
        .document
        .add_layout("Folha")
        .unwrap();
    let _ = app.on_layout_switch("Folha".into());
    let _ = app.dispatch_command("OCMAUDIT");
    assert!(app.tabs[i].scene.selected_handles_in_order().is_empty());
    let _ = app.dispatch_command("ERASE");
    for h in [model, paper] {
        assert!(app.tabs[i].scene.session.document.get_entity(h).is_some());
    }
}
