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
    let _ = app.el_queue(i).push(Request::InsertLadder(ladder()));
    let _ = app.dispatch_command("_AEAPPLY");
    assert_eq!(app.electrical_snapshot(i).schematic.ladders.len(), 1);
    assert_eq!(app.tabs[i].electrical.queue.len(), 0);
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

// ── One queue per document, one undo step per command ────────────────────

/// Two drawings open at once: what a command queues runs on the drawing it
/// was started in, whichever tab is current when `_AEAPPLY` runs, and each
/// drawing's requests stay its own.
#[test]
fn each_document_runs_what_it_queued() {
    let (mut app, a) = app();
    app.push_test_document();
    let b = app.tabs.len() - 1;
    assert_ne!(a, b);
    let open = el::ladder::Ladder { draw_rungs: false, ..ladder() };
    app.electrical(a, Request::InsertLadder(open.clone()));
    app.electrical(b, Request::InsertLadder(el::ladder::Ladder { origin: p(0.0, -200.0), ..open }));
    let rungs = |app: &OpenCADStudio, j: usize| -> Vec<f64> {
        app.electrical_snapshot(j).schematic.wires.iter().filter(|w| !w.rail && (w.a.y - w.b.y).abs() < 1e-9).map(|w| w.a.y).collect()
    };
    assert!(rungs(&app, a).is_empty() && rungs(&app, b).is_empty());

    // AERUNG runs in A ...
    app.active_tab = a;
    let _ = app.dispatch_command("AERUNG");
    assert_eq!(app.tabs[a].active_cmd.as_ref().map(|c| c.name()), Some("AERUNG"));
    // ... and its pick lands while B is current, B having queued a rung of
    // its own.
    app.active_tab = b;
    let r = app.tabs[a].active_cmd.as_mut().unwrap().on_point(glam::DVec3::new(50.0, -20.0, 0.0));
    assert!(matches!(&r, crate::command::CmdResult::Dispatch(c) if c == "_AEAPPLY"));
    let _ = app.el_queue(b).push(Request::AddRung(p(50.0, -240.0)));
    assert_eq!((app.tabs[a].electrical.queue.len(), app.tabs[b].electrical.queue.len()), (1, 1));

    let _ = app.dispatch_command("_AEAPPLY");
    assert_eq!(rungs(&app, a), vec![-20.0], "A's rung is drawn in A");
    assert_eq!(rungs(&app, b), vec![-240.0], "B's rung is drawn in B only");
    assert_eq!((app.tabs[a].electrical.queue.len(), app.tabs[b].electrical.queue.len()), (0, 0));
    // Running the dispatch again does nothing twice.
    let _ = app.dispatch_command("_AESIGAPPLY");
    assert_eq!((rungs(&app, a).len(), rungs(&app, b).len()), (1, 1));
}

fn attr(app: &OpenCADStudio, i: usize, key: u64, tag: &str) -> String {
    match app.tabs[i].scene.session.document.get_entity(h(key)) {
        Some(EntityType::Insert(ins)) => ins.attributes.iter().find(|a| a.tag == tag).map(|a| a.value.clone()).unwrap_or_default(),
        _ => String::new(),
    }
}

fn steps(app: &OpenCADStudio, i: usize) -> usize {
    app.tabs[i].history.undo_stack.step_labels(None).len()
}

