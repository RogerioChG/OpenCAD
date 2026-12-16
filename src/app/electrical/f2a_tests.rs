//! Exercícios pelo despacho real e pela fronteira de confirmação do histórico.
use super::*;
use crate::ui::{command_line::CommandLineMsg, messages::HistoryMsg};
use el::settings::LiveMode;

fn feed(app: &mut OpenCADStudio, inputs: &[&str]) {
    for line in inputs {
        let _ = app.update(Message::CommandInput(line.to_string()));
        let _ = app.update(Message::CommandLine(CommandLineMsg::Submit));
    }
    assert!(app.tabs[app.active_tab].active_cmd.is_none(), "{inputs:?}");
}

fn select(app: &mut OpenCADStudio, key: u64) {
    let i = app.active_tab;
    app.tabs[i].scene.session.selection_set.selected = [h(key)].into_iter().collect();
}

fn setup(mode: LiveMode) -> (OpenCADStudio, usize) {
    let mut app = OpenCADStudio::new_for_test();
    let _ = app.automation_op(r#"{"op":"new"}"#);
    let i = app.active_tab;
    app.electrical(
        i,
        Request::Settings(el::settings::Settings {
            live_mode: mode,
            ..Default::default()
        }),
    );
    app.finish_all_pending_history();
    app.tabs[i].scene.selection.borrow_mut().view.vp_size = (1600., 900.);
    app.tabs[i].scene.view_state.camera.borrow_mut().fit_to_bounds_f64(
        glam::DVec3::new(-10., -70., 0.),
        glam::DVec3::new(120., 60., 0.),
        1600. / 900.,
    );
    (app, i)
}

fn wire(app: &mut OpenCADStudio, i: usize, a: P2, b: P2) -> u64 {
    app.el_undo(i, "LINE");
    let mut line = Line::from_points(v3(a), v3(b));
    line.common.layer = "WIRES".into();
    let key = app.el_add(i, vec![EntityType::Line(line)])[0].value();
    app.finish_all_pending_history();
    key
}

/// AEWIRENO "somente novos": inicia a numeração da folha. F2-13: sem ele,
/// a edição ao vivo não numera nenhuma rede.
fn start_numbering(app: &mut OpenCADStudio, i: usize) {
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    app.finish_all_pending_history();
}

#[test]
fn f2a_move_stretch_copy_erase_undo_redo() {
    let (mut a, i) = setup(LiveMode::Online);
    let key = wire(&mut a, i, p(0., 0.), p(40., 0.));
    start_numbering(&mut a, i);
    let before = a.electrical_snapshot(i).wire_numbers[0].clone();
    select(&mut a, key);
    feed(&mut a, &["MOVE", "0,0", "0,10"]);
    let after = a.electrical_snapshot(i).wire_numbers[0].clone();
    assert_eq!(after.at, p(20., 10.));
    assert_eq!(after.handle, before.handle);
    let _ = a.update(Message::History(HistoryMsg::Undo));
    let undo = a.electrical_snapshot(i);
    assert_eq!(undo.schematic.wires[0].a, p(0., 0.));
    assert_eq!(undo.wire_numbers[0].at, before.at);
    let _ = a.update(Message::History(HistoryMsg::Redo));
    assert_eq!(a.electrical_snapshot(i).wire_numbers[0].at, after.at);
    a.tabs[i].scene.session.selection_set.selected.clear();
    feed(
        &mut a,
        &["STRETCH", "CP", "35,5", "45,5", "45,15", "35,15", "", "", "0,0", "20,0"],
    );
    assert_eq!(a.electrical_snapshot(i).wire_numbers[0].at, p(30., 10.));
    select(&mut a, key);
    feed(&mut a, &["COPY", "0,0", "0,30", ""]);
    let snap = a.electrical_snapshot(i);
    assert_eq!(snap.wire_numbers.len(), 2);
    assert_ne!(snap.wire_numbers[0].text, snap.wire_numbers[1].text);
    select(&mut a, key);
    feed(&mut a, &["ERASE"]);
    let snap = a.electrical_snapshot(i);
    assert_eq!(snap.wire_numbers.len(), 1);
    assert_eq!(snap.wire_numbers[0].at, p(30., 40.));
}

#[test]
fn f2a_merge_split_tees_fixed_and_untouched() {
    let (mut a, i) = setup(LiveMode::Online);
    wire(&mut a, i, p(0., 0.), p(40., 0.));
    wire(&mut a, i, p(20., 20.), p(40., 20.));
    wire(&mut a, i, p(0., 60.), p(40., 60.));
    start_numbering(&mut a, i);
    let snap = a.electrical_snapshot(i);
    let untouched = snap.wire_numbers[2].clone();
    a.electrical(
        i,
        Request::EditWireNumber {
            key: snap.wire_numbers[1].handle.value(),
            text: "P42".into(),
            fixed: true,
        },
    );
    a.finish_all_pending_history();
    let bridge = wire(&mut a, i, p(20., 20.), p(20., 0.));
    let joined = a.electrical_snapshot(i);
    assert_eq!(joined.dots.len(), 1);
    assert_eq!(joined.wire_numbers.len(), 2);
    assert!(joined.wire_numbers.iter().any(|m| m.fixed && m.text == "P42"));
    select(&mut a, bridge);
    feed(&mut a, &["ERASE"]);
    let split = a.electrical_snapshot(i);
    assert!(split.dots.is_empty());
    assert_eq!(split.wire_numbers.len(), 3);
    assert!(split
        .wire_numbers
        .iter()
        .any(|m| m.handle == untouched.handle && m.text == untouched.text));
    assert!(split.wire_numbers.iter().any(|m| m.fixed && m.text == "P42"));
}

#[test]
fn f2a_rotation_mirror_and_label_follow_the_wire() {
    let (mut a, i) = setup(LiveMode::Online);
    let key = wire(&mut a, i, p(0., 0.), p(40., 0.));
    start_numbering(&mut a, i);
    let labels = drawing::wire_label_entities(p(10., 0.), p(25., 8.), "WIRES", 2.5);
    a.el_add(i, labels);
    select(&mut a, key);
    feed(&mut a, &["ROTATE", "0,0", "90"]);
    let snap = a.electrical_snapshot(i);
    assert!(snap.wire_numbers[0].at.approx(p(0., 20.), 0.001));
    assert!(snap.wire_labels[0].tip.approx(p(0., 10.), 0.001));
    select(&mut a, key);
    feed(&mut a, &["MIRROR", "10,0", "10,10", ""]);
    let snap = a.electrical_snapshot(i);
    assert_eq!(snap.wire_numbers.len(), 2);
    assert!(snap.wire_numbers.iter().any(|n| n.at.approx(p(20., 20.), 0.001)));
}

#[test]
fn f2a_online_offline_off() {
    for mode in [LiveMode::Online, LiveMode::Offline, LiveMode::Off] {
        let (mut a, i) = setup(mode);
        // F2-13: a primeira rede só ganha número pelo AEWIRENO.
        wire(&mut a, i, p(0., 0.), p(40., 0.));
        assert!(a.electrical_snapshot(i).wire_numbers.is_empty(), "{mode:?}");
        start_numbering(&mut a, i);
        assert_eq!(a.electrical_snapshot(i).wire_numbers.len(), 1);
        wire(&mut a, i, p(0., 30.), p(40., 30.));
        assert_eq!(
            a.electrical_snapshot(i).wire_numbers.len(),
            1 + usize::from(mode == LiveMode::Online)
        );
        assert_eq!(a.tabs[i].electrical.pending_live.is_some(), mode == LiveMode::Offline);
        feed(&mut a, &["AELIVEUPDATE"]);
        assert_eq!(
            a.electrical_snapshot(i).wire_numbers.len(),
            1 + usize::from(mode != LiveMode::Off)
        );
        assert!(a.tabs[i].electrical.pending_live.is_none());
    }
}

#[test]
fn f2a_component_move_stretch_copy_erase_and_attributes() {
    let (mut a, i) = setup(LiveMode::Online);
    a.electrical(
        i,
        Request::InsertLadder(el::ladder::Ladder {
            origin: p(0., 0.),
            width: 200.,
            spacing: 20.,
            rungs: 6,
            first_ref: 100,
            increment: 1,
            show_refs: true,
            draw_rungs: false,
            phases: 1,
        }),
    );
    for (sym, tag, y) in [("HCR1", "TAG1", 0.), ("HCR21", "TAG2", -20.)] {
        a.electrical(
            i,
            Request::InsertComponent {
                symbol: sym.into(),
                at: p(60., y),
                values: vec![(tag.into(), "K100".into())],
            },
        );
    }
    a.finish_all_pending_history();
    let s = a.electrical_snapshot(i).schematic;
    let (parent, kid) = (s.components[0].key, s.components[1].key);
    let attr = |a: &OpenCADStudio, key, name: &str| {
        a.el_insert(i, key)
            .unwrap()
            .attributes
            .iter()
            .find(|t| t.tag == name)
            .map(|t| t.value.clone())
            .unwrap_or_default()
    };
    select(&mut a, kid);
    feed(&mut a, &["MOVE", "0,0", "0,-20"]);
    assert_eq!(attr(&a, parent, "XREFNO"), "102");
    a.tabs[i].scene.session.selection_set.selected.clear();
    feed(
        &mut a,
        &[
            "STRETCH", "CP", "40,-15", "85,-15", "85,15", "40,15", "", "", "0,0", "0,-20",
        ],
    );
    assert_eq!(attr(&a, kid, "XREF"), "101");
    select(&mut a, parent);
    feed(&mut a, &["COPY", "0,0", "0,-40", ""]);
    let s = a.electrical_snapshot(i).schematic;
    assert_eq!(s.components.len(), 3);
    assert_ne!(s.components[0].tag, s.components[2].tag);
    let mut child = a.el_insert(i, kid).unwrap();
    drawing::set_attributes(&mut child, &[("TAG2", s.components[2].tag.clone())]);
    a.el_undo(i, "ATTEDIT");
    a.el_update(i, EntityType::Insert(child));
    a.finish_all_pending_history();
    assert_eq!(attr(&a, parent, "XREFNO"), "");
    assert_eq!(attr(&a, kid, "XREF"), "103");
    select(&mut a, kid);
    feed(&mut a, &["ERASE"]);
    assert_eq!(attr(&a, s.components[2].key, "XREFNO"), "");
}

#[test]
fn f2a_perf_2000() {
    for (numbered, connected) in [(false, false), (true, false), (false, true)] {
        measure_2000(numbered, connected);
    }
}

fn measure_2000(numbered: bool, connected: bool) {
    let (mut a, i) = setup(LiveMode::Online);
    let lines = (0..2000)
        .map(|n| {
            let (x, y) = if connected {
                (n as f64 * 20., 0.)
            } else {
                ((n % 50) as f64 * 30., (n / 50) as f64 * 20.)
            };
            let mut l = Line::from_points(v3(p(x, y)), v3(p(x + 20., y)));
            l.common.layer = "WIRES".into();
            EntityType::Line(l)
        })
        .collect();
    let key = a.el_add(i, lines)[500];
    let snap = a.electrical_snapshot(i);
    assert_eq!(snap.networks().len(), if connected { 1 } else { 2000 });
    if numbered {
        let mut labels = vec![];
        for (n, w) in snap.schematic.wires.iter().enumerate() {
            let at = w.a.add(w.b).scale(0.5);
            labels.push(EntityType::Insert(drawing::make_insert(
                &a.tabs[i].scene.session.document,
                drawing::WIRENO_H,
                at,
                1.,
                "WIRENO",
                &HashMap::from([("WIRENO".into(), (n + 1).to_string())]),
            )));
        }
        a.el_add(i, labels);
    }
    let mut ms = vec![];
    for step in 0..21 {
        let start = std::time::Instant::now();
        let Some(EntityType::Line(mut line)) = a.tabs[i].scene.session.document.get_entity(key).cloned() else {
            panic!()
        };
        let shift = if step % 2 == 0 { 1. } else { -1. };
        if connected {
            // Alterna entre dividir e unir a cadeia de 2.000 segmentos.
            line.end.y += shift;
        } else {
            line.end.x += shift;
        }
        a.el_undo(i, "STRETCH");
        a.el_update(i, EntityType::Line(line));
        a.finish_all_pending_history();
        ms.push(start.elapsed().as_secs_f64() * 1000.);
    }
    let first = ms.remove(0);
    ms.sort_by(f64::total_cmp);
    eprintln!(
        "F2A_PERF 2000 numerados={numbered} conectados={connected} debug={} primeira={first:.2} mediana={:.2} p95={:.2} max={:.2} ms",
        cfg!(debug_assertions),
        ms[9],
        ms[18],
        ms[19]
    );
    assert_eq!(
        a.electrical_snapshot(i).wire_numbers.len(),
        // F2-13: sem números, a folha nunca teve a numeração iniciada.
        if numbered { 2000 } else { 0 }
    );
}

#[test]
fn f2a_signal_source_type_and_number() {
    use el::signals::SignalKind::*;
    let (mut a, i) = setup(LiveMode::Online);
    let mut s = a.electrical_snapshot(i).schematic.settings;
    let layer = s.add_wire_type("AZUL", "1.5", true).unwrap();
    a.electrical(i, Request::WireTypes(s));
    a.finish_all_pending_history();
    let key = wire(&mut a, i, p(0., 0.), p(40., 0.));
    wire(&mut a, i, p(0., 30.), p(40., 30.));
    start_numbering(&mut a, i);
    for (kind, at, side) in [(Source, p(40., 0.), 4), (Destination, p(0., 30.), 1)] {
        a.signal(
            i,
            signals::SigRequest::Insert {
                kind,
                at,
                side,
                code: "S01".into(),
                desc: String::new(),
            },
        );
        a.finish_all_pending_history();
    }
    a.electrical(
        i,
        Request::ConvertWireType {
            keys: vec![key],
            layer: layer.clone(),
        },
    );
    a.finish_all_pending_history();
    let snap = a.electrical_snapshot(i);
    assert!(snap.schematic.wires.iter().all(|w| w.layer == layer));
    assert_eq!(snap.arrows.len(), 2);
    assert!(!snap.arrows[0].wireno.is_empty());
    assert_eq!(snap.arrows[0].wireno, snap.arrows[1].wireno);
    assert!(snap.arrows.iter().all(|a| !a.xref.is_empty()));
}

#[test]
fn f2a_unnumbered_layer_and_fixed_copy() {
    let (mut a, i) = setup(LiveMode::Online);
    let mut s = a.electrical_snapshot(i).schematic.settings;
    let layer = s.add_wire_type("AZUL", "1.5", false).unwrap();
    a.electrical(i, Request::WireTypes(s));
    a.finish_all_pending_history();
    a.el_undo(i, "LINE");
    let mut line = Line::from_points(v3(p(0., 0.)), v3(p(40., 0.)));
    line.common.layer = layer;
    a.el_add(i, vec![EntityType::Line(line)]);
    a.finish_all_pending_history();
    assert!(a.electrical_snapshot(i).wire_numbers.is_empty());
    wire(&mut a, i, p(40., 0.), p(50., 0.));
    assert!(a.electrical_snapshot(i).wire_numbers.is_empty(), "F2-13: sem AEWIRENO");
    start_numbering(&mut a, i);
    assert_eq!(a.electrical_snapshot(i).wire_numbers.len(), 1);
    a.electrical(
        i,
        Request::InsertComponent {
            symbol: "HCR1".into(),
            at: p(80., 20.),
            values: vec![("TAG1".into(), "K88".into())],
        },
    );
    let key = a.electrical_snapshot(i).schematic.components[0].key;
    a.electrical(i, Request::FixTag(key));
    a.finish_all_pending_history();
    select(&mut a, key);
    feed(&mut a, &["COPY", "0,0", "0,30", ""]);
    let snap = a.electrical_snapshot(i);
    assert_eq!(snap.schematic.components.len(), 2);
    assert!(snap
        .schematic
        .components
        .iter()
        .all(|c| c.tag == "K88" && snap.fixed_tags[&c.key]));
    assert!(el::audit::run(&snap.schematic).iter().any(|e| e.code == "DUP_TAG"));
}

#[test]
fn f2ad_plain_dwg_wires_line_and_copy_have_no_side_effects() {
    let mut a = OpenCADStudio::new_for_test();
    let _ = a.automation_op(r#"{"op":"new"}"#);
    let i = a.active_tab;
    let doc = &mut a.tabs[i].scene.session.document;
    doc.layers.add(document::tables::Layer::new("WIRES")).unwrap();
    doc.header.current_layer_name = "WIRES".into();
    let bytes = ocs_save::serialize_document(doc, "dwg").unwrap();
    let doc = crate::io::load_bytes("plain.dwg", bytes).unwrap();
    let baseline = (doc.layers.iter().count(), doc.block_records.iter().count());
    a.tabs[i].scene.session.document = doc;
    a.set_current_layer_name(i, "WIRES").unwrap();
    feed(&mut a, &["LINE", "0,0", "40,0", ""]);
    let key = a.tabs[i]
        .scene
        .session
        .document
        .entities()
        .next()
        .unwrap()
        .common()
        .handle
        .value();
    select(&mut a, key);
    feed(&mut a, &["COPY", "0,0", "0,10", ""]);
    let doc = &a.tabs[i].scene.session.document;
    assert!(drawing::settings(doc).is_none());
    assert_eq!((doc.layers.iter().count(), doc.block_records.iter().count()), baseline);
    assert_eq!(doc.entities().count(), 2);
    assert!(doc
        .entities()
        .all(|e| matches!(e, EntityType::Line(l) if l.common.layer == "WIRES") && drawing::record_of(e).is_none()));
}

#[test]
fn f2ad_generic_component_edits_leave_the_gap_and_intact_wire() {
    let (mut a, i) = setup(LiveMode::Online);
    for y in [0., 20.] {
        wire(&mut a, i, p(0., y), p(90., y));
    }
    a.electrical(
        i,
        Request::InsertComponent {
            symbol: "HCR21".into(),
            at: p(45., 0.),
            values: vec![("TAG2".into(), "K7".into())],
        },
    );
    a.finish_all_pending_history();
    let key = a.electrical_snapshot(i).schematic.components[0].key;
    let geometry = |a: &OpenCADStudio| {
        a.electrical_snapshot(i)
            .schematic
            .wires
            .iter()
            .map(|w| (w.key, w.a, w.b))
            .collect::<Vec<_>>()
    };
    let before = geometry(&a);
    assert_eq!(before.len(), 3);
    for cmd in [&["COPY", "0,0", "0,20", ""][..], &["MOVE", "0,0", "0,20"], &["ERASE"]] {
        select(&mut a, key);
        feed(&mut a, cmd);
        assert_eq!(geometry(&a), before, "{cmd:?}");
        a.undo_steps(1);
    }
}

#[test]
fn f2ad_external_tag_only_matches_reader_and_observer() {
    let (mut a, i) = setup(LiveMode::Online);
    let mut ins = Insert::new("EXTERNO", Vector3::ZERO);
    drawing::set_attributes(&mut ins, &[("TAG1", "K1".into())]);
    let e = EntityType::Insert(ins);
    assert!(live::is_electrical(&e));
    let key = a.tabs[i].scene.add_entities(vec![e])[0].value();
    assert_eq!(a.electrical_snapshot(i).schematic.components[0].key, key);
    let before = live::hits();
    select(&mut a, key);
    feed(&mut a, &["MOVE", "0,0", "10,10"]);
    assert_eq!(live::hits(), before + 1);
    assert_eq!(a.electrical_snapshot(i).schematic.components[0].at, p(10., 10.));
}

#[test]
fn f2ad_number_survives_growth_shrink_merge_and_split() {
    let (mut a, i) = setup(LiveMode::Online);
    let set = |a: &mut OpenCADStudio, n: usize, text: &str| {
        let key = a.electrical_snapshot(i).wire_numbers[n].handle.value();
        a.electrical(
            i,
            Request::EditWireNumber {
                key,
                text: text.into(),
                fixed: false,
            },
        );
        a.finish_all_pending_history();
    };
    wire(&mut a, i, p(0., 0.), p(40., 0.));
    start_numbering(&mut a, i);
    set(&mut a, 0, "4");
    let extra = wire(&mut a, i, p(40., 0.), p(50., 0.));
    assert_eq!(a.electrical_snapshot(i).wire_numbers[0].text, "4");
    select(&mut a, extra);
    feed(&mut a, &["ERASE"]);
    assert_eq!(a.electrical_snapshot(i).wire_numbers[0].text, "4");
    wire(&mut a, i, p(50., 0.), p(70., 0.));
    set(&mut a, 1, "R9");
    let bridge = wire(&mut a, i, p(40., 0.), p(50., 0.));
    let merged = a.electrical_snapshot(i);
    assert_eq!(merged.wire_numbers.len(), 1);
    assert_eq!(merged.wire_numbers[0].text, "4");
    select(&mut a, bridge);
    feed(&mut a, &["ERASE"]);
    let split = a.electrical_snapshot(i);
    assert_eq!(split.wire_numbers.len(), 2);
    assert!(split.wire_numbers.iter().any(|m| m.at == p(20., 0.) && m.text == "4"));
    assert!(split.wire_numbers.iter().any(|m| m.at == p(60., 0.) && m.text != "4"));
}

fn live_pair(mode: el::reference::Mode) -> (OpenCADStudio, usize, u64, u64) {
    let (mut a, i) = setup(LiveMode::Online);
    let mut settings = a.electrical_snapshot(i).schematic.settings;
    settings.grid.mode = mode;
    settings.grid.horizontal = "C".into();
    settings.grid.vertical = "01".into();
    settings.grid.delimiter = "/".into();
    settings.wire_layers.push("XREF".into());
    settings.combined_iec = true;
    settings.installation = "V".into();
    settings.location = "Q".into();
    a.electrical(i, Request::Settings(settings));
    for (sym, tag, at) in [("HCR1", "TAG1", p(10., -5.)), ("HCR21", "TAG2", p(100., -45.))] {
        a.electrical(
            i,
            Request::InsertComponent {
                symbol: sym.into(),
                at,
                values: vec![
                    (tag.into(), "K7".into()),
                    ("INST".into(), "U".into()),
                    ("LOC".into(), "P".into()),
                ],
            },
        );
    }
    a.finish_all_pending_history();
    let s = a.electrical_snapshot(i).schematic;
    assert_eq!(s.components[0].tag, "=U+P-K7");
    (a, i, s.components[0].key, s.components[1].key)
}

fn check_live_move(mode: el::reference::Mode, before: &str, after: &str) {
    let (mut a, i, parent, child) = live_pair(mode);
    let xref = |a: &OpenCADStudio| {
        a.el_insert(i, child)
            .unwrap()
            .attributes
            .into_iter()
            .find(|att| att.tag == "XREF")
            .unwrap()
            .value
    };
    assert_eq!(xref(&a), before);
    let steps = a.tabs[i].history.undo_stack.step_labels(None).len();
    select(&mut a, parent);
    feed(&mut a, &["MOVE", "0,0", "40,-30"]);
    assert_eq!(xref(&a), after);
    assert_eq!(a.tabs[i].history.undo_stack.step_labels(None).len(), steps + 1);
    let last_output = |a: &OpenCADStudio| a.command_line.history.last().map(|e| e.text.clone()).unwrap_or_default();
    a.undo_steps(1);
    assert_eq!(xref(&a), before);
    assert_eq!(a.el_insert(i, parent).unwrap().insert_point, v3(p(10., -5.)));
    let undo_msg = last_output(&a);
    a.redo_steps(1);
    assert_eq!(xref(&a), after);
    assert_eq!(a.el_insert(i, parent).unwrap().insert_point, v3(p(50., -35.)));
    // F2-16: o REDO mostra o mesmo comando do UNDO (o passo do usuário), não a
    // atualização ao vivo que entrou no mesmo passo.
    let redo_msg = last_output(&a);
    assert!(undo_msg.ends_with("MOVE"), "{undo_msg}");
    assert!(redo_msg.ends_with("MOVE"), "{redo_msg}");
}

#[test]
fn f2ad_move_parent_xy() {
    check_live_move(el::reference::Mode::XY, "=U+P-K7 C/01", "=U+P-K7 D/02");
}

#[test]
fn f2ad_move_parent_x_zones() {
    check_live_move(el::reference::Mode::X, "=U+P-K7 C", "=U+P-K7 D");
}

#[test]
fn f2ad_copy_iec_uses_component_codes_and_grid() {
    let (mut a, i, parent, child) = live_pair(el::reference::Mode::XY);
    a.tabs[i].scene.session.selection_set.selected = [h(parent), h(child)].into_iter().collect();
    feed(&mut a, &["COPY", "0,0", "40,-30", ""]);
    let s = a.electrical_snapshot(i).schematic;
    assert_eq!(s.components.len(), 4);
    for c in s.components.iter().filter(|c| c.key != parent && c.key != child) {
        let ins = a.el_insert(i, c.key).unwrap();
        assert!(ins
            .attributes
            .iter()
            .any(|att| matches!(att.tag.as_str(), "TAG1" | "TAG2") && att.value == "=U+P-KD/02"));
    }
    a.undo_steps(1);
    assert_eq!(a.electrical_snapshot(i).schematic.components.len(), 2);
}

#[test]
fn f2ad_graphics_on_wire_layer_never_trigger_live_updates() {
    use graphics::Action::*;
    let (mut a, i, parent, child) = live_pair(el::reference::Mode::X);
    let before = live::hits();
    for action in [
        Symbol(parent),
        Link(parent, child),
        Arrow {
            key: parent,
            tip: p(70., 0.),
            from: true,
        },
        Arrow {
            key: child,
            tip: p(70., 0.),
            from: false,
        },
    ] {
        a.electrical(i, Request::Graphics(action));
        a.finish_all_pending_history();
    }
    let key = a.tabs[i]
        .scene
        .session
        .document
        .entities()
        .find(|e| drawing::record_of(e).is_some_and(|r| r.kind == "AELINK"))
        .unwrap()
        .common()
        .handle
        .value();
    select(&mut a, key);
    feed(&mut a, &["COPY", "0,0", "10,0", ""]);
    let snap = a.electrical_snapshot(i);
    assert!(snap.schematic.wires.is_empty() && snap.networks().is_empty() && snap.wire_numbers.is_empty());
    assert_eq!(live::hits(), before);
}

#[test]
fn f2a_perf_2000_move_50_components() {
    let (mut a, i) = setup(LiveMode::Online);
    for n in 0..50 {
        a.electrical(
            i,
            Request::InsertComponent {
                symbol: "HCR1".into(),
                at: p(n as f64 * 30. + 10., -20.),
                values: vec![("TAG1".into(), format!("K{n}"))],
            },
        );
    }
    a.finish_all_pending_history();
    let lines = (0..2000)
        .map(|n| {
            let x = (n % 50) as f64 * 30.;
            let y = (n / 50) as f64 * 20.;
            let mut l = Line::from_points(v3(p(x, y)), v3(p(x + 20., y)));
            l.common.layer = "WIRES".into();
            EntityType::Line(l)
        })
        .collect();
    a.el_add(i, lines);
    let snap = a.electrical_snapshot(i);
    assert_eq!(snap.networks().len(), 2000);
    assert_eq!(snap.schematic.components.len(), 50);
    let mut ms = vec![];
    for step in 0..11 {
        let shift = if step % 2 == 0 { 20. } else { -20. };
        let before = drawing::reads();
        let start = std::time::Instant::now();
        a.el_undo(i, "MOVE");
        for c in &snap.schematic.components {
            let mut ins = a.el_insert(i, c.key).unwrap();
            ins.insert_point.y += shift;
            for att in &mut ins.attributes {
                att.insertion_point.y += shift;
                att.alignment_point.y += shift;
            }
            a.el_update(i, EntityType::Insert(ins));
        }
        a.finish_all_pending_history();
        ms.push(start.elapsed().as_secs_f64() * 1000.);
        assert!(drawing::reads() - before <= 4);
    }
    ms.sort_by(f64::total_cmp);
    eprintln!(
        "F2A_PERF 2000 fios e 50 componentes mediana={:.2} max={:.2} ms",
        ms[5], ms[10]
    );
    let after = a.electrical_snapshot(i);
    assert_eq!(after.schematic.wires.len(), 2000);
    assert!(after.schematic.components.iter().all(|c| c.at.y == 0.));
}

#[test]
fn f2ad_batch_move_labels_and_size_marks() {
    let (mut a, i) = setup(LiveMode::Online);
    let mut selected = vec![];
    for n in 0..12 {
        let y = n as f64 * 30.;
        let key = wire(&mut a, i, p(0., y), p(40., y));
        selected.push(h(key));
        a.el_add(i, drawing::wire_label_entities(p(10., y), p(20., y + 5.), "WIRES", 2.5));
        a.el_add(i, drawing::wire_size_mark_entities(p(30., y), "1", 2.5));
    }
    a.tabs[i].scene.session.selection_set.selected = selected.into_iter().collect();
    feed(&mut a, &["MOVE", "0,0", "0,3"]);
    let snap = a.electrical_snapshot(i);
    assert_eq!((snap.wire_labels.len(), snap.wire_size_marks.len()), (12, 12));
    for label in snap.wire_labels.iter().chain(&snap.wire_size_marks) {
        assert!((label.tip.y % 30. - 3.).abs() < 0.001);
    }
}

#[test]
fn f2ad_offline_wire_move_updates_grid_once_and_preserves_fixed_number() {
    let (mut a, i) = setup(LiveMode::Online);
    let mut settings = a.electrical_snapshot(i).schematic.settings;
    settings.grid.mode = el::reference::Mode::XY;
    a.electrical(i, Request::Settings(settings.clone()));
    a.finish_all_pending_history();
    let key = wire(&mut a, i, p(5., -5.), p(25., -5.));
    start_numbering(&mut a, i);
    settings.live_mode = LiveMode::Offline;
    a.electrical(i, Request::Settings(settings));
    a.finish_all_pending_history();
    select(&mut a, key);
    feed(&mut a, &["MOVE", "0,0", "40,-30"]);
    assert_eq!(a.electrical_snapshot(i).wire_numbers[0].text, "1A");
    feed(&mut a, &["AELIVEUPDATE"]);
    let snap = a.electrical_snapshot(i);
    assert_eq!(snap.wire_numbers[0].text, "2B");
    a.electrical(i, Request::FixWireNumber(snap.wire_numbers[0].handle.value()));
    a.finish_all_pending_history();
    select(&mut a, key);
    feed(&mut a, &["MOVE", "0,0", "40,-30", "AELIVEUPDATE"]);
    let snap = a.electrical_snapshot(i);
    assert_eq!(snap.wire_numbers.len(), 1);
    assert!(snap.wire_numbers[0].fixed);
    assert_eq!(snap.wire_numbers[0].text, "2B");
    assert_eq!(snap.wire_numbers[0].at, p(95., -65.));
}

/// F2-03: com duas origens para o mesmo código, AESYNCWIRETYPE não informa
/// êxito; o resumo diz qual código ficou sem sincronizar e quantas origens há.
#[test]
fn f2a_sync_with_ambiguous_source_reports_what_was_left_out() {
    use el::signals::SignalKind::*;
    let (mut a, i) = setup(LiveMode::Online);
    wire(&mut a, i, p(0., 0.), p(40., 0.));
    wire(&mut a, i, p(0., 30.), p(40., 30.));
    wire(&mut a, i, p(0., -30.), p(40., -30.));
    for (kind, at, side) in [(Source, p(40., 0.), 4), (Destination, p(0., 30.), 1)] {
        a.signal(i, signals::SigRequest::Insert { kind, at, side, code: "M1".into(), desc: String::new() });
        a.finish_all_pending_history();
    }
    let source = a.electrical_snapshot(i).arrows.iter().find(|x| x.kind == Source).unwrap().key;
    select(&mut a, source);
    feed(&mut a, &["COPY", "40,0", "40,-30", ""]);
    a.finish_all_pending_history();
    assert_eq!(a.electrical_snapshot(i).arrows.iter().filter(|x| x.kind == Source).count(), 2);
    let start = a.command_line.history.len();
    a.sync_wire_types(i, true, &[]);
    let lines: Vec<String> = a.command_line.history[start..].iter().map(|e| e.text.clone()).collect();
    assert!(!lines.iter().any(|l| l.ends_with("Wire types synchronized.")), "{lines:?}");
    assert!(lines.iter().any(|l| l.ends_with("M1 was not synchronized: there are 2 sources.")), "{lines:?}");
    assert!(
        lines.last().is_some_and(|l| l.ends_with("Wire types synchronized only in part: 1 signal code(s) left out.")),
        "{lines:?}"
    );
    // Sem ambiguidade, a mensagem de êxito volta.
    let copy = a.electrical_snapshot(i).arrows.iter().filter(|x| x.kind == Source).map(|x| x.key).max().unwrap();
    select(&mut a, copy);
    feed(&mut a, &["ERASE"]);
    let start = a.command_line.history.len();
    a.sync_wire_types(i, true, &[]);
    assert!(a.command_line.history.last().is_some_and(|e| e.text.ends_with("Wire types synchronized.") && !e.text.contains("INVALID")));
    assert!(a.command_line.history.len() > start);
}

/// Item 6 (D5 da simulação): duas escadas 100–105 e 200–205 ligadas por uma
/// seta; revisar a da origem para 300 numera os dois lados pela origem, não
/// pela menor referência (antes os dois viravam 202).
#[test]
fn f2a_signal_source_numbers_both_sides_after_ladder_revision() {
    use el::signals::SignalKind::*;
    let (mut a, i) = setup(LiveMode::Online);
    for (x, first) in [(0., 100), (200., 200)] {
        a.electrical(
            i,
            Request::InsertLadder(el::ladder::Ladder {
                origin: p(x, 0.),
                width: 100.,
                spacing: 20.,
                rungs: 6,
                first_ref: first,
                increment: 1,
                show_refs: true,
                draw_rungs: false,
                phases: 1,
            }),
        );
        a.finish_all_pending_history();
    }
    wire(&mut a, i, p(20., -60.), p(60., -60.));
    wire(&mut a, i, p(220., -40.), p(260., -40.));
    for (kind, at, side) in [(Source, p(60., -60.), 4), (Destination, p(220., -40.), 1)] {
        a.signal(i, signals::SigRequest::Insert { kind, at, side, code: "M1".into(), desc: String::new() });
        a.finish_all_pending_history();
    }
    a.electrical(i, Request::WireNumbers { all: true, fixed: false });
    a.finish_all_pending_history();
    let numbers = |a: &OpenCADStudio| {
        let snap = a.electrical_snapshot(i);
        let mut n: Vec<String> = snap.arrows.iter().map(|x| x.wireno.clone()).collect();
        n.extend(snap.wire_numbers.iter().map(|m| m.text.clone()));
        n
    };
    assert!(numbers(&a).iter().all(|n| n == "103"), "{:?}", numbers(&a));
    let part = a
        .electrical_snapshot(i)
        .schematic
        .wires
        .iter()
        .find(|w| w.rail && w.a.x == 0.)
        .unwrap()
        .key;
    a.electrical(i, Request::Graphics(graphics::Action::Revise { part, first: 300, spacing: 20., rungs: 6 }));
    a.finish_all_pending_history();
    let after = numbers(&a);
    assert!(!after.is_empty() && after.iter().all(|n| n == "303"), "{after:?}");
    // Ao vivo: a origem levada para a linha 301 leva o número dos dois lados.
    let snap = a.electrical_snapshot(i);
    let keys: Vec<u64> = snap
        .schematic
        .wires
        .iter()
        .filter(|w| !w.rail && w.a.y == -60. && w.a.x < 100.)
        .map(|w| w.key)
        .chain(snap.arrows.iter().filter(|x| x.kind == Source).map(|x| x.key))
        .collect();
    assert_eq!(keys.len(), 2);
    a.tabs[i].scene.session.selection_set.selected = keys.iter().map(|k| h(*k)).collect();
    feed(&mut a, &["MOVE", "0,0", "0,40"]);
    a.finish_all_pending_history();
    let moved = numbers(&a);
    assert!(moved.iter().all(|n| n == "301"), "{moved:?}");
    // Renumerar a escada da origem também transmite o número.
    a.electrical(i, Request::Graphics(graphics::Action::Renumber { first: 20, increment: 2 }));
    a.finish_all_pending_history();
    let renumbered = numbers(&a);
    assert!(renumbered.windows(2).all(|w| w[0] == w[1]), "{renumbered:?}");
    assert_ne!(renumbered[0], "202");
}

// ── F2-09: a união ao vivo de duas redes numeradas deixa um só número ────

fn set_number(a: &mut OpenCADStudio, i: usize, at: P2, text: &str, fixed: bool) {
    let key = a
        .electrical_snapshot(i)
        .wire_numbers
        .iter()
        .find(|m| m.at.approx(at, 0.5))
        .unwrap_or_else(|| panic!("sem número em {at:?}"))
        .handle
        .value();
    a.electrical(i, Request::EditWireNumber { key, text: text.into(), fixed });
    a.finish_all_pending_history();
}

fn texts(a: &OpenCADStudio, i: usize) -> Vec<String> {
    let mut v: Vec<String> = a.electrical_snapshot(i).wire_numbers.iter().map(|m| m.text.clone()).collect();
    v.sort();
    v
}

/// Duas redes numeradas, 8 embaixo e 7 em cima, na numeração sequencial.
fn two_numbered(mode: LiveMode) -> (OpenCADStudio, usize) {
    let (mut a, i) = setup(LiveMode::Online);
    a.tabs[i].scene.session.selection_set.selected.clear();
    let mut s = a.electrical_snapshot(i).schematic.settings;
    s.wire_mode = el::settings::WireMode::Sequential;
    a.electrical(i, Request::Settings(s.clone()));
    a.finish_all_pending_history();
    wire(&mut a, i, p(0., 0.), p(40., 0.));
    wire(&mut a, i, p(0., 20.), p(40., 20.));
    start_numbering(&mut a, i);
    set_number(&mut a, i, p(20., 0.), "8", false);
    set_number(&mut a, i, p(20., 20.), "7", false);
    assert_eq!(texts(&a, i), ["7", "8"]);
    if mode != LiveMode::Online {
        s.live_mode = mode;
        a.electrical(i, Request::Settings(s));
        a.finish_all_pending_history();
    }
    (a, i)
}

/// Um fio-ponte desenhado por um comando AE (sem a regra genérica).
fn ae_wire(app: &mut OpenCADStudio, i: usize, a: P2, b: P2) -> u64 {
    app.el_undo(i, "AEWIRE");
    let mut line = Line::from_points(v3(a), v3(b));
    line.common.layer = "WIRES".into();
    let key = app.el_add(i, vec![EntityType::Line(line)])[0].value();
    app.finish_all_pending_history();
    key
}

/// A ponte em T, por LINE ou por um comando AE, deixa só o menor número na
/// ordem da numeração; UNDO e REDO voltam e refazem os dois marcadores
/// junto com a ponte, num passo só.
#[test]
fn f2ad_live_union_keeps_one_number_with_undo_redo() {
    for ae in [false, true] {
        let (mut a, i) = two_numbered(LiveMode::Online);
        let undo = a.tabs[i].history.undo_stack.len();
        if ae {
            ae_wire(&mut a, i, p(10., 20.), p(10., 0.));
        } else {
            wire(&mut a, i, p(10., 20.), p(10., 0.));
        }
        assert_eq!(texts(&a, i), ["7"], "ae={ae}: a rede unida fica com o menor número");
        let _ = a.update(Message::History(HistoryMsg::Undo));
        assert_eq!(a.tabs[i].history.undo_stack.len(), undo, "ae={ae}: um passo só");
        assert_eq!(texts(&a, i), ["7", "8"], "ae={ae}");
        let _ = a.update(Message::History(HistoryMsg::Redo));
        assert_eq!(texts(&a, i), ["7"], "ae={ae}");
    }
}

/// O fixo prevalece; dois fixos diferentes ficam e AEAUDIT aponta o conflito.
#[test]
fn f2ad_live_union_fixed_number_wins_and_two_fixed_are_audited() {
    let (mut a, i) = two_numbered(LiveMode::Online);
    set_number(&mut a, i, p(20., 0.), "8", true);
    wire(&mut a, i, p(10., 20.), p(10., 0.));
    assert_eq!(texts(&a, i), ["8"]);
    let (mut a, i) = two_numbered(LiveMode::Online);
    set_number(&mut a, i, p(20., 0.), "8", true);
    set_number(&mut a, i, p(20., 20.), "7", true);
    wire(&mut a, i, p(10., 20.), p(10., 0.));
    assert_eq!(texts(&a, i), ["7", "8"]);
    let issues = el::audit::run(&a.electrical_snapshot(i).schematic);
    assert!(issues.iter().any(|x| x.code == "MIXED_WIRENO"), "{issues:?}");
}

/// Sem fixo, o número da rede de origem de sinal fica, mesmo maior.
#[test]
fn f2ad_live_union_keeps_the_signal_source_number() {
    use el::signals::SignalKind::*;
    let (mut a, i) = two_numbered(LiveMode::Online);
    a.signal(i, signals::SigRequest::Insert { kind: Source, at: p(40., 0.), side: 4, code: "M1".into(), desc: String::new() });
    a.finish_all_pending_history();
    let arrow = a.electrical_snapshot(i).arrows[0].clone();
    assert_eq!(arrow.wireno, "8", "{arrow:?}");
    wire(&mut a, i, p(10., 20.), p(10., 0.));
    assert_eq!(texts(&a, i), ["8"]);
}

/// AEWIRENO "somente novos" acha a rede unida com dois números (unida com
/// o modo desativado) e a consolida pela mesma regra, num passo de UNDO.
#[test]
fn f2ad_aewireno_new_only_consolidates_a_network_with_two_numbers() {
    let (mut a, i) = two_numbered(LiveMode::Off);
    wire(&mut a, i, p(10., 20.), p(10., 0.));
    assert_eq!(texts(&a, i), ["7", "8"], "desativado: nada muda ao vivo");
    let start = a.command_line.history.len();
    a.electrical(i, Request::WireNumbers { all: false, fixed: false });
    a.finish_all_pending_history();
    assert_eq!(texts(&a, i), ["7"]);
    let lines: Vec<String> = a.command_line.history[start..].iter().map(|e| e.text.clone()).collect();
    assert!(lines.iter().any(|l| l.contains("1 extra wire number(s) removed")), "{lines:?}");
    let _ = a.update(Message::History(HistoryMsg::Undo));
    assert_eq!(texts(&a, i), ["7", "8"]);
    let _ = a.update(Message::History(HistoryMsg::Redo));
    assert_eq!(texts(&a, i), ["7"]);
}

/// Edita um atributo do componente como o painel Propriedades (passo CAD
/// genérico, não AE).
fn edit_attribute(a: &mut OpenCADStudio, i: usize, key: u64, name: &str, value: &str) {
    let mut ins = a.el_insert(i, key).unwrap();
    assert!(drawing::set_attributes(&mut ins, &[(name, value.to_string())]));
    a.el_undo(i, "ATTEDIT");
    a.el_update(i, EntityType::Insert(ins));
    a.finish_all_pending_history();
}

/// F2-13: escada com uma bobina num degrau, sem números. O AELIVEUPDATE e a
/// edição de um atributo não numeram nada (os pontos T podem entrar); depois
/// do AEWIRENO a numeração ao vivo mantém e ajusta as redes numeradas.
#[test]
fn f2ad_live_update_never_numbers_a_sheet_that_was_never_numbered() {
    let (mut a, i) = setup(LiveMode::Online);
    a.electrical(
        i,
        Request::InsertLadder(el::ladder::Ladder {
            origin: p(0., 0.),
            width: 200.,
            spacing: 20.,
            rungs: 4,
            first_ref: 1,
            increment: 1,
            show_refs: true,
            draw_rungs: true,
            phases: 1,
        }),
    );
    a.electrical(
        i,
        Request::InsertComponent { symbol: "HCR1".into(), at: p(60., -20.), values: vec![("TAG1".into(), "K1".into())] },
    );
    a.finish_all_pending_history();
    assert!(a.electrical_snapshot(i).wire_numbers.is_empty());
    feed(&mut a, &["AELIVEUPDATE"]);
    assert!(a.electrical_snapshot(i).wire_numbers.is_empty(), "AELIVEUPDATE não numera");
    let key = a.electrical_snapshot(i).schematic.components[0].key;
    edit_attribute(&mut a, i, key, "DESC1", "Bomba");
    assert!(a.electrical_snapshot(i).wire_numbers.is_empty(), "a edição de atributo não numera");
    start_numbering(&mut a, i);
    let numbered = a.electrical_snapshot(i).wire_numbers.len();
    assert!(numbered > 0);
    feed(&mut a, &["AELIVEUPDATE"]);
    assert_eq!(a.electrical_snapshot(i).wire_numbers.len(), numbered, "a folha numerada continua");
}
