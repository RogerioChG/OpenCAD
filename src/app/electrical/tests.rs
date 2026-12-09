//! The Electrical tab carried out on a real drawing.

use super::*;

fn app() -> (OpenCADStudio, usize) {
    let mut app = OpenCADStudio::new_for_test();
    let _ = app.automation_op(r#"{"op":"new"}"#);
    let i = app.active_tab;
    (app, i)
}

fn ladder() -> el::ladder::Ladder {
    el::ladder::Ladder {
        origin: p(0.0, 0.0),
        width: 200.0,
        spacing: 20.0,
        rungs: 4,
        first_ref: 100,
        increment: 1,
        show_refs: true,
        draw_rungs: true,
        phases: 1,
    }
}

fn values(tag_attr: &str, tag: &str) -> Vec<(String, String)> {
    vec![(tag_attr.into(), tag.into()), ("DESC1".into(), "MOTOR START".into())]
}

#[test]
fn a_control_circuit_from_ladder_to_reports() {
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(ladder()));
    let snap = app.electrical_snapshot(i);
    assert_eq!(snap.schematic.ladders.len(), 1, "the ladder reads back");
    assert_eq!(snap.schematic.wires.iter().filter(|w| w.rail).count(), 2, "two rails");
    assert_eq!(snap.schematic.wires.iter().filter(|w| !w.rail).count(), 4, "four rungs");
    assert_eq!(snap.schematic.line_ref(p(50.0, 0.0)), Some(100));

    // A push button on rung 100 and a coil on it, then a NO contact of the
    // coil on rung 101.
    app.electrical(i, Request::InsertComponent { symbol: "HPB11".into(), at: p(40.0, 0.0), values: values("TAG1", "PB100") });
    app.electrical(i, Request::InsertComponent { symbol: "HCR1".into(), at: p(150.0, 0.0), values: values("TAG1", "CR100") });
    app.electrical(i, Request::InsertComponent { symbol: "HCR21".into(), at: p(60.0, -20.0), values: values("TAG2", "CR100") });
    let snap = app.electrical_snapshot(i);
    assert_eq!(snap.schematic.components.len(), 3, "{:?}", snap.schematic.components);
    // The rung was broken around each symbol: 3 pieces on rung 100.
    let on_100 = snap.schematic.wires.iter().filter(|w| !w.rail && w.a.y.abs() < 1e-6).count();
    assert_eq!(on_100, 3, "{:?}", snap.schematic.wires);
    let coil = snap.schematic.components.iter().find(|c| c.tag == "CR100" && c.role == el::symbols::Role::Parent).unwrap();
    assert_eq!(coil.pins.len(), 2);
    // Cross-references: the coil lists its NO contact on 101.
    let ins = app.el_insert(i, coil.key).unwrap();
    let xno = ins.attributes.iter().find(|a| a.tag == "XREFNO").map(|a| a.value.clone());
    assert_eq!(xno.as_deref(), Some("101"), "{:?}", ins.attributes.iter().map(|a| (&a.tag, &a.value)).collect::<Vec<_>>());
    let contact = snap.schematic.components.iter().find(|c| c.role == el::symbols::Role::Child).unwrap();
    let ins = app.el_insert(i, contact.key).unwrap();
    assert_eq!(ins.attributes.iter().find(|a| a.tag == "XREF").map(|a| a.value.as_str()), Some("100"));

    // Wire numbers on every network with a component pin.
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    let snap = app.electrical_snapshot(i);
    assert!(snap.wire_numbers.len() >= 2, "{:?}", snap.wire_numbers);
    assert!(snap.wire_numbers.iter().all(|n| !n.text.is_empty()));
    let before = snap.wire_numbers.len();
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    assert_eq!(app.electrical_snapshot(i).wire_numbers.len(), before, "new-only numbering adds nothing twice");

    // Reports.
    let snap = app.electrical_snapshot(i);
    let bom = el::reports::Report::build(el::reports::ReportKind::BillOfMaterials, &snap.schematic);
    assert!(!bom.rows.is_empty());
    let from_to = el::reports::Report::build(el::reports::ReportKind::WireFromTo, &snap.schematic);
    assert!(!from_to.rows.is_empty());

    // Erasing the push button heals the rung.
    let pb = snap.schematic.components.iter().find(|c| c.tag == "PB100").unwrap().key;
    app.electrical(i, Request::EraseComponents(vec![pb]));
    let snap = app.electrical_snapshot(i);
    assert_eq!(snap.schematic.components.len(), 2);
    let on_100 = snap.schematic.wires.iter().filter(|w| !w.rail && w.a.y.abs() < 1e-6).count();
    assert_eq!(on_100, 2, "{:?}", snap.schematic.wires);

    // Undo goes back step by step.
    assert!(app.tabs[i].history.undo_stack.step_labels(None).len() >= 5);
}