/// AEWIRENO numbers the wires and then refreshes the signal arrows' wire
/// numbers: one undo step, which UNDO and REDO take back and bring back
/// whole.
#[test]
fn wire_numbers_and_signal_arrows_undo_and_redo_as_one_step() {
    use signals::{read_arrows, SigRequest};
    use el::signals::SignalKind;
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(el::ladder::Ladder { draw_rungs: false, ..ladder() }));
    app.electrical(i, Request::InsertComponent { symbol: "HCR1".into(), at: p(20.0, 0.0), values: values("TAG1", "K100") });
    app.electrical(i, Request::InsertComponent { symbol: "HLT1".into(), at: p(150.0, -40.0), values: values("TAG1", "H102") });
    let snap = app.electrical_snapshot(i);
    let coil = snap.schematic.components.iter().find(|c| c.tag == "K100").unwrap().pins[1];
    let lamp = snap.schematic.components.iter().find(|c| c.tag == "H102").unwrap().pins[0];
    for (a, b) in [(coil, p(80.0, 0.0)), (p(100.0, -40.0), lamp)] {
        let mut l = Line::from_points(v3(a), v3(b));
        l.common.layer = "WIRES".into();
        app.el_add(i, vec![EntityType::Line(l)]);
    }
    app.signal(i, SigRequest::Insert { kind: SignalKind::Source, at: p(80.0, 0.0), side: 4, code: "SIG1".into(), desc: String::new() });
    app.signal(i, SigRequest::Insert { kind: SignalKind::Destination, at: p(100.0, -40.0), side: 1, code: "SIG1".into(), desc: String::new() });
    let arrows: Vec<u64> = read_arrows(&app.tabs[i].scene.session.document).iter().map(|a| a.key).collect();
    assert_eq!(arrows.len(), 2);
    let arrow_numbers = |app: &OpenCADStudio| -> Vec<String> { arrows.iter().map(|k| attr(app, i, *k, "WIRENO")).collect() };
    let numbers = |app: &OpenCADStudio| -> Vec<String> {
        let mut v: Vec<String> = app.electrical_snapshot(i).wire_numbers.iter().map(|n| n.text.clone()).collect();
        v.sort();
        v
    };
    assert!(numbers(&app).is_empty());
    assert!(arrow_numbers(&app).iter().all(String::is_empty));
    // Close the setup's open step before counting.
    app.finish_all_pending_history();
    let before = steps(&app, i);

    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    app.finish_all_pending_history();
    let placed = numbers(&app);
    let on_arrows = arrow_numbers(&app);
    assert!(!placed.is_empty());
    assert!(on_arrows.iter().all(|n| !n.is_empty()), "the arrows carry the number: {on_arrows:?}");
    assert_eq!(steps(&app, i), before + 1, "one undo step: {:?}", app.tabs[i].history.undo_stack.step_labels(None));

    app.active_tab = i;
    app.undo_steps(1);
    assert!(numbers(&app).is_empty(), "UNDO takes the wire numbers back");
    assert!(arrow_numbers(&app).iter().all(String::is_empty), "and the arrows' numbers with them");
    assert_eq!(read_arrows(&app.tabs[i].scene.session.document).len(), 2, "the arrows themselves stay");
    assert_eq!(steps(&app, i), before);

    app.redo_steps(1);
    assert_eq!(numbers(&app), placed, "REDO brings the numbers back");
    assert_eq!(arrow_numbers(&app), on_arrows, "and the arrows' numbers");
    assert_eq!(steps(&app, i), before + 1);
}

/// AEWIRE commits its wires as it goes and dots the tees when it ends: the
/// wires and their dots are one undo step.
#[test]
fn aewire_and_its_dots_undo_and_redo_as_one_step() {
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(ladder()));
    let wires = |app: &OpenCADStudio| app.electrical_snapshot(i).schematic.wires.len();
    let dots = |app: &OpenCADStudio| app.electrical_snapshot(i).dots.len();
    // AEDOTTEE dots every tee of the drawing, the ladder's own too: each
    // drawn rung meets both rails, 4 rungs x 2 ends.
    app.electrical(i, Request::DotTees);
    let dots0 = dots(&app);
    assert_eq!(dots0, 8);
    // Run again, it adds nothing.
    app.electrical(i, Request::DotTees);
    assert_eq!(dots(&app), dots0);
    app.finish_all_pending_history();
    let (wires0, before) = (wires(&app), steps(&app, i));

    // A wire from rung 100 down to rung 101: a tee at each end.
    let _ = app.dispatch_command("AEWIRE");
    for (x, y) in [(50.0, 0.0), (50.0, -20.0)] {
        let r = app.tabs[i].active_cmd.as_mut().expect("AEWIRE runs").on_point(glam::DVec3::new(x, y, 0.0));
        let _ = app.apply_cmd_result(r);
    }
    let r = app.tabs[i].active_cmd.as_mut().expect("AEWIRE runs").on_enter();
    let _ = app.apply_cmd_result(r);
    app.finish_all_pending_history();
    let (wires1, dots1) = (wires(&app), dots(&app));
    assert!(wires1 > wires0);
    assert_eq!(dots1, dots0 + 2, "the two new tees, and only those, get a dot");
    assert_eq!(steps(&app, i), before + 1, "one undo step: {:?}", app.tabs[i].history.undo_stack.step_labels(None));

    app.undo_steps(1);
    assert_eq!((wires(&app), dots(&app)), (wires0, dots0), "UNDO takes back the wire and its dots");
    app.redo_steps(1);
    assert_eq!((wires(&app), dots(&app)), (wires1, dots1), "REDO brings both back");
}

// ── A dialog answered while another drawing is shown ─────────────────────

