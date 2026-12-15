//! Percorre o mesmo pedido usado pela fila de comandos, em documentos reais.
use super::*;
use el::reference::{Grid as Layout, Mode};
use graphics::Action::*;

fn act(app: &mut OpenCADStudio, i: usize, a: graphics::Action) {
    app.finish_all_pending_history();
    let before = steps(app, i);
    app.electrical(i, Request::Graphics(a.clone()));
    app.finish_all_pending_history();
    assert_eq!(steps(app, i), before + 1, "{a:?}");
}

#[test]
fn f2d_grid_zone_wire_tags_xrefs_and_undo() {
    let (mut app, i) = app();
    let mut settings = el::settings::Settings::default();
    settings.combined_iec = true;
    settings.installation = "A=B".into();
    settings.location = "P".into();
    app.electrical(i, Request::Settings(settings));
    wire_at(&mut app, i, p(1., -5.), p(35., -5.));
    app.electrical(
        i,
        Request::InsertComponent {
            symbol: "HCR1".into(),
            at: p(12., -5.),
            values: values("TAG1", "K1"),
        },
    );
    app.electrical(
        i,
        Request::InsertComponent {
            symbol: "HCR21".into(),
            at: p(55., -40.),
            values: values("TAG2", "K1"),
        },
    );
    app.electrical(i, Request::WireNumbers { all: true, fixed: false });
    let grid = Layout {
        mode: Mode::XY,
        ..Default::default()
    };
    act(&mut app, i, Grid(grid.clone()));
    let snap = app.electrical_snapshot(i);
    let parent = snap
        .schematic
        .components
        .iter()
        .find(|c| c.role == el::symbols::Role::Parent)
        .unwrap();
    assert_eq!(parent.tag, "=A=B+P-K1A");
    assert_eq!(parent.xref, "=A=B+P-K1A 2B");
    assert_eq!(attr(&app, i, parent.key, "TAG1"), parent.tag);
    assert!(snap.wire_numbers.iter().any(|w| w.text == "1A"));
    assert!(el::reports::Report::build(el::reports::ReportKind::Component, &snap.schematic)
        .to_csv()
        .contains(&parent.tag));
    let zone = Layout {
        mode: Mode::X,
        dx: -40.,
        origin: p(80., 0.),
        horizontal: "C".into(),
        ..grid.clone()
    };
    act(&mut app, i, Grid(zone.clone()));
    let snapshot = app.electrical_snapshot(i);
    assert!(snapshot.schematic.components.iter().all(|c| c.tag == "=A=B+P-KD"));
    assert!(snapshot.wire_numbers.iter().any(|w| w.text == "D"));
    for ext in ["dwg", "dxf"] {
        let bytes = ocs_save::serialize_document(&app.tabs[i].scene.session.document, ext).unwrap();
        let doc = crate::io::load_bytes(&format!("ref.{ext}"), bytes).unwrap();
        let reopened = drawing::read(&doc);
        assert_eq!(reopened.schematic.settings.grid, zone);
        assert!(reopened.schematic.settings.combined_iec);
        assert_eq!(reopened.schematic.components.len(), 2);
        assert!(reopened.schematic.components.iter().all(|c| c.tag == "=A=B+P-KD"));
        assert_eq!(
            doc.entities()
                .filter_map(drawing::record_of)
                .filter(|r| r.kind == "REFGRID")
                .count(),
            zone.marks(2.5).len()
        );
    }
    app.undo_steps(1);
    let back = app.electrical_snapshot(i);
    assert_eq!(back.schematic.settings.grid, grid);
    assert_eq!(attr(&app, i, parent.key, "TAG1"), parent.tag);
    assert_eq!(back.wire_numbers.len(), snap.wire_numbers.len());
    assert!(back.wire_numbers.iter().any(|w| w.text == "1A"));
}

