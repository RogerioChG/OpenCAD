use super::*;
use crate::ui::command_line::CommandLineMsg;

fn open(app: &mut OpenCADStudio, n: usize) -> usize {
    let id = app
        .palettes
        .electrical
        .project
        .session
        .as_ref()
        .unwrap()
        .manifest
        .sheets[n]
        .id
        .to_string();
    let task = app.project_open_sheet(&id);
    drive(app, task);
    app.apply_open_live_tasks();
    app.active_tab
}

/// Grava o manifesto como AEPROJECTPROPERTIES/AESHEETPROPERTIES: o que mudou
/// nas configurações efetivas vai ao WD_M de cada folha (F2-06).
fn publish(app: &mut OpenCADStudio, next: Manifest) {
    let session = app.palettes.electrical.project.session.as_mut().unwrap();
    let changes = super::operations::settings_changes(&session.manifest, &next);
    run(session.save_manifest(next)).unwrap();
    app.apply_manifest_settings(changes);
}

fn attr(app: &OpenCADStudio, i: usize, name: &str) -> String {
    let key = app.electrical_snapshot(i).schematic.components[0].key;
    app.el_insert(i, key)
        .unwrap()
        .attributes
        .iter()
        .find(|a| a.tag == name)
        .map(|a| a.value.clone())
        .unwrap_or_default()
}

fn move_parent(app: &mut OpenCADStudio, i: usize) {
    app.active_tab = i;
    let key = app.electrical_snapshot(i).schematic.components[0].key;
    app.tabs[i].scene.session.selection_set.selected = [document::Handle::new(key)].into_iter().collect();
    for line in ["MOVE", "0,0", "0,-20"] {
        let _ = app.update(Message::CommandInput(line.into()));
        let _ = app.update(Message::CommandLine(CommandLineMsg::Submit));
    }
}

#[test]
fn f2a_cross_sheet_references_open_and_undo() {
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    let before = attr(&app, b, "XREF");
    move_parent(&mut app, a);
    assert_eq!(attr(&app, b, "XREF"), "1-101");
    assert_eq!(attr(&app, a, "XREFNO"), "2-100");
    app.undo_steps(1);
    assert_eq!(attr(&app, b, "XREF"), before);
    app.redo_steps(1);
    assert_eq!(attr(&app, b, "XREF"), "1-101");

    // Um novo passo na aba de destino não pertence à operação original.
    app.active_tab = b;
    for line in ["LINE", "300,300", "320,320", ""] {
        let _ = app.update(Message::CommandInput(line.into()));
        let _ = app.update(Message::CommandLine(CommandLineMsg::Submit));
    }
    app.finish_all_pending_history();
    assert_eq!(app.tabs[b].history.last_undo().unwrap().label(), "LINE");
    let independent = app.tabs[b].history.checkpoint.current_token();
    app.active_tab = a;
    app.undo_steps(1);
    assert_eq!(app.tabs[b].history.checkpoint.current_token(), independent);
    assert_eq!(attr(&app, b, "XREF"), "1-101");
}

#[test]
fn f2a_cross_sheet_closed_queued_reopen_and_save() {
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    move_parent(&mut app, a);
    let pending = |app: &OpenCADStudio| {
        app.palettes
            .electrical
            .project
            .session
            .as_ref()
            .unwrap()
            .tasks
            .iter()
            .filter(|t| t.kind == "electrical_live" && t.state == db::TaskState::Pending)
            .count()
    };
    assert_eq!(pending(&app), 1);
    let b = open(&mut app, 1);
    assert_eq!(attr(&app, b, "XREF"), "1-101");
    let revision = app.tabs[b].history.checkpoint.current_token();
    app.apply_open_live_tasks();
    assert_eq!(app.tabs[b].history.checkpoint.current_token(), revision);
    let task = app.project_save_all();
    drive(&mut app, task);
    assert!(
        app.palettes.electrical.project.error.is_none(),
        "{:?}",
        app.palettes.electrical.project.error
    );
    assert_eq!(pending(&app), 0);
}

#[test]
fn f2a_sync_selected_layers_and_project_modes() {
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    let mut s = app.electrical_snapshot(a).schematic.settings;
    let layer = s.add_wire_type("PRETO", "1.5", true).unwrap();
    s.wire_types[0].user[19] = "Setor 2".into();
    let other = s.add_wire_type("VERDE", "4", false).unwrap();
    app.electrical(a, Request::WireTypes(s));
    app.finish_all_pending_history();
    app.electrical(
        a,
        Request::SyncWireTypes {
            signals: false,
            layers: vec![layer.clone()],
        },
    );
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    let bytes = run(session.repo.read(session.repo.filename().unwrap())).unwrap();
    assert!(Manifest::parse(&bytes).unwrap().defaults["OCS_PROJECT_WIRETYPES"].contains("Setor%202"));
    let b = open(&mut app, 1);
    let dest = app.electrical_snapshot(b).schematic.settings;
    assert_eq!(dest.wire_type(&layer).unwrap().user[19], "Setor 2");
    assert!(!dest.is_wire_layer(&other));
    let mut s = app.electrical_snapshot(a).schematic.settings;
    s.wire_types[0].user[19] = "Setor 3".into();
    s.wire_types[0].numbered = false;
    app.electrical(a, Request::WireTypes(s));
    app.finish_all_pending_history();
    app.electrical(
        a,
        Request::SyncWireTypes {
            signals: false,
            layers: vec![layer.clone()],
        },
    );
    app.finish_all_pending_history();
    let dest = app.electrical_snapshot(b).schematic.settings;
    assert_eq!(dest.wire_type(&layer).unwrap().user[19], "Setor 3");
    assert!(!dest.wire_numbered(&layer));
    let m = &mut app.palettes.electrical.project.session.as_mut().unwrap().manifest;
    m.defaults.insert("OCS_LIVE".into(), "OFFLINE".into());
    m.sheets[1].overrides.insert("OCS_LIVE".into(), "OFF".into());
    assert_eq!(
        app.live_settings(a, Default::default()).live_mode,
        ocs_electrical::settings::LiveMode::Offline
    );
    assert_eq!(
        app.live_settings(b, Default::default()).live_mode,
        ocs_electrical::settings::LiveMode::Off
    );
}

#[test]
fn f2a_signal_type_and_number_on_closed_destination() {
    let (_dir, mut app) = authored_fixture();
    let src = open(&mut app, 4);
    let snap = app.electrical_snapshot(src);
    let mut s = snap.schematic.settings.clone();
    let layer = s.add_wire_type("VERMELHO", "2.5", true).unwrap();
    let w = snap.schematic.wires_at(snap.arrows[0].at)[0];
    let key = snap.schematic.wires[w].key;
    app.electrical(src, Request::WireTypes(s));
    app.finish_all_pending_history();
    app.electrical(
        src,
        Request::WireNumbers {
            all: true,
            fixed: false,
        },
    );
    app.finish_all_pending_history();
    app.electrical(
        src,
        Request::ConvertWireType {
            keys: vec![key],
            layer: layer.clone(),
        },
    );
    app.finish_all_pending_history();
    let source = app.electrical_snapshot(src);
    let dest = open(&mut app, 5);
    let target = app.electrical_snapshot(dest);
    let w = target.schematic.wires_at(target.arrows[0].at)[0];
    assert_eq!(target.schematic.wires[w].layer, layer);
    assert_eq!(target.arrows[0].xref, "05-100");
    assert!(!source.arrows[0].wireno.is_empty());
    assert_eq!(target.arrows[0].wireno, source.arrows[0].wireno);
    assert_eq!(target.wire_numbers.len(), 1);
}

#[test]
fn f2ad_destination_edit_awaiting_observer_is_not_linked_to_source_undo() {
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    app.finish_all_pending_history();
    assert!(a < b);
    app.el_undo(b, "LINE");
    let line = app.tabs[b]
        .scene
        .add_entities(vec![EntityType::Line(document::entities::Line::default())])[0];
    app.finish_pending_history(b);
    assert!(app.tabs[b].history.commit_hook.has_queued_edit());
    app.active_tab = a;
    let key = app.electrical_snapshot(a).schematic.components[0].key;
    let mut ins = app.el_insert(a, key).unwrap();
    ins.insert_point.y -= 20.;
    for att in &mut ins.attributes {
        att.insertion_point.y -= 20.;
        att.alignment_point.y -= 20.;
    }
    app.el_undo(a, "MOVE");
    app.el_update(a, EntityType::Insert(ins));
    app.finish_all_pending_history();
    assert!(app
        .palettes
        .electrical
        .project
        .session
        .as_ref()
        .unwrap()
        .tasks
        .iter()
        .any(|t| t.kind == "electrical_live"));
    app.undo_steps(1);
    assert!(app.tabs[b].scene.session.document.get_entity(line).is_some());
    assert_eq!(app.tabs[b].history.last_undo().unwrap().label(), "LINE");
}

#[test]
fn f2ad_closed_sheet_read_once_and_local_update_on_failure() {
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    let reads = |app: &OpenCADStudio| app.palettes.electrical.project.live_cache.reads.get();
    let before = reads(&app);
    move_parent(&mut app, a);
    assert_eq!(reads(&app), before + 1);
    move_parent(&mut app, a);
    assert_eq!(reads(&app), before + 1);
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    let path = drawings::source(session, &session.manifest.sheets[1]);
    std::fs::remove_file(&path).unwrap();
    app.electrical(
        a,
        Request::InsertComponent {
            symbol: "HCR21".into(),
            at: p(100., 0.),
            values: vec![("TAG2".into(), "CR100".into())],
        },
    );
    app.finish_all_pending_history();
    let before = reads(&app);
    move_parent(&mut app, a);
    assert_eq!(reads(&app), before + 1);
    assert!(app.command_line.last_error.is_some());
    let snap = app.electrical_snapshot(a);
    let child = snap
        .schematic
        .components
        .iter()
        .find(|c| c.role == ocs_electrical::symbols::Role::Child)
        .unwrap();
    assert_eq!(child.xref, "1-103");
}