#[test]
fn settings_round_trip_through_wd_m() {
    let (mut app, i) = app();
    let mut s = el::settings::Settings::default();
    s.sheet = "07".into();
    s.tag_mode = el::settings::TagMode::Sequential;
    app.electrical(i, Request::Settings(s.clone()));
    let got = app.electrical_snapshot(i);
    assert!(got.settings_insert.is_some());
    assert_eq!(got.schematic.settings.sheet, "07");
    assert_eq!(got.schematic.settings.tag_mode, el::settings::TagMode::Sequential);
    // Saving again updates the same block.
    s.sheet = "08".into();
    app.electrical(i, Request::Settings(s));
    let doc = &app.tabs[i].scene.session.document;
    let n = doc.entities().filter(|e| matches!(e, EntityType::Insert(x) if x.block_name == "WD_M")).count();
    assert_eq!(n, 1);
    assert_eq!(app.electrical_snapshot(i).schematic.settings.sheet, "08");
}

#[test]
fn retag_toggle_and_fix() {
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(ladder()));
    app.electrical(i, Request::InsertComponent { symbol: "HCR1".into(), at: p(150.0, -20.0), values: values("TAG1", "CR999") });
    app.electrical(i, Request::InsertComponent { symbol: "HCR21".into(), at: p(60.0, -40.0), values: values("TAG2", "CR999") });
    app.electrical(i, Request::Retag);
    let snap = app.electrical_snapshot(i);
    let tags: Vec<&str> = snap.schematic.components.iter().map(|c| c.tag.as_str()).collect();
    // IEC is the default standard: a relay is family K.
    assert!(tags.iter().all(|t| *t == "K101"), "{tags:?}");

    let contact = snap.schematic.components.iter().find(|c| c.role == el::symbols::Role::Child).unwrap().key;
    app.electrical(i, Request::ToggleNoNc(contact));
    let snap = app.electrical_snapshot(i);
    let c = snap.schematic.components.iter().find(|c| c.key == contact).unwrap();
    assert_eq!(c.contact, Some(el::symbols::Contact::Nc), "{}", c.symbol);

    let coil = snap.schematic.components.iter().find(|c| c.role == el::symbols::Role::Parent).unwrap().key;
    app.electrical(i, Request::FixTag(coil));
    assert_eq!(app.electrical_snapshot(i).fixed_tags.get(&coil), Some(&true));
}

#[test]
fn queued_requests_run_through_aeapply() {
    let (mut app, i) = app();
    let _ = queue(Request::InsertLadder(ladder()));
    let _ = app.dispatch_command("_AEAPPLY");
    assert_eq!(app.electrical_snapshot(i).schematic.ladders.len(), 1);
}

/// Writes a demonstration drawing to `$AE_DEMO` (run on demand).
#[test]
#[ignore]
fn demo_drawing() {
    let Ok(path) = std::env::var("AE_DEMO") else { return };
    let (mut app, i) = app();
    app.electrical(i, Request::Settings(el::settings::Settings::default()));
    app.electrical(i, Request::InsertLadder(ladder()));
    app.electrical(i, Request::InsertComponent { symbol: "HPB12".into(), at: p(20.0, 0.0), values: values("TAG1", "S100") });
    app.electrical(i, Request::InsertComponent { symbol: "HPB11".into(), at: p(50.0, 0.0), values: values("TAG1", "S101") });
    app.electrical(i, Request::InsertComponent { symbol: "HCR1".into(), at: p(170.0, 0.0), values: values("TAG1", "K100") });
    app.electrical(i, Request::InsertComponent { symbol: "HCR21".into(), at: p(50.0, -20.0), values: values("TAG2", "K100") });
    app.electrical(i, Request::InsertComponent { symbol: "HLT1".into(), at: p(170.0, -20.0), values: values("TAG1", "H101") });
    app.electrical(i, Request::InsertComponent { symbol: "HCR22".into(), at: p(50.0, -40.0), values: values("TAG2", "K100") });
    app.electrical(i, Request::InsertComponent { symbol: "HMO1".into(), at: p(170.0, -40.0), values: values("TAG1", "M102") });
    app.electrical(i, Request::WireNumbers { all: true, fixed: false });
    app.electrical(i, Request::DotTees);
    let r = app.automation_op(&format!(r#"{{"op":"save","path":"{path}"}}"#));
    eprintln!("{r:?}");
}

/// A component dropped on a numbered wire leaves no number on top of it,
/// and renumbering all wires leaves no stale number behind.
#[test]
fn no_wire_number_is_left_on_a_component() {
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(ladder()));
    app.electrical(i, Request::InsertComponent { symbol: "HCR1".into(), at: p(170.0, 0.0), values: values("TAG1", "K100") });
    app.electrical(i, Request::WireNumbers { all: true, fixed: false });
    app.electrical(i, Request::InsertComponent { symbol: "HPB11".into(), at: p(80.0, 0.0), values: values("TAG1", "S100") });
    app.electrical(i, Request::WireNumbers { all: true, fixed: false });
    let snap = app.electrical_snapshot(i);
    for c in &snap.schematic.components {
        for n in &snap.wire_numbers {
            assert!(!el::geom::on_segment(n.at, c.pins[0], c.pins[1], 0.05), "{} sits on {}", n.text, c.tag);
        }
    }
    // Each number lies on a wire.
    for n in &snap.wire_numbers {
        assert!(snap.schematic.wire_near(n.at, 0.05).is_some(), "{} is off every wire", n.text);
    }
}