#[test]
fn f2d_location_copy_marks_and_conflicts() {
    let (mut app, i) = app();
    app.electrical(
        i,
        Request::Settings(el::settings::Settings {
            combined_iec: true,
            ..Default::default()
        }),
    );
    for (x, loc) in [(10., "A"), (55., "B"), (90., "A")] {
        let mut values = values("TAG1", "K7");
        values.push(("LOC".into(), loc.into()));
        app.electrical(
            i,
            Request::InsertComponent {
                symbol: "HCR1".into(),
                at: p(x, 0.),
                values,
            },
        );
    }
    let snap = app.electrical_snapshot(i);
    assert_eq!(snap.schematic.components.len(), 2);
    assert!(!el::audit::run(&snap.schematic).iter().any(|issue| issue.code == "DUP_TAG"));
    let first = snap.schematic.components.iter().find(|c| c.loc == "A").unwrap().key;
    let second = snap.schematic.components.iter().find(|c| c.loc == "B").unwrap().key;
    app.electrical(i, Request::Graphics(Copy(first, second)));
    assert_eq!(attr(&app, i, second, "LOC"), "B");
    act(
        &mut app,
        i,
        Box {
            a: p(20., 10.),
            b: p(0., -5.),
            inst: "F=G".into(),
            loc: "01".into(),
        },
    );
    assert_eq!(attr(&app, i, first, "TAG1"), "=F=G+01-K7");
    assert_eq!(attr(&app, i, second, "TAG1"), "+B-K7");
    app.undo_steps(1);
    assert_eq!(attr(&app, i, first, "TAG1"), "+A-K7");
    app.redo_steps(1);
    app.electrical(
        i,
        Request::EditComponent {
            key: second,
            values: values("TAG1", "K8"),
        },
    );
    act(&mut app, i, Copy(first, second));
    assert_eq!(attr(&app, i, second, "TAG1"), "=F=G+01-K8");
    act(&mut app, i, Symbol(first));
    act(&mut app, i, Link(first, second));
    for from in [true, false] {
        act(
            &mut app,
            i,
            Arrow {
                key: first,
                tip: p(40., if from { 12. } else { -12. }),
                from,
            },
        );
    }
    let mut ins = app.el_insert(i, first).unwrap();
    drawing::set_attributes(&mut ins, &[("TAG1", "K7".into())]);
    app.el_update(i, EntityType::Insert(ins));
    act(&mut app, i, Update);
    assert_eq!(attr(&app, i, first, "TAG1"), "=F=G+01-K7");
    for ext in ["dwg", "dxf"] {
        let bytes = ocs_save::serialize_document(&app.tabs[i].scene.session.document, ext).unwrap();
        let doc = crate::io::load_bytes(&format!("iec.{ext}"), bytes).unwrap();
        let reopened = drawing::read(&doc);
        assert!(reopened.schematic.wires.is_empty());
        for name in ["AELOCATIONBOX", "AELOCATIONSYMBOL", "AELINK", "AEREFARROWFROM", "AEREFARROWTO"] {
            assert!(
                doc.entities().filter_map(drawing::record_of).any(|r| r.kind == name),
                "{name} {ext}"
            );
        }
    }
}