#[test]
fn f2ad_aewireno_reserves_other_sheets_in_both_modes() {
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    app.electrical(
        a,
        Request::WireNumbers {
            all: true,
            fixed: false,
        },
    );
    app.finish_all_pending_history();
    let first = app.electrical_snapshot(a);
    assert!(first.wire_numbers.iter().any(|n| n.text == "100"));
    for all in [false, true] {
        app.electrical(b, Request::WireNumbers { all, fixed: false });
        app.finish_all_pending_history();
        let second = app.electrical_snapshot(b);
        assert!(!second.wire_numbers.is_empty());
        assert!(second
            .wire_numbers
            .iter()
            .all(|n| n.text.starts_with("100") && !first.wire_numbers.iter().any(|m| m.text == n.text)));
    }
}

#[test]
fn f2ad_bad_tasks_fail_once_and_observing_does_not_retry_io() {
    let (_dir, mut app) = fixture(3);
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    let session = app.palettes.electrical.project.session.as_mut().unwrap();
    let target = session.manifest.sheets[1].id.clone();
    let source = session.manifest.sheets[0].id.clone();
    let path = drawings::source(session, &session.manifest.sheets[2]);
    let valid = r#"{"tags":["CR100"],"codes":[],"layers":[],"types":false}"#;
    let tasks = [
        (source.clone(), "{"),
        (project::guid().unwrap(), valid),
        (source, valid),
    ]
    .into_iter()
    .map(|(src, payload)| {
        db::LogicalOp::PutTask(db::PendingTask {
            op_id: project::guid().unwrap(),
            kind: "electrical_live".into(),
            state: db::TaskState::Pending,
            objects: vec![target.clone(), src],
            expected_revisions: Default::default(),
            payload: payload.into(),
        })
    })
    .collect();
    run(session.apply(tasks)).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_ne!(a, b);
    app.apply_open_live_tasks();
    let host = &app.palettes.electrical.project;
    assert_eq!(
        host.session
            .as_ref()
            .unwrap()
            .tasks
            .iter()
            .filter(|t| t.state == db::TaskState::Failed)
            .count(),
        2
    );
    let reads = host.live_cache.reads.get();
    assert!(reads > 0);
    for _ in 0..5 {
        let task = app.project_observe();
        drive(&mut app, task);
    }
    assert_eq!(app.palettes.electrical.project.live_cache.reads.get(), reads);
}

#[test]
fn f2ad_closed_destination_uses_source_zone_and_inherited_iec() {
    let (_dir, mut app) = fixture(2);
    let session = app.palettes.electrical.project.session.as_mut().unwrap();
    let mut next = session.manifest.clone();
    for (k, v) in [
        ("OCS_REFMODE", "X"),
        ("CHAR_H", "C"),
        ("OCS_IEC", "1"),
        ("IEC_INST", "U"),
        ("IEC_LOC", "P"),
    ] {
        next.defaults.insert(k.into(), v.into());
    }
    publish(&mut app, next);
    let a = open(&mut app, 0);
    let key = app.electrical_snapshot(a).schematic.components[0].key;
    app.tabs[a].scene.session.selection_set.selected = [document::Handle::new(key)].into_iter().collect();
    for line in ["MOVE", "0,0", "40,-20"] {
        let _ = app.update(Message::CommandInput(line.into()));
        let _ = app.update(Message::CommandLine(CommandLineMsg::Submit));
    }
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    assert!(session
        .tasks
        .iter()
        .any(|t| t.kind == "electrical_live" && t.state == db::TaskState::Pending));
    // F2-06: com as zonas X levadas ao WD_M, a tag do pai é por zona (KD) e
    // as referências usam o mesmo formato (antes: tag da escada, CR100, com
    // XREF por zona).
    assert_eq!(attr(&app, a, "XREFNO"), "=U+P-KD 2-D");
    let b = open(&mut app, 1);
    assert_eq!(attr(&app, b, "XREF"), "=U+P-KD 1-E");
    let task = app.project_save_all();
    drive(&mut app, task);
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    assert_eq!(
        drawing::read(&saved_document(session, 1)).schematic.components[0].xref,
        "=U+P-KD 1-E"
    );
}

#[test]
fn f2ad_sync_signal_uses_xy_source_and_zone_destination() {
    let (_dir, mut app) = authored_fixture();
    let session = app.palettes.electrical.project.session.as_mut().unwrap();
    let mut next = session.manifest.clone();
    next.defaults.insert("OCS_REFMODE".into(), "X".into());
    next.defaults.insert("CHAR_H".into(), "C".into());
    next.sheets[4].overrides.insert("OCS_REFMODE".into(), "XY".into());
    publish(&mut app, next);
    let a = open(&mut app, 4);
    app.electrical(
        a,
        Request::SyncWireTypes {
            signals: true,
            layers: vec![],
        },
    );
    app.finish_all_pending_history();
    assert_eq!(app.electrical_snapshot(a).arrows[0].xref, "06-D");
    let b = open(&mut app, 5);
    assert_eq!(app.electrical_snapshot(b).arrows[0].xref, "05-D.A");
}

#[test]
fn f2ad_manifest_preserves_live_fields_wire_type_and_local_grid_on_reopen() {
    let (_dir, app) = fixture(1);
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    let mut doc = saved_document(session, 0);
    let mut s = drawing::read(&doc).schematic.settings;
    s.layer_format = "%C_%S".into();
    s.live_mode = ocs_electrical::settings::LiveMode::Offline;
    s.grid.dx = 22.5;
    s.grid.origin = p(4., 8.);
    let layer = s.add_wire_type("AZUL", "2.5", true).unwrap();
    for (n, field) in s.wire_types[0].user.iter_mut().enumerate() {
        *field = format!("Campo {}", n + 1);
    }
    drawings::apply_settings(&mut doc, &s.to_pairs().into_iter().collect());
    drawings::apply_settings(
        &mut doc,
        &BTreeMap::from([
            ("OCS_IEC".into(), "1".into()),
            ("OCS_REFMODE".into(), "XY".into()),
            ("IEC_INST".into(), "U".into()),
            ("IEC_LOC".into(), "P".into()),
        ]),
    );
    for ext in ["dwg", "dxf"] {
        let bytes = ocs_save::serialize_document(&doc, ext).unwrap();
        let reopened = crate::io::load_bytes(&format!("integrado.{ext}"), bytes).unwrap();
        let snap = drawing::read(&reopened);
        let read = &snap.schematic.settings;
        assert_eq!(read.live_mode, s.live_mode);
        assert_eq!(read.layer_format, s.layer_format);
        assert_eq!(read.wire_type(&layer), s.wire_type(&layer));
        assert_eq!(read.grid.mode, ocs_electrical::reference::Mode::XY);
        assert_eq!((read.grid.dx, read.grid.origin), (s.grid.dx, s.grid.origin));
        assert_eq!(snap.schematic.components[0].tag, "=U+P-CR100");
    }
}

/// F2-04: a folha nova sem modelo recebe a camada publicada com a mesma cor,
/// tipo e espessura de linha das folhas existentes, e isso sobrevive à ida e
/// volta por DXF (grupos 62, 6 e 370) e DWG.
#[test]
fn f2ad_new_sheet_without_template_gets_the_published_layer_style() {
    use document::types::{Color, LineWeight};
    let (_dir, mut app) = fixture(1);
    let a = open(&mut app, 0);
    let mut s = app.electrical_snapshot(a).schematic.settings;
    let layer = s.add_wire_type("AZUL", "2.5", false).unwrap();
    s.wire_types.last_mut().unwrap().user[19] = "Setor A".into();
    app.electrical(a, Request::WireTypes(s));
    app.finish_all_pending_history();
    {
        let doc = &mut app.tabs[a].scene.session.document;
        if !doc.line_types.contains("DASHED") {
            let mut dashed = document::tables::LineType::new("DASHED");
            dashed.add_element(document::tables::LineTypeElement::dash(0.5));
            dashed.add_element(document::tables::LineTypeElement::space(-0.25));
            dashed.handle = doc.allocate_handle();
            doc.line_types.add(dashed).unwrap();
        }
        let elements = doc.line_types.get("DASHED").unwrap().elements.len();
        assert!(elements > 0);
        let l = doc.layers.get_mut(&layer).unwrap();
        l.color = Color::from_index(6);
        l.line_type = "DASHED".into();
        l.line_weight = LineWeight::from_value(50);
    }
    app.electrical(a, Request::SyncWireTypes { signals: false, layers: vec![layer.clone()] });
    app.finish_all_pending_history();
    let task = app.project_command("AENEWSHEET", "");
    drive(&mut app, task);
    for field in &mut app.palettes.electrical.project.state.form.as_mut().unwrap().fields {
        if field.key == "number" {
            field.value = "04".into();
        }
    }
    let task = app.project_submit();
    drive(&mut app, task);
    assert!(app.palettes.electrical.project.error.is_none(), "{:?}", app.palettes.electrical.project.error);
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    let doc = saved_document(session, 1);
    let check = |doc: &document::Document, how: &str| {
        let l = doc.layers.get(&layer).unwrap_or_else(|| panic!("{how}: sem {layer}"));
        assert_eq!(l.color, Color::from_index(6), "{how}");
        assert!(l.line_type.eq_ignore_ascii_case("DASHED"), "{how}: {}", l.line_type);
        assert_eq!(l.line_weight.value(), 50, "{how}");
        let lt = doc.line_types.get("DASHED").unwrap_or_else(|| panic!("{how}: sem DASHED"));
        assert!(!lt.elements.is_empty(), "{how}");
    };
    check(&doc, "folha nova");
    let settings = drawing::read(&doc).schematic.settings;
    assert_eq!(settings.wire_type(&layer).unwrap().user[19], "Setor A");
    assert!(!settings.wire_numbered(&layer));
    for ext in ["dxf", "dwg"] {
        let bytes = ocs_save::serialize_document(&doc, ext).unwrap();
        if ext == "dxf" {
            // A tabela LAYER do DXF traz os grupos 62 (cor), 6 (tipo) e 370 (espessura).
            let text = String::from_utf8_lossy(&bytes);
            let lines: Vec<&str> = text.lines().map(str::trim).collect();
            let at = lines
                .windows(2)
                .position(|w| w[0] == "2" && w[1] == layer)
                .expect("registro da camada no DXF");
            // Pares código/valor a partir do nome, até o próximo registro.
            let pairs: Vec<(&str, &str)> = lines[at..]
                .chunks(2)
                .take_while(|c| c[0] != "0")
                .map(|c| (c[0], c.get(1).copied().unwrap_or_default()))
                .collect();
            let group = |code: &str| pairs.iter().find(|(c, _)| *c == code).map(|(_, v)| *v);
            assert_eq!(group("62"), Some("6"), "grupo 62");
            assert_eq!(group("6"), Some("DASHED"), "grupo 6");
            assert_eq!(group("370"), Some("50"), "grupo 370");
        }
        let back = crate::io::load_bytes(&format!("x.{ext}"), bytes).unwrap();
        check(&back, ext);
    }
}