/// Drawing A with AEPROPERTIES's dialog open, drawing B shown with AEWIRE
/// running in it.
fn dialog_in_a_while_b_wires() -> (OpenCADStudio, usize, usize) {
    let (mut app, a) = app();
    app.push_test_document();
    let b = app.tabs.len() - 1;
    app.active_tab = b;
    let _ = app.dispatch_command("AEWIRE");
    assert_eq!(app.tabs[b].active_cmd.as_ref().map(|c| c.name()), Some("AEWIRE"));
    app.active_tab = a;
    let _ = app.dispatch_command("AEPROPERTIES");
    assert_eq!(app.tabs[a].active_cmd.as_ref().map(|c| c.name()), Some("AEPROPERTIES"));
    let owner = app.plugins.plugin_dialog_state.as_ref().and_then(|s| s.tab_id);
    assert_eq!(owner, Some(app.tabs[a].id), "the dialog belongs to A");
    // The dialog stays up as B is brought forward.
    app.active_tab = b;
    (app, a, b)
}

fn command(app: &OpenCADStudio, j: usize) -> Option<&'static str> {
    app.tabs[j].active_cmd.as_ref().map(|c| c.name())
}

#[test]
fn a_dialog_submitted_from_another_tab_answers_its_own_drawing() {
    let (mut app, a, b) = dialog_in_a_while_b_wires();
    let _ = app.on_plugin_dialog_submit();
    assert_eq!(app.active_tab, b, "B stays shown");
    assert_eq!(command(&app, b), Some("AEWIRE"), "B's command keeps running");
    assert_eq!(command(&app, a), None, "A's answered command ended");
    assert!(app.electrical_snapshot(a).settings_insert.is_some(), "A's properties were saved in A");
    assert!(app.electrical_snapshot(b).settings_insert.is_none(), "and not in B");
}

#[test]
fn a_dialog_cancelled_from_another_tab_cancels_only_its_own_command() {
    let (mut app, a, b) = dialog_in_a_while_b_wires();
    let _ = app.on_plugin_dialog_cancel();
    assert_eq!(app.active_tab, b);
    assert_eq!(command(&app, b), Some("AEWIRE"), "B's command keeps running");
    assert_eq!(command(&app, a), None, "A's command was cancelled");
    assert!(app.electrical_snapshot(a).settings_insert.is_none());
    assert!(app.electrical_snapshot(b).settings_insert.is_none());
}

#[test]
fn closing_the_dialogs_drawing_drops_the_dialog() {
    let (mut app, a, _) = dialog_in_a_while_b_wires();
    let b_id = app.tabs[app.active_tab].id;
    app.close_tab_at(a, None, false);
    let b = app.tabs.iter().position(|t| t.id == b_id).unwrap();
    assert_eq!(app.active_tab, b);
    assert!(app.plugins.plugin_dialog_state.is_none(), "the dialog closed with its drawing");
    assert_ne!(app.active_modal, Some(crate::app::ModalKind::PluginDialog));
    assert_eq!(command(&app, b), Some("AEWIRE"), "B's command keeps running");
}

/// A late answer to a dialog whose drawing went away without the close
/// path seeing it is dropped, not handed to the drawing shown.
#[test]
fn an_answer_for_a_closed_drawing_is_dropped() {
    for submit in [true, false] {
        let (mut app, a, _) = dialog_in_a_while_b_wires();
        let b_id = app.tabs[app.active_tab].id;
        app.tabs.remove(a);
        app.active_tab = app.tabs.iter().position(|t| t.id == b_id).unwrap();
        assert!(app.dialog_owner_closed());
        let _ = if submit { app.on_plugin_dialog_submit() } else { app.on_plugin_dialog_cancel() };
        assert!(app.plugins.plugin_dialog_state.is_none());
        let b = app.active_tab;
        assert_eq!(command(&app, b), Some("AEWIRE"), "B's command keeps running");
        assert!(app.electrical_snapshot(b).settings_insert.is_none(), "nothing was applied to B");
    }
}

/// The dialog was dropped with its drawing; a submit or a cancel already
/// on its way arrives after: it answers nothing, and the command of the
/// drawing shown keeps running.
#[test]
fn a_late_answer_after_closing_the_dialogs_drawing_is_ignored() {
    for submit in [true, false] {
        let (mut app, a, _) = dialog_in_a_while_b_wires();
        let b_id = app.tabs[app.active_tab].id;
        app.close_tab_at(a, None, false);
        assert!(app.plugins.plugin_dialog_state.is_none());
        let _ = if submit { app.on_plugin_dialog_submit() } else { app.on_plugin_dialog_cancel() };
        let b = app.tabs.iter().position(|t| t.id == b_id).unwrap();
        assert_eq!(app.active_tab, b);
        assert_eq!(command(&app, b), Some("AEWIRE"), "B's command keeps running (submit: {submit})");
        assert!(app.electrical_snapshot(b).settings_insert.is_none(), "nothing was applied to B");
    }
}