#[test]
fn f2d_renumber_and_revise_keep_identity_and_wiring() {
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(ladder()));
    app.electrical(
        i,
        Request::InsertLadder(el::ladder::Ladder {
            origin: p(300., 0.),
            first_ref: 200,
            ..ladder()
        }),
    );
    app.electrical(
        i,
        Request::InsertComponent {
            symbol: "HCR1".into(),
            at: p(50., 0.),
            values: values("TAG1", "K100"),
        },
    );
    app.electrical(i, Request::WireNumbers { all: true, fixed: false });
    let snap = app.electrical_snapshot(i);
    let part = snap.schematic.wires.iter().find(|w| w.rail && w.a.x == 0.).unwrap().key;
    let id = |app: &OpenCADStudio| {
        drawing::record_of(app.tabs[i].scene.session.document.get_entity(h(part)).unwrap())
            .unwrap()
            .id
    };
    let guid = id(&app);
    act(&mut app, i, Renumber { first: 20, increment: 2 });
    let snap = app.electrical_snapshot(i);
    assert_eq!(snap.schematic.line_ref(p(300., 0.)), Some(28));
    assert_eq!(snap.schematic.components[0].tag, "K20");
    assert!(snap.wire_numbers.iter().any(|n| n.text == "20"));
    act(
        &mut app,
        i,
        Revise {
            part,
            first: 400,
            spacing: 18.,
            rungs: 6,
        },
    );
    let snap = app.electrical_snapshot(i);
    assert_eq!(snap.schematic.line_ref(p(20., -90.)), Some(410));
    assert_eq!(snap.schematic.components[0].tag, "K400");
    assert_eq!(id(&app), guid);
    assert_eq!(
        snap.schematic
            .wires
            .iter()
            .filter(|w| !w.rail && w.a.y == 0. && w.a.x < 200.)
            .count(),
        2
    );
    app.undo_steps(1);
    assert_eq!(app.electrical_snapshot(i).schematic.components[0].tag, "K20");
    app.electrical(
        i,
        Request::Graphics(Renumber {
            first: u32::MAX,
            increment: 1,
        }),
    );
    assert_eq!(app.electrical_snapshot(i).schematic.line_ref(p(20., 0.)), Some(20));
}

#[test]
fn f2d_grid_command_dialog_signed_steps_and_cancel() {
    use crate::command::CmdResult;
    use glam::DVec3;
    use ocs_plugin_api::dialog::{DialogResponse, DialogValue};
    let (mut app, i) = app();
    let _ = app.dispatch_command("AEXYGRID");
    let cmd = app.tabs[i].active_cmd.as_mut().unwrap();
    assert_eq!(cmd.name(), "AEXYGRID");
    let dlg = cmd.dialog_command_mut().unwrap();
    assert!(dlg.modal_dialog().is_some());
    let fields = HashMap::from([
        ("left".into(), DialogValue::Bool(true)),
        ("DISTH".into(), DialogValue::Number(18.)),
        ("CHAR_H".into(), DialogValue::Text("D".into())),
        ("CHAR_V".into(), DialogValue::Text("01".into())),
    ]);
    assert!(matches!(
        dlg.on_dialog_response(DialogResponse::Submitted(fields)),
        CmdResult::NeedPoint
    ));
    let _ = cmd.on_point(DVec3::new(88., 50., 0.));
    apply_queued(&mut app);
    let s = app.electrical_snapshot(i).schematic;
    assert_eq!(s.reference_text(p(69., 45.)).as_deref(), Some("E01"));
    let _ = app.dispatch_command("AEXZONE");
    let cmd = app.tabs[i].active_cmd.as_mut().unwrap();
    assert_eq!(cmd.name(), "AEXZONE");
    let dlg = cmd.dialog_command_mut().unwrap();
    assert!(matches!(dlg.on_dialog_response(DialogResponse::Cancelled), CmdResult::Cancel));
    assert_eq!(app.electrical_snapshot(i).schematic.settings.grid, s.settings.grid);
}