// ── F2-01: a troca de tag do pai leva os filhos das outras folhas ─────────

fn component_attr(app: &OpenCADStudio, i: usize, role: ocs_electrical::symbols::Role, name: &str) -> String {
    let key = app.electrical_snapshot(i).schematic.components.iter().find(|c| c.role == role).unwrap().key;
    app.el_insert(i, key)
        .unwrap()
        .attributes
        .iter()
        .find(|a| a.tag == name)
        .map(|a| a.value.clone())
        .unwrap_or_default()
}

/// A tag efetiva (designação completa na IEC combinada) do pai ou do filho.
fn effective_tag(app: &OpenCADStudio, i: usize, role: ocs_electrical::symbols::Role) -> String {
    let mut snap = app.electrical_snapshot(i);
    app.apply_live_settings(i, &mut snap.schematic);
    snap.schematic.components.iter().find(|c| c.role == role).unwrap().tag.clone()
}

fn rail(app: &OpenCADStudio, i: usize) -> u64 {
    app.electrical_snapshot(i).schematic.wires.iter().find(|w| w.rail).unwrap().key
}

fn revise(app: &mut OpenCADStudio, i: usize, first: u32) {
    app.active_tab = i;
    let part = rail(app, i);
    app.electrical(
        i,
        Request::Graphics(crate::app::electrical::graphics::Action::Revise { part, first, spacing: 20., rungs: 4 }),
    );
    app.finish_all_pending_history();
}

fn xy_grid(app: &mut OpenCADStudio, i: usize, dx: f64) {
    app.active_tab = i;
    let mut grid = app.electrical_snapshot(i).schematic.settings.grid;
    grid.mode = ocs_electrical::reference::Mode::XY;
    grid.origin = p(-5., 15.);
    grid.dx = dx;
    grid.dy = 30.;
    grid.columns = 6;
    grid.rows = 5;
    app.electrical(i, Request::Graphics(crate::app::electrical::graphics::Action::Grid(grid)));
    app.finish_all_pending_history();
}

/// (tag do pai, tag do filho, XREF do filho) relidos dos DWG salvos.
fn saved_pair(app: &OpenCADStudio) -> (String, String, String) {
    use ocs_electrical::symbols::Role;
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    let read = |n: usize, role: Role| {
        let sheet = &session.manifest.sheets[n];
        let mut snap = drawing::read(&saved_document(session, n));
        super::live::effective_for_test(session, sheet, &mut snap.schematic);
        snap.schematic.components.iter().find(|c| c.role == role).unwrap().clone()
    };
    let (p, c) = (read(0, Role::Parent), read(1, Role::Child));
    (p.tag, c.tag, c.xref)
}

fn save(app: &mut OpenCADStudio) {
    let task = app.project_save_all();
    drive(app, task);
    assert!(app.palettes.electrical.project.error.is_none(), "{:?}", app.palettes.electrical.project.error);
}

/// Critério do relatório da simulação: revisão de escada com a folha 02
/// aberta, UNDO/REDO na origem, salvar e reler as duas folhas.
#[test]
fn f2ad_parent_retag_carries_children_on_open_sheet_with_undo_redo_and_save() {
    use ocs_electrical::symbols::Role::*;
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    assert_eq!(component_attr(&app, b, Child, "TAG2"), "CR100");
    revise(&mut app, a, 300);
    let tag = component_attr(&app, a, Parent, "TAG1");
    assert!(tag.ends_with("300") && tag != "CR100", "{tag}");
    assert_eq!(component_attr(&app, b, Child, "TAG2"), tag);
    assert_eq!(component_attr(&app, b, Child, "XREF"), "1-300");
    assert!(component_attr(&app, a, Parent, "XREFNO").contains("2-"), "o pai vê o filho da 02");
    app.active_tab = a;
    app.undo_steps(1);
    assert_eq!(component_attr(&app, a, Parent, "TAG1"), "CR100");
    assert_eq!(component_attr(&app, b, Child, "TAG2"), "CR100");
    app.redo_steps(1);
    assert_eq!(component_attr(&app, a, Parent, "TAG1"), tag);
    assert_eq!(component_attr(&app, b, Child, "TAG2"), tag);
    assert_eq!(component_attr(&app, b, Child, "XREF"), "1-300");
    save(&mut app);
    assert_eq!(saved_pair(&app), (tag.clone(), tag, "1-300".into()));
}

/// Destino fechado: a fila guarda a troca; ao abrir, o filho segue o pai.
/// Um UNDO na origem antes de abrir não deixa a troca escapar.
#[test]
fn f2ad_parent_retag_reaches_closed_sheet_and_respects_source_undo() {
    use ocs_electrical::symbols::Role::*;
    for undo in [false, true] {
        let (_dir, mut app) = fixture(2);
        let a = open(&mut app, 0);
        revise(&mut app, a, 300);
        let renamed = component_attr(&app, a, Parent, "TAG1");
        assert_ne!(renamed, "CR100");
        let session = app.palettes.electrical.project.session.as_ref().unwrap();
        assert!(session.tasks.iter().any(|t| t.kind == "electrical_live"
            && t.state == db::TaskState::Pending
            && t.payload.contains("CR100")));
        if undo {
            app.active_tab = a;
            app.undo_steps(1);
        }
        let b = open(&mut app, 1);
        let (want, line) = if undo { ("CR100".to_string(), "100") } else { (renamed.clone(), "300") };
        assert_eq!(component_attr(&app, a, Parent, "TAG1"), want, "undo={undo}");
        assert_eq!(component_attr(&app, b, Child, "TAG2"), want, "undo={undo}");
        if !undo {
            assert_eq!(component_attr(&app, b, Child, "XREF"), format!("1-{line}"));
        }
        save(&mut app);
        let (parent, child, _) = saved_pair(&app);
        assert_eq!((parent.as_str(), child.as_str()), (want.as_str(), want.as_str()), "undo={undo}");
    }
}

/// Escada → XY com o destino fechado (a primeira ocorrência do relatório).
#[test]
fn f2ad_ladder_to_xy_grid_retags_child_on_closed_sheet() {
    use ocs_electrical::symbols::Role::*;
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    xy_grid(&mut app, a, 50.);
    let tag = component_attr(&app, a, Parent, "TAG1");
    assert_ne!(tag, "CR100", "a grade nova troca a tag variável");
    let b = open(&mut app, 1);
    assert_eq!(component_attr(&app, b, Child, "TAG2"), tag);
    let xref = component_attr(&app, b, Child, "XREF");
    assert!(xref.starts_with("1-") && xref.len() > 2, "{xref}");
    assert!(component_attr(&app, a, Parent, "XREFNO").contains("2-"));
    save(&mut app);
    let (parent, child, xref) = saved_pair(&app);
    assert_eq!(parent, child);
    assert!(xref.starts_with("1-"), "{xref}");
}

/// O caso da simulação: IEC combinada U/P, XY na 01 e zonas X na 02, grade
/// reaplicada com outra largura de coluna, com a 02 aberta e fechada.
#[test]
fn f2ad_reapplied_xy_grid_keeps_iec_pair_with_zone_sheet_open_and_closed() {
    use ocs_electrical::symbols::Role::*;
    for closed in [false, true] {
        let (_dir, mut app) = fixture(2);
        let session = app.palettes.electrical.project.session.as_mut().unwrap();
        let mut next = session.manifest.clone();
        for (k, v) in [("OCS_IEC", "1"), ("IEC_INST", "U"), ("IEC_LOC", "P"), ("OCS_REFMODE", "X"), ("CHAR_H", "C")] {
            next.defaults.insert(k.into(), v.into());
        }
        run(session.save_manifest(next)).unwrap();
        let a = open(&mut app, 0);
        let b = (!closed).then(|| open(&mut app, 1));
        xy_grid(&mut app, a, 40.);
        let first = effective_tag(&app, a, Parent);
        xy_grid(&mut app, a, 20.);
        let tag = effective_tag(&app, a, Parent);
        assert_ne!(first, tag, "closed={closed}: a grade reaplicada troca o produto");
        assert!(tag.starts_with("=U+P-"), "{tag}");
        let b = b.unwrap_or_else(|| open(&mut app, 1));
        assert_eq!(effective_tag(&app, b, Child), tag, "closed={closed}");
        let xref = component_attr(&app, b, Child, "XREF");
        assert!(xref.contains(" 1-"), "closed={closed}: {xref}");
        save(&mut app);
        let (parent, child, xref) = saved_pair(&app);
        assert_eq!(parent, tag, "closed={closed}");
        assert_eq!(child, tag, "closed={closed}");
        assert!(xref.contains(" 1-"), "closed={closed}: {xref}");
    }
}

/// Sem como atualizar o filho (folha ilegível ou aba somente leitura), a
/// operação é recusada antes de gravar qualquer parte.
#[test]
fn f2ad_parent_retag_is_refused_before_writing_when_a_child_cannot_follow() {
    use ocs_electrical::symbols::Role::*;
    for locked in [false, true] {
        let (_dir, mut app) = fixture(2);
        let a = open(&mut app, 0);
        if locked {
            let b = open(&mut app, 1);
            app.tabs[b].edit_lock_conflict = true;
        } else {
            let session = app.palettes.electrical.project.session.as_ref().unwrap();
            let path = drawings::source(session, &session.manifest.sheets[1]);
            std::fs::write(path, b"not a drawing").unwrap();
        }
        let undo = app.tabs[a].history.undo_stack.len();
        let before = app.tabs[a].history.checkpoint.current_token();
        let start = app.command_line.history.len();
        revise(&mut app, a, 300);
        assert_eq!(component_attr(&app, a, Parent, "TAG1"), "CR100", "locked={locked}");
        assert_eq!(app.tabs[a].history.undo_stack.len(), undo, "locked={locked}");
        assert_eq!(app.tabs[a].history.checkpoint.current_token(), before, "locked={locked}");
        let lines: Vec<_> = app.command_line.history[start..].iter().map(|e| e.text.clone()).collect();
        assert!(lines.iter().any(|l| l.contains("Tag change refused") && l.contains("Nothing was changed")), "{lines:?}");
        // A grade nova também é recusada, sem gravar WD_M.
        let grid = app.electrical_snapshot(a).schematic.settings.grid;
        xy_grid(&mut app, a, 50.);
        assert_eq!(app.electrical_snapshot(a).schematic.settings.grid, grid, "locked={locked}");
        assert_eq!(app.tabs[a].history.undo_stack.len(), undo, "locked={locked}");
    }
}