/// Signal dialogs use a different queue from AEPROPERTIES. Reordering tabs
/// while the modal is open must still resolve both its owner and the visible
/// drawing by identity, for submission and cancellation alike.
#[test]
fn a_signal_dialog_after_tab_reordering_only_answers_its_owner() {
    for submit in [true, false] {
        let (mut app, a) = app();
        let a_id = app.tabs[a].id;
        app.push_test_document();
        let b = app.tabs.len() - 1;
        let b_id = app.tabs[b].id;
        assert_ne!(a_id, b_id);
        app.active_tab = b;
        let _ = app.dispatch_command("AEWIRE");
        app.active_tab = a;
        app.signal(a, super::signals::SigRequest::Dialog {
            kind: el::signals::SignalKind::Source,
            at: p(20.0, 0.0),
            side: 4,
        });
        assert_eq!(app.plugins.plugin_dialog_state.as_ref().and_then(|s| s.tab_id), Some(a_id));
        app.tabs.swap(a, b);
        let a = app.tabs.iter().position(|t| t.id == a_id).unwrap();
        let b = app.tabs.iter().position(|t| t.id == b_id).unwrap();
        app.active_tab = b;
        let _ = if submit { app.on_plugin_dialog_submit() } else { app.on_plugin_dialog_cancel() };
        app.finish_all_pending_history();
        assert_eq!(app.tabs[app.active_tab].id, b_id);
        assert_eq!(command(&app, b), Some("AEWIRE"));
        assert_eq!(command(&app, a), None);
        assert_eq!(super::signals::read_arrows(&app.tabs[a].scene.session.document).len(), usize::from(submit));
        assert!(super::signals::read_arrows(&app.tabs[b].scene.session.document).is_empty());
        assert!(app.plugins.plugin_dialog_state.is_none());
    }
}

/// AEWIRENO places a number on every network the engine numbers, a wire not
/// yet connected to any component included (the reports list it), and says
/// why when nothing is placed: no network to number at all is not "every
/// network already has its number".
#[test]
fn wire_numbers_reach_loose_wires_and_say_why_nothing_was_placed() {
    let last = |app: &OpenCADStudio| app.command_line.history.last().map(|e| e.text.clone()).unwrap_or_default();
    let (mut app, i) = app();
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    assert_eq!(last(&app), crate::t!("No wire network to number: draw the wires on a wire layer first.").to_string());
    // Rails and empty rungs take no number either.
    app.electrical(i, Request::InsertLadder(ladder()));
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    assert!(app.electrical_snapshot(i).wire_numbers.is_empty());
    assert_eq!(last(&app), crate::t!("No wire network to number: draw the wires on a wire layer first.").to_string());

    // A wire away from the ladder, connected to nothing.
    let mut l = Line::from_points(v3(p(0.0, 100.0)), v3(p(60.0, 100.0)));
    l.common.layer = "WIRES".into();
    app.el_add(i, vec![EntityType::Line(l)]);
    let snap = app.electrical_snapshot(i);
    let nets = snap.schematic.networks();
    let engine = snap.schematic.wire_numbers(&nets);
    let loose = nets.iter().position(|n| n.pins.is_empty() && snap.schematic.numbered(n)).expect("the loose wire is a numbered network");
    let want = engine[loose].clone().unwrap();
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    let placed: Vec<String> = app.electrical_snapshot(i).wire_numbers.iter().map(|n| n.text.clone()).collect();
    assert_eq!(placed, vec![want], "the loose wire carries the engine's number");
    assert_eq!(last(&app), crate::t!("%{count} wire number(s) placed.", count = 1).to_string());

    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    assert_eq!(app.electrical_snapshot(i).wire_numbers.len(), 1, "new-only numbering adds nothing twice");
    assert_eq!(last(&app), crate::t!("Every wire network already has its number.").to_string());
}

fn wire_at(app: &mut OpenCADStudio, i: usize, a: P2, b: P2) {
    app.electrical_prepare(i);
    let mut wire = Line::from_points(v3(a), v3(b));
    wire.common.layer = "WIRES".into();
    app.el_add(i, vec![EntityType::Line(wire)]);
}