#[test]
fn f2d_mode_change_is_atomic_and_keeps_fixed_products() {
    let (mut app, i) = app();
    app.electrical(
        i,
        Request::InsertComponent {
            symbol: "HCR1".into(),
            at: p(10., 1.),
            values: values("TAG1", "7-K2"),
        },
    );
    let key = app.electrical_snapshot(i).schematic.components[0].key;
    app.electrical(i, Request::FixTag(key));
    let settings = el::settings::Settings {
        combined_iec: true,
        installation: "01".into(),
        location: "A".into(),
        ..Default::default()
    };
    app.electrical(i, Request::Settings(settings.clone()));
    assert_eq!(attr(&app, i, key, "TAG1F"), "=01+A-7-K2");
    app.electrical(i, Request::Settings(Default::default()));
    assert_eq!(attr(&app, i, key, "TAG1F"), "7-K2");
    app.electrical(i, Request::Settings(settings));
    app.electrical(
        i,
        Request::InsertComponent {
            symbol: "HCR1".into(),
            at: p(60., 1.),
            values: vec![("TAG1".into(), "7-K2".into()), ("LOC".into(), "B".into())],
        },
    );
    app.electrical(i, Request::Settings(Default::default()));
    assert!(app.electrical_snapshot(i).schematic.settings.combined_iec);
    assert_eq!(attr(&app, i, key, "TAG1F"), "=01+A-7-K2");
}

#[test]
fn f2d_switching_properties_keeps_only_current_marks() {
    let (mut app, i) = app();
    let grid = Layout {
        mode: Mode::XY,
        columns: 2,
        rows: 3,
        ..Default::default()
    };
    act(&mut app, i, Grid(grid.clone()));
    let marks = |app: &OpenCADStudio| {
        app.tabs[i]
            .scene
            .session
            .document
            .entities()
            .filter_map(drawing::record_of)
            .filter(|r| r.kind == "REFGRID")
            .count()
    };
    assert_eq!(marks(&app), grid.marks(2.5).len());
    app.electrical(i, Request::Settings(Default::default()));
    app.finish_all_pending_history();
    assert_eq!(marks(&app), 0);
    app.undo_steps(1);
    assert_eq!(marks(&app), grid.marks(2.5).len());
}

#[test]
fn f2d_shortening_a_wired_ladder_is_atomic() {
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(ladder()));
    app.electrical(
        i,
        Request::InsertComponent {
            symbol: "HCR1".into(),
            at: p(50., -60.),
            values: values("TAG1", "K103"),
        },
    );
    let snap = app.electrical_snapshot(i);
    let part = snap.schematic.wires.iter().find(|w| w.rail).unwrap().key;
    app.electrical(
        i,
        Request::Graphics(Revise {
            part,
            first: 10,
            spacing: 20.,
            rungs: 2,
        }),
    );
    let after = app.electrical_snapshot(i);
    assert_eq!(after.schematic.ladders, snap.schematic.ladders);
    assert_eq!(after.schematic.wires.len(), snap.schematic.wires.len());
    assert_eq!(after.schematic.components[0].tag, "K103");
}

#[test]
fn f2ad_online_ladder_commands_undo_and_redo_atomically() {
    let (mut app, i) = app();
    app.electrical(i, Request::Settings(el::settings::Settings {
        live_mode: el::settings::LiveMode::Online, ..Default::default()
    }));
    app.electrical(i, Request::InsertLadder(ladder()));
    app.electrical(i, Request::InsertComponent {
        symbol: "HCR1".into(), at: p(50., 0.), values: values("TAG1", "K100"),
    });
    app.electrical(i, Request::WireNumbers { all: true, fixed: false });
    app.finish_all_pending_history();
    let snap = app.electrical_snapshot(i);
    let part = snap.schematic.wires.iter().find(|w| w.rail).unwrap().key;
    let check = |app: &OpenCADStudio, n: &str| {
        let snap = app.electrical_snapshot(i);
        assert_eq!(snap.schematic.components[0].tag, format!("K{n}"));
        assert!(snap.wire_numbers.iter().any(|m| m.text == n));
    };
    for (action, before, after) in [
        (Revise {part, first: 200, spacing: 18., rungs: 5}, "100", "200"),
        (Renumber {first: 20, increment: 2}, "200", "20")
    ] {
        act(&mut app, i, action);
        check(&app, after);
        app.undo_steps(1);
        check(&app, before);
        app.redo_steps(1);
        check(&app, after);
    }
}