/// A troca de tag do pai acompanha os filhos também com a origem ou o
/// destino Offline ou Desativado: é atualização de componente relacionado,
/// não regra automática de edição.
#[test]
fn f2ad_parent_retag_follows_children_in_offline_and_off_modes() {
    use ocs_electrical::symbols::Role::*;
    for (sheet, mode) in [(0, "OFFLINE"), (0, "OFF"), (1, "OFFLINE"), (1, "OFF")] {
        for closed in [false, true] {
            let (_dir, mut app) = fixture(2);
            let session = app.palettes.electrical.project.session.as_mut().unwrap();
            let mut next = session.manifest.clone();
            next.sheets[sheet].overrides.insert("OCS_LIVE".into(), mode.into());
            run(session.save_manifest(next)).unwrap();
            let a = open(&mut app, 0);
            let b = (!closed).then(|| open(&mut app, 1));
            revise(&mut app, a, 300);
            let tag = component_attr(&app, a, Parent, "TAG1");
            assert_ne!(tag, "CR100");
            let b = b.unwrap_or_else(|| open(&mut app, 1));
            assert_eq!(component_attr(&app, b, Child, "TAG2"), tag, "folha {sheet} {mode} fechada={closed}");
            if !closed {
                app.active_tab = a;
                app.undo_steps(1);
                assert_eq!(component_attr(&app, b, Child, "TAG2"), "CR100", "folha {sheet} {mode}: UNDO");
            }
        }
    }
}

// ── Item 6: a origem do sinal define o número, também em outra folha ──────

/// Folha 1: fio na linha 103 com a origem S9. Folha 2: fio na linha 100 com
/// o destino S9 (referência menor que a da origem).
fn signal_fixture() -> (tempfile::TempDir, OpenCADStudio) {
    use ocs_electrical::signals::SignalKind;
    let dir = tempfile::tempdir().unwrap();
    let mut app = OpenCADStudio::new_for_test();
    let mut manifest = Manifest::new("Sinais".into()).unwrap();
    manifest.defaults.insert("XREFFMT".into(), "%S-%N".into());
    let mut documents = vec![];
    for (n, (y, kind, at)) in [(-60., SignalKind::Source, p(80., -60.)), (0., SignalKind::Destination, p(20., 0.))]
        .into_iter()
        .enumerate()
    {
        app.push_test_document();
        let i = app.tabs.len() - 1;
        app.active_tab = i;
        app.electrical(
            i,
            Request::InsertLadder(Ladder {
                origin: p(0., 0.),
                width: 200.,
                spacing: 20.,
                rungs: 4,
                first_ref: 100,
                increment: 1,
                show_refs: true,
                draw_rungs: false,
                phases: 1,
            }),
        );
        app.el_undo(i, "LINE");
        let mut line = document::entities::Line::from_points(
            document::types::Vector3::new(20., y, 0.),
            document::types::Vector3::new(80., y, 0.),
        );
        line.common.layer = "WIRES".into();
        app.el_add(i, vec![EntityType::Line(line)]);
        app.finish_all_pending_history();
        let side = if kind == SignalKind::Source { 4 } else { 1 };
        app.signal(
            i,
            crate::app::electrical::signals::SigRequest::Insert { kind, at, side, code: "S9".into(), desc: String::new() },
        );
        app.finish_all_pending_history();
        let id = project::guid().unwrap();
        let sheet = Sheet {
            id: id.clone(),
            path: format!("sheets/{id}.dwg"),
            number: (n + 1).to_string(),
            drawing: format!("E{}", n + 1),
            description: String::new(),
            folder: String::new(),
            section: String::new(),
            subsection: String::new(),
            overrides: Default::default(),
        };
        let mut doc = app.tabs[i].scene.session.document.clone();
        drawings::apply_settings(&mut doc, &manifest.effective(&sheet));
        documents.push((sheet.path.clone(), ocs_save::serialize_document(&doc, "dwg").unwrap()));
        manifest.sheets.push(sheet);
    }
    let repo = Repository::new(dir.path().join("sinais.ocep").to_string_lossy().into_owned()).unwrap();
    let session = run(repo.create(manifest)).unwrap();
    for (path, bytes) in documents {
        run(session.repo.write(&path, &bytes, None, true)).unwrap();
    }
    app.palettes.electrical.project.session = Some(session);
    (dir, app)
}

#[test]
fn f2ad_signal_source_numbers_closed_destination_and_aewireno_keeps_it() {
    let (_dir, mut app) = signal_fixture();
    let a = open(&mut app, 0);
    app.electrical(a, Request::WireNumbers { all: true, fixed: false });
    app.finish_all_pending_history();
    let source = app.electrical_snapshot(a);
    assert_eq!(source.arrows[0].wireno, "103");
    let b = open(&mut app, 1);
    let dest = app.electrical_snapshot(b);
    assert_eq!(dest.arrows[0].wireno, "103", "o destino fechado recebe o número da origem");
    assert_eq!(dest.wire_numbers.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["103"]);
    // Renumerar a folha do destino mantém o número da origem (antes: 100).
    app.active_tab = b;
    app.electrical(b, Request::WireNumbers { all: true, fixed: false });
    app.finish_all_pending_history();
    let dest = app.electrical_snapshot(b);
    assert_eq!(dest.wire_numbers.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["103"]);
    assert_eq!(dest.arrows[0].wireno, "103");
}

// ── F2-08: sincronização só de camada não fala de sinais ─────────────────

/// Com duas origens para S9, a sincronização pedida só para uma camada
/// (sinais desmarcados) publica a camada e termina com êxito, sem nada
/// sobre sinais; com os sinais marcados, o resumo parcial continua.
#[test]
fn f2ad_layer_only_sync_says_nothing_about_signals() {
    use ocs_electrical::signals::SignalKind;
    let (_dir, mut app) = signal_fixture();
    let a = open(&mut app, 0);
    let _b = open(&mut app, 1);
    app.active_tab = a;
    app.el_undo(a, "LINE");
    let mut line = document::entities::Line::from_points(
        document::types::Vector3::new(20., -20., 0.),
        document::types::Vector3::new(80., -20., 0.),
    );
    line.common.layer = "WIRES".into();
    app.el_add(a, vec![EntityType::Line(line)]);
    app.finish_all_pending_history();
    // COPY da origem para o fio novo: duas origens para S9, como no relatório.
    let source = app.electrical_snapshot(a).arrows[0].key;
    app.tabs[a].scene.session.selection_set.selected = [document::Handle::new(source)].into_iter().collect();
    for line in ["COPY", "80,-60", "80,-20", ""] {
        let _ = app.update(Message::CommandInput(line.to_string()));
        let _ = app.update(Message::CommandLine(CommandLineMsg::Submit));
    }
    app.finish_all_pending_history();
    let sources = app.electrical_snapshot(a).arrows.iter().filter(|x| x.kind == SignalKind::Source).count();
    assert_eq!(sources, 2, "{:?}", app.electrical_snapshot(a).arrows);
    // A análise ao vivo pode ter anotado S9; isso não é desta sincronização.
    app.palettes.electrical.unsynced_signals.insert("S9".into(), 2);
    let start = app.command_line.history.len();
    app.electrical(a, Request::SyncWireTypes { signals: false, layers: vec!["WIRES".into()] });
    app.finish_all_pending_history();
    let lines: Vec<String> = app.command_line.history[start..].iter().map(|e| e.text.clone()).collect();
    assert!(!lines.iter().any(|l| l.contains("S9") || l.contains("signal")), "{lines:?}");
    assert!(lines.last().is_some_and(|l| l.ends_with("Wire types synchronized.")), "{lines:?}");
    // Com os sinais, a origem duplicada continua relatada.
    let start = app.command_line.history.len();
    app.electrical(a, Request::SyncWireTypes { signals: true, layers: vec![] });
    app.finish_all_pending_history();
    let lines: Vec<String> = app.command_line.history[start..].iter().map(|e| e.text.clone()).collect();
    assert!(lines.iter().any(|l| l.ends_with("S9 was not synchronized: there are 2 sources.")), "{lines:?}");
    assert!(!lines.iter().any(|l| l.ends_with("Wire types synchronized.")), "{lines:?}");
}

// ── F2-07: UNDO/REDO de troca de tag com o filho somente leitura ──────────

fn reopen(app: &mut OpenCADStudio, n: usize, i: usize) -> usize {
    app.close_tab_at(i, None, false);
    open(app, n)
}

fn refused(app: &OpenCADStudio, start: usize) -> bool {
    app.command_line.history[start..]
        .iter()
        .any(|e| e.text.contains("Tag change refused") && e.text.contains("Nothing was changed"))
}