/// Erasing several components of one series run in one request heals the
/// wire across every gap: one continuous network, and UNDO/REDO take the
/// whole erase back and bring it back (audit ELE-AUD-20261210-01).
#[test]
fn erasing_series_components_together_heals_the_whole_wire() {
    let (mut app, i) = app();
    wire_at(&mut app, i, p(0.0, 0.0), p(200.0, 0.0));
    for (x, tag) in [(60.0, "K1"), (140.0, "K2")] {
        app.electrical(i, Request::InsertComponent { symbol: "HCR1".into(), at: p(x, 0.0), values: values("TAG1", tag) });
    }
    let s = app.electrical_snapshot(i);
    assert_eq!((s.schematic.components.len(), s.schematic.wires.len()), (2, 3));
    app.finish_all_pending_history();
    app.electrical(i, Request::EraseComponents(s.schematic.components.iter().map(|c| c.key).collect()));
    app.finish_all_pending_history();
    let s = app.electrical_snapshot(i);
    assert!(s.schematic.components.is_empty());
    assert_eq!(s.schematic.networks().len(), 1, "{:?}", s.schematic.wires);
    for x in [0.0, 60.0, 100.0, 140.0, 145.0, 200.0] {
        assert!(!s.schematic.wires_at(p(x, 0.0)).is_empty(), "wire healed at x={x}: {:?}", s.schematic.wires);
    }
    app.undo_steps(1);
    assert_eq!(app.electrical_snapshot(i).schematic.components.len(), 2);
    app.redo_steps(1);
    let s = app.electrical_snapshot(i);
    assert!(s.schematic.components.is_empty());
    assert_eq!(s.schematic.networks().len(), 1);
}

/// "New wires only" keeps the numbers already on the drawing, pinned or
/// not, and never gives one of them to another network; the audit reports
/// a number repeated on two networks (audit ELE-AUD-20261210-02).
#[test]
fn new_only_numbering_never_reuses_a_number_already_drawn() {
    let (mut app, i) = app();
    wire_at(&mut app, i, p(100.0, 0.0), p(200.0, 0.0));
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    let old = app.electrical_snapshot(i).wire_numbers[0].text.clone();
    wire_at(&mut app, i, p(0.0, 0.0), p(50.0, 0.0));
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    let s = app.electrical_snapshot(i);
    let mut labels: Vec<String> = s.wire_numbers.iter().map(|n| n.text.clone()).collect();
    assert!(labels.contains(&old), "the first number stays: {labels:?}");
    labels.sort();
    labels.dedup();
    assert_eq!(labels.len(), 2, "two networks, two numbers: {:?}", s.wire_numbers);
    // The report lists what the drawing shows.
    let report = el::reports::Report::build(el::reports::ReportKind::WireFromTo, &s.schematic);
    let mut listed: Vec<String> = report.rows.iter().map(|r| r[0].clone()).collect();
    listed.sort();
    assert_eq!(listed, labels);

    // A repeated (non-fixed) number is an audit error.
    let n = s.wire_numbers.iter().find(|n| n.text != old).unwrap().clone();
    app.electrical(i, Request::EditWireNumber { key: n.handle.value(), text: old.clone(), fixed: false });
    let s = app.electrical_snapshot(i);
    let issues = el::audit::run(&s.schematic);
    assert!(issues.iter().any(|x| x.code == "DUP_WIRENO"), "{issues:?}");
}

/// A number the user typed (not pinned) is what the wire From/To report
/// lists, until a renumber-all replaces it (audit ELE-AUD-20261210-03).
#[test]
fn the_wire_report_lists_an_edited_unpinned_number() {
    let (mut app, i) = app();
    wire_at(&mut app, i, p(0.0, 0.0), p(200.0, 0.0));
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    let n = app.electrical_snapshot(i).wire_numbers[0].clone();
    app.electrical(i, Request::EditWireNumber { key: n.handle.value(), text: "USER-77".into(), fixed: false });
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    let s = app.electrical_snapshot(i);
    assert_eq!(s.wire_numbers.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["USER-77"]);
    let report = el::reports::Report::build(el::reports::ReportKind::WireFromTo, &s.schematic);
    assert_eq!(report.rows[0][0], "USER-77", "{}", report.to_csv());

    // Renumbering everything replaces an unpinned number.
    app.electrical(i, Request::WireNumbers { all: true, fixed: false });
    let s = app.electrical_snapshot(i);
    assert_eq!(s.wire_numbers.len(), 1);
    assert_ne!(s.wire_numbers[0].text, "USER-77");
    let report = el::reports::Report::build(el::reports::ReportKind::WireFromTo, &s.schematic);
    assert_eq!(report.rows[0][0], s.wire_numbers[0].text);
}