/// A sequência do relatório: o par coerente depois de uma revisão, a folha
/// do filho reaberta só para leitura, UNDO na origem recusado (e REDO, depois
/// de um UNDO permitido), a aba somente leitura sem marca de alteração, e o
/// par coerente depois de reabrir com escrita e salvar.
#[test]
fn f2ad_undo_redo_of_tag_change_is_refused_while_a_child_is_read_only() {
    use ocs_electrical::symbols::Role::*;
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    revise(&mut app, a, 300);
    let tag = component_attr(&app, a, Parent, "TAG1");
    assert_eq!(component_attr(&app, b, Child, "TAG2"), tag);
    save(&mut app);
    // A folha do filho reaberta só para leitura (lock de outra sessão).
    let b = reopen(&mut app, 1, b);
    assert!(!app.tabs[b].dirty, "abrir não marca a folha como alterada");
    app.tabs[b].edit_lock_conflict = true;
    let a = app.tabs.iter().position(|t| t.current_path == app.tabs[a].current_path).unwrap_or(a);
    app.active_tab = a;
    let undo = app.tabs[a].history.undo_stack.len();
    let token = app.tabs[a].history.checkpoint.current_token();
    let start = app.command_line.history.len();
    app.undo_steps(1);
    app.finish_all_pending_history();
    assert!(refused(&app, start), "{:?}", &app.command_line.history[start..]);
    assert_eq!(component_attr(&app, a, Parent, "TAG1"), tag, "o pai não volta");
    assert_eq!(app.tabs[a].history.undo_stack.len(), undo);
    assert_eq!(app.tabs[a].history.checkpoint.current_token(), token);
    assert_eq!(component_attr(&app, b, Child, "TAG2"), tag);
    assert!(!app.tabs[b].dirty, "a aba somente leitura não fica alterada");
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    assert!(
        !session.tasks.iter().any(|t| t.kind == "electrical_live" && t.state == db::TaskState::Pending),
        "nada foi enfileirado"
    );
    // Com escrita, o UNDO passa e o par acompanha; o REDO é recusado se o
    // filho voltar a ficar só para leitura.
    let b = reopen(&mut app, 1, b);
    app.active_tab = a;
    let start = app.command_line.history.len();
    app.undo_steps(1);
    app.finish_all_pending_history();
    let lines: Vec<_> = app.command_line.history[start..].iter().map(|e| e.text.clone()).collect();
    assert_eq!(component_attr(&app, a, Parent, "TAG1"), "CR100", "{lines:?} undo={}", app.tabs[a].history.undo_stack.len());
    assert_eq!(component_attr(&app, b, Child, "TAG2"), "CR100");
    assert_eq!(component_attr(&app, b, Child, "XREF"), "1-100");
    app.tabs[b].edit_lock_conflict = true;
    let redo = app.tabs[a].history.redo_stack.len();
    let start = app.command_line.history.len();
    app.active_tab = a;
    app.redo_steps(1);
    app.finish_all_pending_history();
    assert!(refused(&app, start), "{:?}", &app.command_line.history[start..]);
    assert_eq!(app.tabs[a].history.redo_stack.len(), redo);
    assert_eq!(component_attr(&app, a, Parent, "TAG1"), "CR100");
    app.tabs[b].edit_lock_conflict = false;
    app.active_tab = a;
    let start = app.command_line.history.len();
    app.redo_steps(1);
    app.finish_all_pending_history();
    assert_eq!(component_attr(&app, a, Parent, "TAG1"), tag);
    let lines: Vec<_> = app.command_line.history[start..].iter().map(|e| e.text.clone()).collect();
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    let tasks: Vec<_> = session.tasks.iter().map(|t| (t.state.clone(), t.payload.clone())).collect();
    assert_eq!(component_attr(&app, b, Child, "TAG2"), tag, "{lines:?} {tasks:?} pending={}", app.tabs[b].history.pending.is_some());
    save(&mut app);
    let (parent, child, xref) = saved_pair(&app);
    assert_eq!((parent.as_str(), child.as_str(), xref.as_str()), (tag.as_str(), tag.as_str(), "1-300"));
}

/// O filho da folha 02 gravado quebrado no arquivo: TAG2 de uma tag que não
/// existe e XREF vazia; `link` diz se o vínculo de GUID ao pai fica.
fn break_child(app: &mut OpenCADStudio, link: bool) {
    use ocs_electrical::symbols::Role::*;
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    let mut doc = saved_document(session, 1);
    let key = drawing::read(&doc).schematic.components.iter().find(|c| c.role == Child).unwrap().key;
    let e = doc.get_entity_mut(document::Handle::new(key)).unwrap();
    if !link {
        let mut record = drawing::record_of(e).unwrap();
        record.remove(drawing::PARENT_LINK);
        drawing::set_record(e, &record);
    }
    let EntityType::Insert(ins) = e else { panic!() };
    drawing::set_attributes(ins, &[("TAG2", "K4B".into()), ("XREF", String::new())]);
    let path = drawings::source(session, &session.manifest.sheets[1]);
    std::fs::write(path, ocs_save::serialize_document(&doc, "dwg").unwrap()).unwrap();
}

/// Um par já quebrado, com vínculo de GUID do filho ao pai, é reparado por
/// AELIVEUPDATE (folha aberta) e por AEPROJUPDATE (arquivos); sem o
/// vínculo, AEAUDIT aponta o filho órfão, e um filho com pai em outra folha
/// não é apontado.
#[test]
fn f2ad_broken_pair_with_parent_guid_is_repaired_and_orphan_is_audited() {
    use ocs_electrical::symbols::Role::*;
    for how in ["AELIVEUPDATE", "AEPROJUPDATE", "AEAUDIT"] {
        let (_dir, mut app) = fixture(2);
        let a = open(&mut app, 0);
        let b = open(&mut app, 1);
        revise(&mut app, a, 300);
        let tag = component_attr(&app, a, Parent, "TAG1");
        let parent = app.electrical_snapshot(a).schematic.components.iter().find(|c| c.role == Parent).unwrap().key;
        let guid = super::live::guid_for_test(&app.tabs[a].scene.session.document, parent);
        assert!(!guid.is_empty());
        let child = app.electrical_snapshot(b).schematic.components.iter().find(|c| c.role == Child).unwrap().key;
        let link = drawing::parent_link(app.tabs[b].scene.session.document.get_entity(document::Handle::new(child)).unwrap());
        assert_eq!(link.as_deref(), Some(guid.as_str()), "o filho guarda o GUID do pai");
        save(&mut app);
        app.close_tab_at(b, None, false);
        break_child(&mut app, how != "AEAUDIT");
        match how {
            "AELIVEUPDATE" => {
                let b = open(&mut app, 1);
                assert_eq!(component_attr(&app, b, Child, "TAG2"), "K4B");
                app.active_tab = b;
                app.electrical(b, Request::UpdateLive);
                app.finish_all_pending_history();
                assert_eq!(component_attr(&app, b, Child, "TAG2"), tag, "{how}");
                assert_eq!(component_attr(&app, b, Child, "XREF"), "1-300", "{how}");
                save(&mut app);
                assert_eq!(saved_pair(&app), (tag.clone(), tag.clone(), "1-300".into()));
            }
            "AEPROJUPDATE" => {
                let task = app.project_update_drawings(false, false, true, false, 1);
                drive(&mut app, task);
                assert!(app.palettes.electrical.project.error.is_none(), "{:?}", app.palettes.electrical.project.error);
                assert_eq!(saved_pair(&app), (tag.clone(), tag.clone(), "1-300".into()), "{how}");
            }
            _ => {
                let b = open(&mut app, 1);
                app.active_tab = b;
                let issues = |app: &mut OpenCADStudio, i: usize| {
                    let snap = app.electrical_snapshot(i);
                    let mut issues = ocs_electrical::audit::run(&snap.schematic);
                    app.project_orphans(i, &snap, &mut issues);
                    issues.into_iter().filter(|x| x.code == "NO_PARENT").count()
                };
                assert_eq!(issues(&mut app, b), 1, "o filho órfão é apontado");
                // Com a tag do pai (que está na folha 01), nada é apontado.
                let ins = app.el_insert(b, child).unwrap();
                let mut e = EntityType::Insert(ins);
                if let EntityType::Insert(ins) = &mut e {
                    drawing::set_attributes(ins, &[("TAG2", tag.clone())]);
                }
                app.tabs[b].scene.update_entity(e);
                assert_eq!(issues(&mut app, b), 0, "pai em outra folha não é órfão");
            }
        }
    }
}

// ── F2-06: o sistema de referência do WD_M e o do manifesto ficam coerentes ─

/// A referência exibida do pai na folha 01, pela grade do próprio desenho.
fn parent_reference(app: &OpenCADStudio, i: usize) -> String {
    use ocs_electrical::symbols::Role::*;
    let snap = app.electrical_snapshot(i);
    let s = &snap.schematic;
    let parent = s.components.iter().find(|c| c.role == Parent).unwrap();
    s.settings.grid.text(s.component_ref(parent).unwrap())
}

fn sheet_override(app: &OpenCADStudio, n: usize, key: &str) -> Option<String> {
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    session.manifest.effective(&session.manifest.sheets[n]).get(key).cloned()
}

/// Caso 1 do relatório: projeto em X e AEXYGRID na folha 01. A tag do pai
/// e a XREF do filho (aberto ou fechado) saem no formato XY do desenho; o
/// manifesto passa a dizer XY para a folha, e o UNDO volta os dois.
#[test]
fn f2ad_xy_grid_on_drawing_with_x_project_keeps_tag_and_xref_in_one_format() {
    use ocs_electrical::{reference::Mode, symbols::Role::*};
    for closed in [false, true] {
        let (_dir, mut app) = fixture(2);
        let mut next = app.palettes.electrical.project.session.as_ref().unwrap().manifest.clone();
        next.defaults.insert("OCS_REFMODE".into(), "X".into());
        next.defaults.insert("CHAR_H".into(), "C".into());
        publish(&mut app, next);
        let a = open(&mut app, 0);
        assert_eq!(app.electrical_snapshot(a).schematic.settings.grid.mode, Mode::X, "o WD_M recebe o X do projeto");
        let b = (!closed).then(|| open(&mut app, 1));
        xy_grid(&mut app, a, 40.);
        assert_eq!(app.electrical_snapshot(a).schematic.settings.grid.mode, Mode::XY);
        assert_eq!(sheet_override(&app, 0, "OCS_REFMODE").as_deref(), Some("XY"), "closed={closed}");
        let reference = parent_reference(&app, a);
        let tag = component_attr(&app, a, Parent, "TAG1");
        assert!(tag.ends_with(&reference), "closed={closed}: {tag} / {reference}");
        let b = b.unwrap_or_else(|| open(&mut app, 1));
        assert_eq!(component_attr(&app, b, Child, "TAG2"), tag, "closed={closed}");
        assert_eq!(component_attr(&app, b, Child, "XREF"), format!("1-{reference}"), "closed={closed}");
        if !closed {
            app.active_tab = a;
            app.undo_steps(1);
            app.finish_all_pending_history();
            assert_eq!(app.electrical_snapshot(a).schematic.settings.grid.mode, Mode::X);
            assert_eq!(sheet_override(&app, 0, "OCS_REFMODE").as_deref(), Some("X"), "o UNDO volta o manifesto");
            let reference = parent_reference(&app, a);
            let tag = component_attr(&app, a, Parent, "TAG1");
            assert!(tag.ends_with(&reference), "{tag} / {reference}");
            assert_eq!(component_attr(&app, b, Child, "TAG2"), tag);
            assert_eq!(component_attr(&app, b, Child, "XREF"), format!("1-{reference}"));
        }
        save(&mut app);
        let (parent, child, xref) = saved_pair(&app);
        assert_eq!(parent, child, "closed={closed}");
        assert!(xref.starts_with("1-") && parent.ends_with(&xref[2..]), "closed={closed}: {parent} / {xref}");
    }
}

/// Caso 2: AESHEETPROPERTIES com a folha aberta em X muda o override para L
/// (escada): o WD_M aberto muda no mesmo passo, e tag e XREF saem pela escada.
#[test]
fn f2ad_sheet_properties_override_reaches_the_open_drawing() {
    use ocs_electrical::{reference::Mode, symbols::Role::*};
    let (_dir, mut app) = fixture(2);
    let mut next = app.palettes.electrical.project.session.as_ref().unwrap().manifest.clone();
    next.defaults.insert("OCS_REFMODE".into(), "X".into());
    next.defaults.insert("CHAR_H".into(), "C".into());
    publish(&mut app, next);
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    assert_eq!(app.electrical_snapshot(a).schematic.settings.grid.mode, Mode::X);
    let zone = component_attr(&app, a, Parent, "TAG1");
    let id = app.palettes.electrical.project.session.as_ref().unwrap().manifest.sheets[0].id.to_string();
    app.palettes.electrical.project.state.selected = Some(id);
    let task = app.project_command("AESHEETPROPERTIES", "");
    drive(&mut app, task);
    for field in &mut app.palettes.electrical.project.state.form.as_mut().unwrap().fields {
        if field.key == "OCS_REFMODE" {
            field.value = "L".into();
        }
    }
    let task = app.project_submit();
    drive(&mut app, task);
    assert!(app.palettes.electrical.project.error.is_none(), "{:?}", app.palettes.electrical.project.error);
    app.finish_all_pending_history();
    assert_eq!(app.electrical_snapshot(a).schematic.settings.grid.mode, Mode::Ladder, "o WD_M aberto muda");
    let tag = component_attr(&app, a, Parent, "TAG1");
    assert_ne!(tag, zone);
    let reference = parent_reference(&app, a);
    assert!(tag.ends_with(&reference), "{tag} / {reference}");
    assert_eq!(component_attr(&app, b, Child, "TAG2"), tag);
    assert_eq!(component_attr(&app, b, Child, "XREF"), format!("1-{reference}"));
}

/// Caso 3: um desenho em XY com L no manifesto (estado divergente de um
/// projeto antigo). A troca de tag e a XREF usam a grade do desenho, a mesma
/// que gerou a tag; nunca a escada do manifesto.
#[test]
fn f2ad_divergent_xy_drawing_with_ladder_manifest_uses_the_drawing_grid() {
    use ocs_electrical::symbols::Role::*;
    let (_dir, mut app) = fixture(2);
    {
        let session = app.palettes.electrical.project.session.as_mut().unwrap();
        let mut next = session.manifest.clone();
        next.sheets[0].overrides.insert("OCS_REFMODE".into(), "L".into());
        run(session.save_manifest(next)).unwrap();
        let mut doc = saved_document(session, 0);
        drawings::apply_settings(
            &mut doc,
            &BTreeMap::from([
                ("OCS_REFMODE".into(), "XY".into()),
                ("DATUMX".into(), "-5".into()),
                ("DATUMY".into(), "15".into()),
                ("DISTH".into(), "50".into()),
                ("DISTV".into(), "30".into()),
                ("OCS_COLS".into(), "6".into()),
                ("OCS_ROWS".into(), "5".into()),
            ]),
        );
        let path = drawings::source(session, &session.manifest.sheets[0]);
        std::fs::write(path, ocs_save::serialize_document(&doc, "dwg").unwrap()).unwrap();
    }
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    xy_grid(&mut app, a, 40.);
    let reference = parent_reference(&app, a);
    let tag = component_attr(&app, a, Parent, "TAG1");
    assert!(tag.ends_with(&reference), "{tag} / {reference}");
    assert_eq!(component_attr(&app, b, Child, "TAG2"), tag);
    assert_eq!(component_attr(&app, b, Child, "XREF"), format!("1-{reference}"), "XREF pela grade do desenho");
    assert_eq!(sheet_override(&app, 0, "OCS_REFMODE").as_deref(), Some("XY"));
}

// ── Correções da 2ª ressimulação (F2-10 a F2-14) ───────────────────────────

fn pending_live(app: &OpenCADStudio) -> usize {
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    session.tasks.iter().filter(|t| t.kind == "electrical_live" && t.state == db::TaskState::Pending).count()
}

/// Tarefas pendentes cujo destino é a folha `n`.
fn pending_live_for(app: &OpenCADStudio, n: usize) -> usize {
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    let id = &session.manifest.sheets[n].id;
    session
        .tasks
        .iter()
        .filter(|t| t.kind == "electrical_live" && t.state == db::TaskState::Pending && t.objects.first() == Some(id))
        .count()
}

/// F2-11: a sequência do relatório. Override mudado com a folha fechada →
/// abrir (aplica) → salvar (conclui) → AEXYGRID → salvar → fechar → reabrir:
/// nada volta e nenhuma tarefa fica pendente.
#[test]
fn f2ad_closed_sheet_properties_task_completes_and_never_reapplies_old_settings() {
    use ocs_electrical::{reference::Mode, symbols::Role::*};
    let (_dir, mut app) = fixture(2);
    let mut next = app.palettes.electrical.project.session.as_ref().unwrap().manifest.clone();
    next.sheets[0].overrides.insert("OCS_REFMODE".into(), "X".into());
    next.sheets[0].overrides.insert("CHAR_H".into(), "C".into());
    publish(&mut app, next);
    assert_eq!(pending_live(&app), 1, "a folha fechada recebe pela fila");
    let a = open(&mut app, 0);
    assert_eq!(app.electrical_snapshot(a).schematic.settings.grid.mode, Mode::X, "aplicada ao abrir");
    save(&mut app);
    assert_eq!(pending_live_for(&app, 0), 0, "o AESAVEPROJECT conclui a tarefa aplicada");
    xy_grid(&mut app, a, 40.);
    let tag = component_attr(&app, a, Parent, "TAG1");
    assert_eq!(app.electrical_snapshot(a).schematic.settings.grid.mode, Mode::XY);
    save(&mut app);
    assert_eq!(pending_live_for(&app, 0), 0);
    let a = reopen(&mut app, 0, a);
    assert_eq!(app.electrical_snapshot(a).schematic.settings.grid.mode, Mode::XY, "reabrir não desfaz o AEXYGRID");
    assert_eq!(component_attr(&app, a, Parent, "TAG1"), tag);
    assert_eq!(sheet_override(&app, 0, "OCS_REFMODE").as_deref(), Some("XY"));
    assert_eq!(pending_live_for(&app, 0), 0);
    let b = open(&mut app, 1);
    assert_eq!(component_attr(&app, b, Child, "TAG2"), tag);
    save(&mut app);
    assert_eq!(pending_live(&app), 0, "nenhuma tarefa pendente no fim");
}

/// F2-11: uma tarefa antiga (ainda pendente) que encontra o manifesto já
/// mudado depois dela não reaplica o valor antigo: relê o manifesto.
#[test]
fn f2ad_stale_sheet_properties_task_rereads_the_current_manifest() {
    use ocs_electrical::reference::Mode;
    let (_dir, mut app) = fixture(2);
    let mut next = app.palettes.electrical.project.session.as_ref().unwrap().manifest.clone();
    next.sheets[0].overrides.insert("OCS_REFMODE".into(), "X".into());
    next.sheets[0].overrides.insert("CHAR_H".into(), "C".into());
    publish(&mut app, next);
    // Mudança posterior direto no manifesto (outra sessão), sem nova tarefa.
    {
        let session = app.palettes.electrical.project.session.as_mut().unwrap();
        let mut next = session.manifest.clone();
        next.sheets[0].overrides.insert("OCS_REFMODE".into(), "L".into());
        run(session.save_manifest(next)).unwrap();
    }
    let a = open(&mut app, 0);
    assert_eq!(app.electrical_snapshot(a).schematic.settings.grid.mode, Mode::Ladder, "vale o manifesto atual");
    save(&mut app);
    assert_eq!(pending_live_for(&app, 0), 0);
}

fn form_value(app: &OpenCADStudio, key: &str) -> String {
    let form = app.palettes.electrical.project.state.form.as_ref().unwrap();
    form.fields.iter().find(|f| f.key == key).unwrap().value.clone()
}

/// Nota nova da 2ª ressimulação: AESHEETPROPERTIES pela linha de comando age
/// sobre o desenho ativo (folha 2), não sobre a folha selecionada no
/// gerenciador (folha 1); o botão do painel continua com a selecionada.
#[test]
fn f2ad_sheet_properties_command_uses_the_active_drawing() {
    let (_dir, mut app) = fixture(2);
    let _a = open(&mut app, 0);
    let b = open(&mut app, 1);
    let first = app.palettes.electrical.project.session.as_ref().unwrap().manifest.sheets[0].id.to_string();
    app.palettes.electrical.project.state.selected = Some(first);
    app.active_tab = b;
    let task = app.dispatch_command("AESHEETPROPERTIES");
    drive(&mut app, task);
    assert_eq!(form_value(&app, "number"), "2", "o desenho ativo");
    let first = app.palettes.electrical.project.session.as_ref().unwrap().manifest.sheets[0].id.to_string();
    app.palettes.electrical.project.state.selected = Some(first);
    let epoch = app.palettes.electrical.project.epoch;
    let task = app.on_electrical_project(ProjectMsg::Command { epoch, name: "AESHEETPROPERTIES".into() });
    drive(&mut app, task);
    assert_eq!(form_value(&app, "number"), "1", "pelo gerenciador, a folha selecionada");
    // Um desenho fora do projeto: vale a folha selecionada.
    app.push_test_document();
    app.active_tab = app.tabs.len() - 1;
    let task = app.dispatch_command("AESHEETPROPERTIES");
    drive(&mut app, task);
    assert_eq!(form_value(&app, "number"), "1");
}

/// F2-13 em projeto: editar um atributo do contato numa folha que nunca foi
/// numerada (nem por AELIVEUPDATE) não insere números de fio.
#[test]
fn f2ad_attribute_edit_on_an_unnumbered_project_sheet_inserts_no_wire_number() {
    use ocs_electrical::symbols::Role::*;
    let (_dir, mut app) = fixture(2);
    let _a = open(&mut app, 0);
    let b = open(&mut app, 1);
    assert!(app.electrical_snapshot(b).wire_numbers.is_empty());
    let key = app.electrical_snapshot(b).schematic.components.iter().find(|c| c.role == Child).unwrap().key;
    let mut ins = app.el_insert(b, key).unwrap();
    assert!(drawing::set_attributes(&mut ins, &[("DESC1", "Bomba".to_string())]));
    app.active_tab = b;
    app.el_undo(b, "ATTEDIT");
    app.el_update(b, EntityType::Insert(ins));
    app.finish_all_pending_history();
    assert!(app.electrical_snapshot(b).wire_numbers.is_empty());
    app.electrical(b, Request::UpdateLive);
    app.finish_all_pending_history();
    assert!(app.electrical_snapshot(b).wire_numbers.is_empty());
}

/// Edita a TAG2 do filho como o painel Propriedades (passo CAD genérico).
fn type_child_tag(app: &mut OpenCADStudio, b: usize, value: &str) {
    use ocs_electrical::symbols::Role::*;
    let key = app.electrical_snapshot(b).schematic.components.iter().find(|c| c.role == Child).unwrap().key;
    let mut ins = app.el_insert(b, key).unwrap();
    assert!(drawing::set_attributes(&mut ins, &[("TAG2", value.to_string())]));
    app.active_tab = b;
    app.el_undo(b, "ATTEDIT");
    app.el_update(b, EntityType::Insert(ins));
    app.finish_all_pending_history();
}

fn child_link(app: &OpenCADStudio, b: usize) -> Option<String> {
    use ocs_electrical::symbols::Role::*;
    let key = app.electrical_snapshot(b).schematic.components.iter().find(|c| c.role == Child).unwrap().key;
    drawing::parent_link(app.tabs[b].scene.session.document.get_entity(document::Handle::new(key)).unwrap())
}

fn no_parent_issues(app: &mut OpenCADStudio, i: usize) -> usize {
    let snap = app.electrical_snapshot(i);
    let mut issues = ocs_electrical::audit::run(&snap.schematic);
    app.project_orphans(i, &snap, &mut issues);
    issues.into_iter().filter(|x| x.code == "NO_PARENT").count()
}

/// F2-14: a TAG2 digitada para uma tag sem pai fica (Online e Offline), o
/// vínculo PARENT sai, o filho fica sem XREF e o AEAUDIT aponta NO_PARENT;
/// o AELIVEUPDATE não volta a tag. UNDO/REDO sem mensagem de erro. Para a
/// tag de um pai existente, o filho é reassociado a ele.
#[test]
fn f2ad_typed_child_tag_without_parent_stays_and_unlinks() {
    use ocs_electrical::symbols::Role::*;
    for live in ["ONLINE", "OFFLINE"] {
        let (_dir, mut app) = fixture(2);
        let mut next = app.palettes.electrical.project.session.as_ref().unwrap().manifest.clone();
        next.defaults.insert("OCS_LIVE".into(), live.into());
        publish(&mut app, next);
        let a = open(&mut app, 0);
        let b = open(&mut app, 1);
        revise(&mut app, a, 300);
        let tag = component_attr(&app, a, Parent, "TAG1");
        if live == "OFFLINE" {
            app.electrical(b, Request::UpdateLive);
            app.finish_all_pending_history();
        }
        assert_eq!(component_attr(&app, b, Child, "TAG2"), tag, "{live}");
        assert!(child_link(&app, b).is_some(), "{live}: o filho tem vínculo");
        type_child_tag(&mut app, b, "K9");
        assert_eq!(component_attr(&app, b, Child, "TAG2"), "K9", "{live}: o valor digitado fica");
        assert_eq!(child_link(&app, b), None, "{live}: o vínculo sai no mesmo passo");
        app.active_tab = b;
        app.electrical(b, Request::UpdateLive);
        app.finish_all_pending_history();
        assert_eq!(component_attr(&app, b, Child, "TAG2"), "K9", "{live}: AELIVEUPDATE não desfaz");
        assert_eq!(component_attr(&app, b, Child, "XREF"), "", "{live}: sem XREF");
        if live == "OFFLINE" {
            // Offline, a folha do pai espera o próprio AELIVEUPDATE.
            app.active_tab = a;
            app.electrical(a, Request::UpdateLive);
            app.finish_all_pending_history();
            assert_eq!(component_attr(&app, b, Child, "TAG2"), "K9", "{live}");
        }
        assert!(!component_attr(&app, a, Parent, "XREFNO").contains("2-"), "{live}: o pai perde o filho");
        assert_eq!(no_parent_issues(&mut app, b), 1, "{live}: NO_PARENT");
        // Para a tag de um pai existente, o filho volta a ele (e ao vínculo).
        type_child_tag(&mut app, b, &tag);
        if live == "OFFLINE" {
            app.electrical(b, Request::UpdateLive);
            app.finish_all_pending_history();
        }
        assert_eq!(component_attr(&app, b, Child, "XREF"), "1-300", "{live}");
        assert!(child_link(&app, b).is_some(), "{live}: vínculo com o pai da tag digitada");
        assert_eq!(no_parent_issues(&mut app, b), 0, "{live}");
    }
}

/// F2-14: o REDO da edição explícita da TAG2 (Online) é aplicado sem a
/// mensagem "Um desenho relacionado mudou".
#[test]
fn f2ad_redo_of_typed_child_tag_applies_without_error() {
    use ocs_electrical::symbols::Role::*;
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    revise(&mut app, a, 300);
    let tag = component_attr(&app, a, Parent, "TAG1");
    type_child_tag(&mut app, b, "K9");
    let xrefno = component_attr(&app, a, Parent, "XREFNO");
    app.active_tab = b;
    let start = app.command_line.history.len();
    app.undo_steps(1);
    app.finish_all_pending_history();
    assert_eq!(component_attr(&app, b, Child, "TAG2"), tag);
    assert!(child_link(&app, b).is_some());
    assert!(component_attr(&app, a, Parent, "XREFNO").contains("2-"), "o UNDO devolve o filho ao pai");
    app.active_tab = b;
    app.redo_steps(1);
    app.finish_all_pending_history();
    assert_eq!(component_attr(&app, b, Child, "TAG2"), "K9");
    assert_eq!(child_link(&app, b), None);
    assert_eq!(component_attr(&app, a, Parent, "XREFNO"), xrefno);
    let lines: Vec<_> = app.command_line.history[start..].iter().map(|e| e.text.clone()).collect();
    assert!(!lines.iter().any(|l| l.contains("related drawing")), "{lines:?}");
}

/// F2-14: se a folha relacionada recebeu outra edição, o UNDO na origem é
/// aplicado, a edição independente fica, e a orientação de executar
/// AELIVEUPDATE sai como aviso, não como erro.
#[test]
fn f2ad_replay_over_independent_edit_is_guidance_not_error() {
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    move_parent(&mut app, a);
    app.active_tab = b;
    for line in ["LINE", "300,300", "320,320", ""] {
        let _ = app.update(Message::CommandInput(line.into()));
        let _ = app.update(Message::CommandLine(CommandLineMsg::Submit));
    }
    app.finish_all_pending_history();
    app.command_line.last_error = None;
    let start = app.command_line.history.len();
    app.active_tab = a;
    app.undo_steps(1);
    let lines: Vec<_> = app.command_line.history[start..].iter().map(|e| e.text.clone()).collect();
    assert!(lines.iter().any(|l| l.contains("related drawing has changed")), "{lines:?}");
    assert!(app.command_line.last_error.is_none(), "{:?}", app.command_line.last_error);
    assert_eq!(app.tabs[b].history.last_undo().unwrap().label(), "LINE");
}

// ── F2-10: tag de pai única no projeto; o filho segue o pai do vínculo ────

/// A aba aberta da folha `n`.
fn tab_of(app: &OpenCADStudio, n: usize) -> usize {
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    app.live_tab(session, &session.manifest.sheets[n].id).unwrap()
}

fn key_of(app: &OpenCADStudio, i: usize, role: ocs_electrical::symbols::Role) -> u64 {
    app.electrical_snapshot(i).schematic.components.iter().find(|c| c.role == role).unwrap().key
}

/// Troca o filho da folha `i` por um pai (bobina no degrau 100) com a tag
/// digitada `tag`.
fn child_to_parent(app: &mut OpenCADStudio, i: usize, tag: &str) {
    use ocs_electrical::symbols::Role::*;
    app.active_tab = i;
    let child = key_of(app, i, Child);
    app.electrical(i, Request::EraseComponents(vec![child]));
    app.electrical(
        i,
        Request::InsertComponent { symbol: "HCR1".into(), at: p(60.0, 0.0), values: vec![("TAG1".into(), tag.into())] },
    );
    app.finish_all_pending_history();
}

fn update_live(app: &mut OpenCADStudio, i: usize) {
    app.active_tab = i;
    app.electrical(i, Request::UpdateLive);
    app.finish_all_pending_history();
}

fn retag(app: &mut OpenCADStudio, i: usize) {
    app.active_tab = i;
    app.electrical(i, Request::Retag);
    app.finish_all_pending_history();
}

fn audit(app: &mut OpenCADStudio, i: usize) -> Vec<(String, String)> {
    let snap = app.electrical_snapshot(i);
    let mut issues = ocs_electrical::audit::run(&snap.schematic);
    app.project_orphans(i, &snap, &mut issues);
    issues.into_iter().map(|x| (x.code.to_string(), x.message)).collect()
}

/// Projeto de 4 folhas: pai K100 na 1 com filho na 2; pai na 3 (tag
/// digitada `third`) com filho na 4. Os filhos têm o vínculo PARENT.
fn two_pairs(third: &str) -> (tempfile::TempDir, OpenCADStudio, [usize; 4]) {
    use ocs_electrical::symbols::Role::*;
    let (dir, mut app) = fixture(4);
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    // A tag da fixture foi digitada (CR100); pela alocação, a bobina IEC no
    // degrau 100 é K100, e o filho da folha 2 acompanha.
    retag(&mut app, a);
    assert_eq!(component_attr(&app, a, Parent, "TAG1"), "K100");
    assert_eq!(component_attr(&app, b, Child, "TAG2"), "K100");
    let c = open(&mut app, 2);
    child_to_parent(&mut app, c, third);
    let d = open(&mut app, 3);
    type_child_tag(&mut app, d, third);
    for i in [b, d] {
        update_live(&mut app, i);
        assert!(child_link(&app, i).is_some(), "o filho da folha {} tem vínculo", i);
    }
    assert_eq!(component_attr(&app, b, Child, "XREF"), "1-100");
    assert_eq!(component_attr(&app, d, Child, "XREF"), "3-100");
    save(&mut app);
    (dir, app, [a, b, c, d])
}

/// Passos 1 e 2 do relatório: a folha 3 refaz as tags (AERETAG, como a troca
/// para escada) no mesmo degrau do pai K100 da folha 1 → K100A, e só o
/// filho dela (folha 4) acompanha. A revisão da escada da folha 3 leva só o
/// filho da folha 4, aberta ou fechada; o filho da folha 2 fica com o pai
/// da folha 1, e o AEAUDIT não acusa NO_CHILD nem DUP_TAG.
#[test]
fn f2ad_parent_tag_is_unique_in_the_project_and_children_follow_their_own_parent() {
    use ocs_electrical::symbols::Role::*;
    let (_dir, mut app, [a, b, c, d]) = two_pairs("CR7");
    retag(&mut app, c);
    assert_eq!(component_attr(&app, c, Parent, "TAG1"), "K100A", "sufixo da lista TAG-RSUF");
    assert_eq!(component_attr(&app, a, Parent, "TAG1"), "K100");
    assert_eq!(component_attr(&app, d, Child, "TAG2"), "K100A");
    assert_eq!(component_attr(&app, b, Child, "TAG2"), "K100", "o filho da folha 2 não vai junto");
    assert_eq!(component_attr(&app, b, Child, "XREF"), "1-100");
    assert!(component_attr(&app, a, Parent, "XREFNO").contains("2-"));
    assert!(!component_attr(&app, a, Parent, "XREFNO").contains("4-"), "{}", component_attr(&app, a, Parent, "XREFNO"));
    assert!(component_attr(&app, c, Parent, "XREFNO").contains("4-"));
    assert!(!component_attr(&app, c, Parent, "XREFNO").contains("2-"));
    // AERETAG de novo não muda nada (K100 continua da folha 1).
    retag(&mut app, c);
    assert_eq!(component_attr(&app, c, Parent, "TAG1"), "K100A");
    save(&mut app);
    // Revisão da escada da folha 3 com a folha 2 fechada.
    app.close_tab_at(b, None, false);
    let (a, c, d) = (tab_of(&app, 0), tab_of(&app, 2), tab_of(&app, 3));
    revise(&mut app, c, 500);
    let moved = component_attr(&app, c, Parent, "TAG1");
    assert!(moved.ends_with("500"), "{moved}");
    assert_eq!(component_attr(&app, d, Child, "TAG2"), moved);
    save(&mut app);
    let b = open(&mut app, 1);
    assert_eq!(component_attr(&app, b, Child, "TAG2"), "K100", "o filho da folha 2 fica com o pai da folha 1");
    assert_eq!(component_attr(&app, b, Child, "XREF"), "1-100");
    for i in [a, c] {
        let found = audit(&mut app, i);
        assert!(!found.iter().any(|(code, _)| code == "NO_CHILD" || code == "DUP_TAG"), "{found:?}");
    }
}

/// O valor TAG sugerido pelo diálogo de inserção do componente.
fn suggested_tag(app: &mut OpenCADStudio, i: usize, at: ocs_electrical::geom::P2) -> String {
    app.active_tab = i;
    app.electrical(i, Request::ComponentDialog { symbol: "HCR1".into(), at });
    let def = app.tabs[i].active_cmd.as_ref().unwrap().dialog_command().unwrap().modal_dialog().unwrap();
    let json = serde_json::to_value(&def).unwrap();
    fn find(v: &serde_json::Value) -> Option<String> {
        match v {
            serde_json::Value::Object(m) => {
                if m.get("id").and_then(|x| x.as_str()) == Some("TAG") {
                    return m.get("default").and_then(|x| x.as_str()).map(str::to_string);
                }
                m.values().find_map(find)
            }
            serde_json::Value::Array(a) => a.iter().find_map(find),
            _ => None,
        }
    }
    let tag = find(&json).expect("campo TAG");
    app.tabs[i].active_cmd = None;
    tag
}

/// Passo 4 do relatório: a inserção comum de uma bobina no mesmo degrau de
/// duas folhas não repete a tag (a segunda recebe o sufixo).
#[test]
fn f2ad_inserting_on_the_same_rung_of_two_sheets_gets_a_suffix() {
    let (_dir, mut app) = fixture(2);
    let a = open(&mut app, 0);
    let b = open(&mut app, 1);
    let first = suggested_tag(&mut app, a, p(60.0, -20.0));
    assert_eq!(first, "K101");
    app.electrical(a, Request::InsertComponent { symbol: "HCR1".into(), at: p(60.0, -20.0), values: vec![("TAG1".into(), first)] });
    app.finish_all_pending_history();
    assert_eq!(suggested_tag(&mut app, b, p(60.0, -20.0)), "K101A");
    // Fechada, a folha 1 continua reservando a tag.
    save(&mut app);
    app.close_tab_at(a, None, false);
    let b = tab_of(&app, 1);
    assert_eq!(suggested_tag(&mut app, b, p(60.0, -20.0)), "K101A");
}

/// Projeto antigo (antes da correção) com a mesma tag em pais de duas
/// folhas: o AEAUDIT aponta a duplicidade no projeto, o AERETAG resolve com
/// o sufixo, e cada filho segue o pai do seu vínculo.
#[test]
fn f2ad_old_duplicate_parent_tag_is_audited_and_aeretag_resolves_it() {
    use ocs_electrical::symbols::Role::*;
    let (_dir, mut app, [a, b, c, d]) = two_pairs("CR7");
    // Os dados de antes da correção: a folha 3 com K100, sem sufixo, e o
    // filho dela com a mesma tag, ambos com o vínculo antigo.
    for (i, role, name) in [(c, Parent, "TAG1"), (d, Child, "TAG2")] {
        let key = key_of(&app, i, role);
        let mut ins = app.el_insert(i, key).unwrap();
        drawing::set_attributes(&mut ins, &[(name, "K100".to_string())]);
        app.tabs[i].scene.update_entity(EntityType::Insert(ins));
    }
    assert!(child_link(&app, d).is_some() && child_link(&app, b).is_some());
    for i in [a, c] {
        let found = audit(&mut app, i);
        assert!(
            found.iter().any(|(code, m)| code == "DUP_TAG" && m.contains("K100") && m.contains("in the project")),
            "{found:?}"
        );
    }
    retag(&mut app, c);
    assert_eq!(component_attr(&app, c, Parent, "TAG1"), "K100A");
    assert_eq!(component_attr(&app, d, Child, "TAG2"), "K100A", "o filho do vínculo acompanha");
    assert_eq!(component_attr(&app, b, Child, "TAG2"), "K100", "o outro filho fica");
    assert_eq!(component_attr(&app, a, Parent, "TAG1"), "K100");
    for i in [a, c] {
        let found = audit(&mut app, i);
        assert!(!found.iter().any(|(code, _)| code == "DUP_TAG" || code == "NO_CHILD"), "{found:?}");
    }
}

/// Grava o override `key` da folha `n` (vazio: usar o projeto), como o
/// AESHEETPROPERTIES.
fn sheet_property(app: &mut OpenCADStudio, n: usize, key: &str, value: &str) {
    let mut next = app.palettes.electrical.project.session.as_ref().unwrap().manifest.clone();
    if value.is_empty() {
        next.sheets[n].overrides.remove(key);
    } else {
        next.sheets[n].overrides.insert(key.into(), value.into());
    }
    publish(app, next);
    app.finish_all_pending_history();
}

/// Passos 1 a 3 do relatório pela troca do sistema de referência: a folha 3
/// em zonas (X) passa a escada (L) e colide com o K100 da folha 1 → K100A;
/// a revisão da escada e a volta para "usar projeto" (X) levam só o filho
/// da folha 4. O filho da folha 2 nunca sai do pai da folha 1.
#[test]
fn f2ad_reference_mode_changes_keep_project_unique_tags_and_own_children() {
    use ocs_electrical::symbols::Role::*;
    let (_dir, mut app, [a, b, c, d]) = two_pairs("CR7");
    let mut next = app.palettes.electrical.project.session.as_ref().unwrap().manifest.clone();
    next.sheets[2].overrides.insert("CHAR_H".into(), "C".into());
    publish(&mut app, next);
    sheet_property(&mut app, 2, "OCS_REFMODE", "X");
    let zone = component_attr(&app, c, Parent, "TAG1");
    assert_ne!(zone, "CR7", "a troca para X refaz a tag variável");
    assert_eq!(component_attr(&app, d, Child, "TAG2"), zone);
    sheet_property(&mut app, 2, "OCS_REFMODE", "L");
    assert_eq!(component_attr(&app, c, Parent, "TAG1"), "K100A", "passo 1: sufixo, sem repetir o K100 da folha 1");
    assert_eq!(component_attr(&app, d, Child, "TAG2"), "K100A");
    assert_eq!(component_attr(&app, d, Child, "XREF"), "3-100");
    assert_eq!(component_attr(&app, b, Child, "TAG2"), "K100");
    assert_eq!(component_attr(&app, b, Child, "XREF"), "1-100");
    revise(&mut app, c, 500);
    let revised = component_attr(&app, c, Parent, "TAG1");
    assert!(revised.ends_with("500"), "{revised}");
    assert_eq!(component_attr(&app, d, Child, "TAG2"), revised, "passo 2: o filho do vínculo");
    assert_eq!(component_attr(&app, b, Child, "TAG2"), "K100", "passo 2: o outro filho fica");
    assert_eq!(component_attr(&app, a, Parent, "TAG1"), "K100");
    sheet_property(&mut app, 2, "OCS_REFMODE", "");
    sheet_property(&mut app, 2, "OCS_REFMODE", "X");
    let back = component_attr(&app, c, Parent, "TAG1");
    assert_eq!(component_attr(&app, d, Child, "TAG2"), back, "passo 3");
    assert_eq!(component_attr(&app, b, Child, "TAG2"), "K100", "passo 3: o filho da folha 2 fica");
    assert!(component_attr(&app, a, Parent, "XREFNO").contains("2-"));
    assert!(!component_attr(&app, a, Parent, "XREFNO").contains("4-"));
}
