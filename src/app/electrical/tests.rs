//! A guia Elétrica executada sobre um desenho real.

use super::*;
#[path = "reference_tests.rs"]
mod reference_tests;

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

    // Um botão de pressão no degrau 100 e uma bobina nele, depois um contato
    // NA da bobina no degrau 101.
    app.electrical(i, Request::InsertComponent { symbol: "HPB11".into(), at: p(40.0, 0.0), values: values("TAG1", "PB100") });
    app.electrical(i, Request::InsertComponent { symbol: "HCR1".into(), at: p(150.0, 0.0), values: values("TAG1", "CR100") });
    app.electrical(i, Request::InsertComponent { symbol: "HCR21".into(), at: p(60.0, -20.0), values: values("TAG2", "CR100") });
    let snap = app.electrical_snapshot(i);
    assert_eq!(snap.schematic.components.len(), 3, "{:?}", snap.schematic.components);
    // O degrau foi interrompido em torno de cada símbolo: 3 pedaços no degrau 100.
    let on_100 = snap.schematic.wires.iter().filter(|w| !w.rail && w.a.y.abs() < 1e-6).count();
    assert_eq!(on_100, 3, "{:?}", snap.schematic.wires);
    let coil = snap.schematic.components.iter().find(|c| c.tag == "CR100" && c.role == el::symbols::Role::Parent).unwrap();
    assert_eq!(coil.pins.len(), 2);
    // Referências cruzadas: a bobina lista seu contato NA no 101.
    let ins = app.el_insert(i, coil.key).unwrap();
    let xno = ins.attributes.iter().find(|a| a.tag == "XREFNO").map(|a| a.value.clone());
    assert_eq!(xno.as_deref(), Some("101"), "{:?}", ins.attributes.iter().map(|a| (&a.tag, &a.value)).collect::<Vec<_>>());
    let contact = snap.schematic.components.iter().find(|c| c.role == el::symbols::Role::Child).unwrap();
    let ins = app.el_insert(i, contact.key).unwrap();
    assert_eq!(ins.attributes.iter().find(|a| a.tag == "XREF").map(|a| a.value.as_str()), Some("100"));

    // Números de fio em toda rede com um pino de componente.
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    let snap = app.electrical_snapshot(i);
    assert!(snap.wire_numbers.len() >= 2, "{:?}", snap.wire_numbers);
    assert!(snap.wire_numbers.iter().all(|n| !n.text.is_empty()));
    let before = snap.wire_numbers.len();
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    assert_eq!(app.electrical_snapshot(i).wire_numbers.len(), before, "new-only numbering adds nothing twice");

    // Relatórios.
    let snap = app.electrical_snapshot(i);
    let bom = el::reports::Report::build(el::reports::ReportKind::BillOfMaterials, &snap.schematic);
    assert!(!bom.rows.is_empty());
    let from_to = el::reports::Report::build(el::reports::ReportKind::WireFromTo, &snap.schematic);
    assert!(!from_to.rows.is_empty());

    // Apagar o botão de pressão recompõe o degrau.
    let pb = snap.schematic.components.iter().find(|c| c.tag == "PB100").unwrap().key;
    app.electrical(i, Request::EraseComponents(vec![pb]));
    let snap = app.electrical_snapshot(i);
    assert_eq!(snap.schematic.components.len(), 2);
    let on_100 = snap.schematic.wires.iter().filter(|w| !w.rail && w.a.y.abs() < 1e-6).count();
    assert_eq!(on_100, 2, "{:?}", snap.schematic.wires);

    // Desfazer volta passo a passo.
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
    // Salvar de novo atualiza o mesmo bloco.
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
    // IEC é a norma padrão: um relé é da família K.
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

/// Grava um desenho de demonstração em `$AE_DEMO` (executado sob demanda).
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

/// Um componente inserido sobre um fio numerado não deixa número em cima dele,
/// e renumerar todos os fios não deixa nenhum número obsoleto para trás.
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
    // Cada número fica sobre um fio.
    for n in &snap.wire_numbers {
        assert!(snap.schematic.wire_near(n.at, 0.05).is_some(), "{} is off every wire", n.text);
    }
}

// ── Uma fila por documento, um passo de desfazer por comando ─────────────

/// Dois desenhos abertos ao mesmo tempo: o que um comando enfileira roda no
/// desenho em que foi iniciado, qualquer que seja a aba atual quando
/// `_AEAPPLY` roda, e as requisições de cada desenho continuam sendo dele.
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

    // AERUNG roda em A ...
    app.active_tab = a;
    let _ = app.dispatch_command("AERUNG");
    assert_eq!(app.tabs[a].active_cmd.as_ref().map(|c| c.name()), Some("AERUNG"));
    // ... e sua seleção chega enquanto B é o atual, com B tendo enfileirado
    // um degrau próprio.
    app.active_tab = b;
    let r = app.tabs[a].active_cmd.as_mut().unwrap().on_point(glam::DVec3::new(50.0, -20.0, 0.0));
    assert!(matches!(&r, crate::command::CmdResult::Dispatch(c) if c == "_AEAPPLY"));
    let _ = app.el_queue(b).push(Request::AddRung(p(50.0, -240.0)));
    assert_eq!((app.tabs[a].electrical.queue.len(), app.tabs[b].electrical.queue.len()), (1, 1));

    let _ = app.dispatch_command("_AEAPPLY");
    assert_eq!(rungs(&app, a), vec![-20.0], "A's rung is drawn in A");
    assert_eq!(rungs(&app, b), vec![-240.0], "B's rung is drawn in B only");
    assert_eq!((app.tabs[a].electrical.queue.len(), app.tabs[b].electrical.queue.len()), (0, 0));
    // Rodar o despacho de novo não faz nada duas vezes.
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

/// AEWIRENO numera os fios e depois atualiza os números de fio das setas de
/// sinal: um passo de desfazer, que UNDO e REDO desfazem e refazem por
/// inteiro.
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
    // Fecha o passo aberto da preparação antes de contar.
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

/// AEWIRE faz commit dos fios à medida que avança e põe pontos nas derivações
/// em T quando termina: os fios e seus pontos são um passo de desfazer.
#[test]
fn aewire_and_its_dots_undo_and_redo_as_one_step() {
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(ladder()));
    let wires = |app: &OpenCADStudio| app.electrical_snapshot(i).schematic.wires.len();
    let dots = |app: &OpenCADStudio| app.electrical_snapshot(i).dots.len();
    // AEDOTTEE põe ponto em toda derivação em T do desenho, inclusive as da
    // própria escada: cada degrau desenhado encontra os dois trilhos, 4 degraus x 2 pontas.
    app.electrical(i, Request::DotTees);
    let dots0 = dots(&app);
    assert_eq!(dots0, 8);
    // Rodado de novo, não acrescenta nada.
    app.electrical(i, Request::DotTees);
    assert_eq!(dots(&app), dots0);
    app.finish_all_pending_history();
    let (wires0, before) = (wires(&app), steps(&app, i));

    // Um fio do degrau 100 até o degrau 101: uma derivação em T em cada ponta.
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

/// AEWIRE: o primeiro trecho do fio segue o primeiro movimento do cursor.
/// Antes de 14/12/2026 ele saía sempre na horizontal, mesmo com o mouse
/// indo para cima.
#[test]
fn aewire_first_leg_follows_the_cursor() {
    let (mut app, i) = app();
    let wires = |app: &OpenCADStudio| {
        let mut w: Vec<_> = app.electrical_snapshot(i).schematic.wires.iter().map(|w| ((w.a.x, w.a.y), (w.b.x, w.b.y))).collect();
        w.sort_by(|a, b| a.partial_cmp(b).unwrap());
        w
    };
    let wire = |app: &mut OpenCADStudio, pts: &[(f64, f64)], previews: &[(f64, f64)]| {
        let _ = app.dispatch_command("AEWIRE");
        let cmd = app.tabs[i].active_cmd.as_mut().expect("AEWIRE runs");
        let _ = cmd.on_point(glam::DVec3::new(pts[0].0, pts[0].1, 0.0));
        for (x, y) in previews {
            let _ = cmd.on_preview_wires(glam::DVec3::new(*x, *y, 0.0));
        }
        let r = cmd.on_point(glam::DVec3::new(pts[1].0, pts[1].1, 0.0));
        let _ = app.apply_cmd_result(r);
        let r = app.tabs[i].active_cmd.as_mut().expect("AEWIRE runs").on_enter();
        let _ = app.apply_cmd_result(r);
        app.finish_all_pending_history();
    };
    // O mouse sai para cima e depois vai para a direita: vertical, depois horizontal,
    // mesmo com o ponto final mais longe na horizontal.
    wire(&mut app, &[(0.0, 0.0), (60.0, 40.0)], &[(0.0, 3.0), (0.5, 10.0), (60.0, 40.0)]);
    assert_eq!(wires(&app), [((0.0, 0.0), (0.0, 40.0)), ((0.0, 40.0), (60.0, 40.0))]);
    // O mouse sai para a direita: horizontal, depois vertical, como antes.
    wire(&mut app, &[(200.0, 0.0), (240.0, 60.0)], &[(203.0, 0.0), (240.0, 60.0)]);
    assert!(wires(&app).contains(&((200.0, 0.0), (240.0, 0.0))));
    assert!(wires(&app).contains(&((240.0, 0.0), (240.0, 60.0))));
    // Voltar para perto do ponto inicial desfaz a escolha: sai na vertical.
    wire(&mut app, &[(400.0, 0.0), (430.0, 80.0)], &[(405.0, 0.0), (400.5, 0.5), (400.0, 5.0), (430.0, 80.0)]);
    assert!(wires(&app).contains(&((400.0, 0.0), (400.0, 80.0))));
    // Sem movimento do cursor (comando digitado ou automação): vale o eixo dominante.
    wire(&mut app, &[(600.0, 0.0), (610.0, 50.0)], &[]);
    assert!(wires(&app).contains(&((600.0, 0.0), (600.0, 50.0))));
}

// ── Uma caixa de diálogo respondida enquanto outro desenho é exibido ─────

/// Desenho A com a caixa de diálogo do AEPROPERTIES aberta, desenho B
/// exibido com o AEWIRE em execução nele.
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
    // A caixa de diálogo continua aberta quando B é trazido à frente.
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

/// Uma resposta tardia a uma caixa de diálogo cujo desenho sumiu sem que o
/// caminho de fechamento a visse é descartada, não entregue ao desenho exibido.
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

/// A caixa de diálogo foi descartada com seu desenho; um envio ou
/// cancelamento já a caminho chega depois: não responde a nada, e o comando
/// do desenho exibido continua rodando.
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

/// Os diálogos de sinal usam uma fila diferente da do AEPROPERTIES.
/// Reordenar abas com o modal aberto ainda precisa resolver tanto o dono
/// quanto o desenho visível pela identidade, tanto no envio quanto no cancelamento.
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

/// AEWIRENO põe um número em toda rede que o motor numera, incluindo um fio
/// ainda não conectado a nenhum componente (os relatórios o listam), e diz
/// por que quando nada é colocado: não haver rede nenhuma a numerar não é o
/// mesmo que "toda rede já tem seu número".
#[test]
fn wire_numbers_reach_loose_wires_and_say_why_nothing_was_placed() {
    let last = |app: &OpenCADStudio| app.command_line.history.last().map(|e| e.text.clone()).unwrap_or_default();
    let (mut app, i) = app();
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    assert_eq!(last(&app), crate::t!("No wire network to number: draw the wires on a wire layer first.").to_string());
    // Trilhos e degraus vazios também não recebem número.
    app.electrical(i, Request::InsertLadder(ladder()));
    app.electrical(i, Request::WireNumbers { all: false, fixed: false });
    assert!(app.electrical_snapshot(i).wire_numbers.is_empty());
    assert_eq!(last(&app), crate::t!("No wire network to number: draw the wires on a wire layer first.").to_string());

    // Um fio longe da escada, ligado a nada.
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

/// Apagar vários componentes de uma mesma sequência em série numa única
/// requisição recompõe o fio em todos os vãos: uma rede contínua, e
/// UNDO/REDO desfazem e refazem o apagamento inteiro (auditoria ELE-AUD-20261210-01).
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

/// "Só fios novos" mantém os números que já estão no desenho, fixados ou
/// não, e nunca dá um deles a outra rede; a auditoria relata um número
/// repetido em duas redes (auditoria ELE-AUD-20261210-02).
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
    // O relatório lista o que o desenho mostra.
    let report = el::reports::Report::build(el::reports::ReportKind::WireFromTo, &s.schematic);
    let mut listed: Vec<String> = report.rows.iter().map(|r| r[0].clone()).collect();
    listed.sort();
    assert_eq!(listed, labels);

    // Um número repetido (não fixo) é um erro de auditoria.
    let n = s.wire_numbers.iter().find(|n| n.text != old).unwrap().clone();
    app.electrical(i, Request::EditWireNumber { key: n.handle.value(), text: old.clone(), fixed: false });
    let s = app.electrical_snapshot(i);
    let issues = el::audit::run(&s.schematic);
    assert!(issues.iter().any(|x| x.code == "DUP_WIRENO"), "{issues:?}");
}

/// Um número que o usuário digitou (não fixado) é o que o relatório De/Para
/// de fios lista, até que uma renumeração geral o substitua (auditoria ELE-AUD-20261210-03).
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

    // Renumerar tudo substitui um número não fixado.
    app.electrical(i, Request::WireNumbers { all: true, fixed: false });
    let s = app.electrical_snapshot(i);
    assert_eq!(s.wire_numbers.len(), 1);
    assert_ne!(s.wire_numbers[0].text, "USER-77");
    let report = el::reports::Report::build(el::reports::ReportKind::WireFromTo, &s.schematic);
    assert_eq!(report.rows[0][0], s.wire_numbers[0].text);
}

#[path = "f06_bench.rs"]
mod f06_bench;

/// O padrão da caixa "Desenhar degraus" na caixa de diálogo aberta.
fn draw_rungs_default(app: &OpenCADStudio) -> Option<bool> {
    fn find(c: &ocs_plugin_api::dialog::DialogControl) -> Option<bool> {
        use ocs_plugin_api::dialog::DialogControl as C;
        match c {
            C::Checkbox { id, default, .. } if id == "rungs_drawn" => Some(*default),
            C::Fields { controls, .. } | C::Row { controls, .. } | C::Column { controls, .. } => controls.iter().find_map(find),
            _ => None,
        }
    }
    let def = &app.plugins.plugin_dialog_state.as_ref()?.def;
    def.rows.iter().flat_map(|r| r.controls.iter()).find_map(find)
}

/// A2: o AELADDER abre com "Desenhar degraus" marcado e lembra a última
/// escolha da sessão, inclusive a feita nas Propriedades do desenho.
#[test]
fn aeladder_draws_rungs_by_default_and_remembers_the_last_choice() {
    let (mut app, i) = app();
    let _ = app.dispatch_command("AELADDER");
    assert_eq!(draw_rungs_default(&app), Some(true), "checked by default, as in ACADE");
    let _ = app.on_plugin_dialog_cancel();

    // O usuário desmarca e insere uma escada: o próximo AELADDER vem desmarcado.
    app.electrical(i, Request::InsertLadder(el::ladder::Ladder { draw_rungs: false, ..ladder() }));
    let _ = app.dispatch_command("AELADDER");
    assert_eq!(draw_rungs_default(&app), Some(false), "the session remembers the last choice");
    let _ = app.on_plugin_dialog_cancel();

    // Num outro desenho da mesma sessão também.
    app.push_test_document();
    let j = app.tabs.len() - 1;
    app.active_tab = j;
    let _ = app.dispatch_command("AELADDER");
    assert_eq!(draw_rungs_default(&app), Some(false));
    let _ = app.on_plugin_dialog_cancel();

    // Marcar nas Propriedades do desenho também é uma escolha.
    let s = el::settings::Settings { draw_rungs: true, ..app.electrical_snapshot(j).schematic.settings };
    app.electrical(j, Request::Settings(el::settings::Settings { draw_rungs: false, ..s.clone() }));
    app.electrical(j, Request::Settings(s));
    let _ = app.dispatch_command("AELADDER");
    assert_eq!(draw_rungs_default(&app), Some(true));
}

/// A12: na tela e no CSV, a bobina mostra as referências dos seus contatos
/// (XREFNO/XREFNC) e o contato a da bobina; o CSV sai em UTF-8 com BOM.
#[test]
fn the_component_report_shows_the_coils_cross_references_and_the_csv_keeps_accents() {
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(ladder()));
    let coil = vec![("TAG1".into(), "K1".into()), ("DESC1".into(), "Relé de ação".into())];
    app.electrical(i, Request::InsertComponent { symbol: "HCR1".into(), at: p(150.0, 0.0), values: coil });
    app.electrical(i, Request::InsertComponent { symbol: "HCR21".into(), at: p(60.0, -20.0), values: values("TAG2", "K1") });
    app.electrical(i, Request::InsertComponent { symbol: "HCR22".into(), at: p(60.0, -40.0), values: values("TAG2", "K1") });
    let snap = app.electrical_snapshot(i);
    let report = el::reports::Report::build(el::reports::ReportKind::Component, &snap.schematic);
    let xref = |role: &str| report.rows.iter().filter(|r| r[2] == role).map(|r| r[9].clone()).collect::<Vec<_>>();
    assert_eq!(xref("Parent"), vec!["101 102".to_string()], "NO refs, then NC refs: {}", report.to_csv());
    assert_eq!(xref("Child"), vec!["100".to_string(), "100".to_string()]);

    let dir = std::env::temp_dir().join(format!("ocs-a12-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("componentes.csv");
    app.electrical(i, Request::Report { kind: el::reports::ReportKind::Component, csv: Some(path.to_string_lossy().into_owned()) });
    let bytes = std::fs::read(&path).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(bytes.starts_with(b"\xEF\xBB\xBFTAG,SYMBOL,"), "UTF-8 BOM for spreadsheets");
    let text = String::from_utf8(bytes).expect("UTF-8");
    assert!(text.contains("K1,HCR1,Parent,100,Relé de ação,"), "{text}");
    assert!(text.contains(",101 102\r\n"), "{text}");
}

/// Bug 1 da revalidação de 12/12: escada sem degraus desenhados, clique perto
/// do trilho esquerdo na altura do degrau 103, com o OSNAP ligado (Ponto
/// médio, como no OSMODE 63 das configurações). O encaixe a objetos tomava o
/// ponto médio do trilho, que estava na mira: a caixa propunha K106 e a bobina
/// entrava vertical no meio do trilho, 50 unidades abaixo do clique. O ponto
/// de inserção agora é o do cursor; o degrau põe a bobina na horizontal, na
/// altura dele, afastada do trilho.
#[test]
fn a_component_click_near_the_rail_ignores_the_rails_midpoint_snap() {
    use crate::snap::SnapType;
    use crate::ui::messages::ViewportMsg;
    use glam::DVec3;
    use iced::{Point, Rectangle};

    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(el::ladder::Ladder { rungs: 12, draw_rungs: false, ..ladder() }));
    let canvas = (1000.0_f32, 800.0_f32);
    app.tabs[i].scene.selection.borrow_mut().view.vp_size = canvas;
    app.tabs[i].scene.view_state.camera.borrow_mut().fit_to_bounds_f64(DVec3::new(-20.0, -240.0, 0.0), DVec3::new(220.0, 20.0, 0.0), 1.0);
    app.snapper.snap_enabled = true;
    app.snapper.snap3d_enabled = false;
    app.snapper.grid_snap_on = false;
    app.snapper.otrack_enabled = false;
    app.snapper.enabled = [SnapType::Endpoint, SnapType::Midpoint, SnapType::Intersection].into_iter().collect();
    app.drafting_settings.ortho_mode = false;
    app.prefs.polar = false;

    let _ = app.dispatch_command("AECOMPONENT");
    let _ = app.dispatch_plugin_dialog_action("sym_HCR1".into(), "click".into(), None);
    assert_eq!(app.tabs[i].active_cmd.as_ref().map(|c| c.name()), Some("AECOMPONENT"), "picking the insertion point");

    // A 2 unidades do trilho esquerdo (x = 0), na linha do degrau 103 (y = -60).
    let tile = app.tabs[i].scene.active_model_tile_bounds(canvas.0, canvas.1);
    let screen = app.tabs[i].scene.view_state.camera.borrow().project(DVec3::new(2.0, -60.0, 0.0), Rectangle::with_size(tile.size())).unwrap();
    let cursor = Point::new(screen.x + tile.x, screen.y + tile.y);
    let _ = app.on_viewport_move(cursor);
    let _ = app.update(Message::Viewport(ViewportMsg::LeftPressAt(cursor)));
    let _ = app.on_plugin_dialog_submit();

    let snap = app.electrical_snapshot(i);
    let [coil] = snap.schematic.components.as_slice() else { panic!("one coil: {:?}", snap.schematic.components) };
    assert_eq!((coil.symbol.as_str(), coil.tag.as_str()), ("HCR1", "K103"), "horizontal coil on rung 103");
    // Pinos em y = -60, de x = 5 a x = 15: dentro do degrau, longe do trilho.
    assert!(coil.pins.iter().all(|q| (q.y + 60.0).abs() < 1e-6), "{:?}", coil.pins);
    assert!(coil.pins.iter().all(|q| q.x >= 5.0 - 1e-6), "{:?}", coil.pins);
}

/// O contato novo sugere a bobina do mesmo degrau, não a primeira da lista.
/// Com duas no degrau, a mais próxima; fora de um degrau com bobina, nenhuma
/// sugestão (a caixa fica com o primeiro pai).
#[test]
fn a_new_contact_suggests_the_coil_on_its_own_rung() {
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(ladder()));
    app.electrical(i, Request::InsertComponent { symbol: "HCR1".into(), at: p(150.0, 0.0), values: values("TAG1", "K100") });
    app.electrical(i, Request::InsertComponent { symbol: "HCR1".into(), at: p(150.0, -40.0), values: values("TAG1", "K102") });
    app.electrical(i, Request::InsertComponent { symbol: "HCR1".into(), at: p(60.0, -40.0), values: values("TAG1", "K902") });
    let snap = app.electrical_snapshot(i);
    let s = &snap.schematic;
    let family = s.components.iter().find(|c| c.tag == "K100").unwrap().family.clone();
    assert_eq!(commands::suggested_parent(s, &family, p(60.0, 0.0)).as_deref(), Some("K100"));
    assert_eq!(commands::suggested_parent(s, &family, p(130.0, -40.0)).as_deref(), Some("K102"), "the nearer of two coils on the rung");
    assert_eq!(commands::suggested_parent(s, &family, p(40.0, -40.0)).as_deref(), Some("K902"));
    assert_eq!(commands::suggested_parent(s, &family, p(60.0, -20.0)), None, "no coil on rung 101");
    assert_eq!(commands::suggested_parent(s, &family, p(60.0, 500.0)), None, "outside every ladder");
}


// ── Tipos de fio ─────────────────────────────────────────────────────────

/// As linhas de fio (fora os trilhos) por camada, como (início, fim, camada).
fn wire_layers(app: &OpenCADStudio, i: usize) -> Vec<((f64, f64), (f64, f64), String)> {
    let mut w: Vec<_> = app.electrical_snapshot(i).schematic.wires.iter().filter(|w| !w.rail).map(|w| ((w.a.x, w.a.y), (w.b.x, w.b.y), w.layer.clone())).collect();
    w.sort_by(|a, b| a.partial_cmp(b).unwrap());
    w
}

/// Um fio do AEWIRE pelos pontos `pts`, com o texto `typed` antes do primeiro ponto.
fn draw_wire(app: &mut OpenCADStudio, i: usize, typed: &[&str], pts: &[(f64, f64)]) {
    let _ = app.dispatch_command("AEWIRE");
    for t in typed {
        let r = app.tabs[i].active_cmd.as_mut().expect("AEWIRE runs").on_text_input(t);
        assert!(matches!(r, Some(crate::command::CmdResult::NeedPoint)), "AEWIRE takes {t}");
    }
    for (x, y) in pts {
        let r = app.tabs[i].active_cmd.as_mut().expect("AEWIRE runs").on_point(glam::DVec3::new(*x, *y, 0.0));
        let _ = app.apply_cmd_result(r);
    }
    let r = app.tabs[i].active_cmd.as_mut().expect("AEWIRE runs").on_enter();
    let _ = app.apply_cmd_result(r);
    app.finish_all_pending_history();
}

/// A seção mostrada segue o idioma da interface (vírgula em pt-BR, ponto em
/// inglês), e um teste da Mecânica troca o idioma enquanto os outros rodam:
/// as comparações de seção usam sempre o ponto.
fn dot(text: &str) -> String {
    text.replace(',', ".")
}

/// Tipos PRETO 1,5 mm² (padrão) e AZUL-CLARO 0,75 mm² (sem numeração) gravados no desenho.
fn with_wire_types(app: &mut OpenCADStudio, i: usize) -> (String, String) {
    let mut s = app.electrical_snapshot(i).schematic.settings;
    let black = s.add_wire_type("PRETO", "1.5", true).unwrap();
    let blue = s.add_wire_type("AZUL-CLARO", "0.75", false).unwrap();
    s.set_default_wire_type(&black).unwrap();
    app.electrical(i, Request::WireTypes(s));
    (black, blue)
}

/// AEWIRETYPE grava os tipos no `WD_M`, cria as camadas na cor do condutor e é
/// um passo de desfazer.
#[test]
fn wire_types_are_stored_with_their_layers_in_one_undo_step() {
    let (mut app, i) = app();
    let before = steps(&app, i);
    let (black, blue) = with_wire_types(&mut app, i);
    app.finish_all_pending_history();
    assert_eq!(steps(&app, i), before + 1);
    let s = app.electrical_snapshot(i).schematic.settings;
    assert_eq!(s.wire_layers, [black.as_str(), "WIRES", blue.as_str()]);
    assert_eq!(dot(&s.wire_type_label(&black)), "PRETO 1.5 mm²");
    assert!(!s.wire_numbered(&blue));
    let doc = &app.tabs[i].scene.session.document;
    let color = |name: &str| doc.layers.get(name).map(|l| l.color.clone());
    assert_eq!(color(&black), Some(document::types::Color::from_index(7)));
    assert_eq!(color(&blue), Some(document::types::Color::from_index(4)));
    app.undo_steps(1);
    assert!(app.electrical_snapshot(i).schematic.settings.wire_types.is_empty(), "UNDO takes the types back");
}

/// AEWIRE: um fio novo usa o tipo padrão; ligado a um fio existente herda o tipo
/// dele (trilho de escada não conta); a opção T escolhe o tipo e vale sobre a herança.
#[test]
fn aewire_uses_the_default_inherits_a_joined_wire_and_t_picks_a_type() {
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(ladder()));
    let (black, blue) = with_wire_types(&mut app, i);
    // Do trilho esquerdo para o meio do degrau vazio: o padrão, não a camada do trilho.
    draw_wire(&mut app, i, &[], &[(0.0, -30.0), (60.0, -30.0)]);
    assert!(wire_layers(&app, i).contains(&((0.0, -30.0), (60.0, -30.0), black.clone())));
    // Opção T pelo número na lista (3 = AZUL-CLARO), num lugar livre.
    draw_wire(&mut app, i, &["T", "3"], &[(300.0, 0.0), (340.0, 0.0)]);
    assert!(wire_layers(&app, i).contains(&((300.0, 0.0), (340.0, 0.0), blue.clone())));
    // Começando sobre o fio azul: herda o azul, mesmo com outro padrão.
    draw_wire(&mut app, i, &[], &[(320.0, 0.0), (320.0, -40.0)]);
    assert!(wire_layers(&app, i).contains(&((320.0, 0.0), (320.0, -40.0), blue.clone())));
    // T com o nome da camada vale sobre a herança.
    draw_wire(&mut app, i, &["tipo", "WIRES"], &[(340.0, 0.0), (340.0, -40.0)]);
    assert!(wire_layers(&app, i).contains(&((340.0, 0.0), (340.0, -40.0), "WIRES".to_string())));
}

/// AECONVERTWIRETYPE troca a camada dos fios num passo de desfazer e reescreve
/// a etiqueta de cor/seção (AEWIRECOLORLABEL) que aponta para eles.
#[test]
fn converting_wires_changes_their_layer_and_rewrites_their_label_in_one_step() {
    let (mut app, i) = app();
    let (black, blue) = with_wire_types(&mut app, i);
    draw_wire(&mut app, i, &[], &[(0.0, 0.0), (80.0, 0.0)]);
    // A etiqueta: um ponto perto do fio e o ponto do texto; o comando segue até Enter.
    let _ = app.dispatch_command("AEWIRECOLORLABEL");
    for (x, y) in [(40.0, 0.6), (60.0, 15.0)] {
        let r = app.tabs[i].active_cmd.as_mut().expect("AEWIRECOLORLABEL runs").on_point(glam::DVec3::new(x, y, 0.0));
        let _ = app.apply_cmd_result(r);
    }
    assert_eq!(app.tabs[i].active_cmd.as_ref().map(|c| c.name()), Some("AEWIRECOLORLABEL"), "ready for the next label");
    let r = app.tabs[i].active_cmd.as_mut().unwrap().on_enter();
    let _ = app.apply_cmd_result(r);
    app.finish_all_pending_history();
    let labels = app.electrical_snapshot(i).wire_labels;
    assert_eq!(labels.len(), 1);
    assert_eq!(dot(&labels[0].value), "PRETO 1.5 mm²");
    assert!((labels[0].tip.x - 40.0).abs() < 1e-9 && labels[0].tip.y.abs() < 1e-9, "the tip snaps onto the wire: {:?}", labels[0].tip);
    // As etiquetas e o fio não se confundem: continua um só fio.
    assert_eq!(wire_layers(&app, i), [((0.0, 0.0), (80.0, 0.0), black.clone())]);

    let key = app.electrical_snapshot(i).schematic.wires[0].key;
    let before = steps(&app, i);
    app.electrical(i, Request::ConvertWireType { keys: vec![key], layer: blue.clone() });
    app.finish_all_pending_history();
    assert_eq!(steps(&app, i), before + 1, "one undo step");
    assert_eq!(wire_layers(&app, i), [((0.0, 0.0), (80.0, 0.0), blue.clone())]);
    assert_eq!(dot(&app.electrical_snapshot(i).wire_labels[0].value), "AZUL-CLARO 0.75 mm²");
    app.undo_steps(1);
    assert_eq!(wire_layers(&app, i), [((0.0, 0.0), (80.0, 0.0), black)]);
    assert_eq!(dot(&app.electrical_snapshot(i).wire_labels[0].value), "PRETO 1.5 mm²", "UNDO brings the label back too");
}

/// AEWIRESIZEMARK: um traço oblíquo cruzando o fio e a seção do tipo ao lado
/// (IEC 60617, pedido do usuário em 14/12/2026). A marca acompanha o
/// AECONVERTWIRETYPE e o UNDO; um fio de tipo sem seção é recusado.
#[test]
fn wire_size_marks_show_the_size_and_follow_the_wire_type() {
    let (mut app, i) = app();
    let (black, blue) = with_wire_types(&mut app, i);
    draw_wire(&mut app, i, &[], &[(0.0, 0.0), (80.0, 0.0)]);
    let _ = app.dispatch_command("AEWIRESIZEMARK");
    let r = app.tabs[i].active_cmd.as_mut().expect("AEWIRESIZEMARK runs").on_point(glam::DVec3::new(30.0, 0.8, 0.0));
    let _ = app.apply_cmd_result(r);
    assert_eq!(app.tabs[i].active_cmd.as_ref().map(|c| c.name()), Some("AEWIRESIZEMARK"), "ready for the next mark");
    let r = app.tabs[i].active_cmd.as_mut().unwrap().on_enter();
    let _ = app.apply_cmd_result(r);
    app.finish_all_pending_history();
    let marks = app.electrical_snapshot(i).wire_size_marks;
    assert_eq!(marks.len(), 1);
    assert_eq!(dot(&marks[0].value), "1.5 mm²");
    assert!((marks[0].tip.x - 30.0).abs() < 1e-9 && marks[0].tip.y.abs() < 1e-9, "the stroke is centered on the wire: {:?}", marks[0].tip);
    // O traço e o texto não viram fio: continua um só fio.
    assert_eq!(wire_layers(&app, i), [((0.0, 0.0), (80.0, 0.0), black.clone())]);

    let key = app.electrical_snapshot(i).schematic.wires[0].key;
    app.electrical(i, Request::ConvertWireType { keys: vec![key], layer: blue });
    app.finish_all_pending_history();
    assert_eq!(dot(&app.electrical_snapshot(i).wire_size_marks[0].value), "0.75 mm²");
    app.undo_steps(1);
    assert_eq!(dot(&app.electrical_snapshot(i).wire_size_marks[0].value), "1.5 mm²", "UNDO brings the mark back too");

    // Um fio da camada WIRES (sem tipo, sem seção) não recebe marca.
    draw_wire(&mut app, i, &[], &[(0.0, 100.0), (80.0, 100.0)]);
    let mut s = app.electrical_snapshot(i).schematic.settings;
    s.set_default_wire_type("WIRES").unwrap();
    app.electrical(i, Request::WireTypes(s));
    draw_wire(&mut app, i, &[], &[(0.0, 200.0), (80.0, 200.0)]);
    let _ = app.dispatch_command("AEWIRESIZEMARK");
    let r = app.tabs[i].active_cmd.as_mut().unwrap().on_point(glam::DVec3::new(40.0, 200.0, 0.0));
    assert!(matches!(r, crate::command::CmdResult::ReportError(_)), "a wire without size is refused");
}

/// "Numerar fios = Não": o AEWIRENO não numera uma rede só com fios desse tipo.
#[test]
fn wire_numbers_skip_networks_of_types_without_numbering() {
    let (mut app, i) = app();
    app.electrical(i, Request::InsertLadder(ladder()));
    let (_, blue) = with_wire_types(&mut app, i);
    // Dois fios com um sinaleiro entre eles não precisam de componente: um fio
    // solto do trilho até o meio é uma rede com pino nenhum; use dois fios livres.
    draw_wire(&mut app, i, &[], &[(300.0, 0.0), (340.0, 0.0)]);
    draw_wire(&mut app, i, &["T", &blue], &[(300.0, -40.0), (340.0, -40.0)]);
    app.electrical(i, Request::WireNumbers { all: true, fixed: false });
    let snap = app.electrical_snapshot(i);
    let numbered_at = |y: f64| snap.wire_numbers.iter().any(|n| (n.at.y - y).abs() < 5.0 && n.at.x > 290.0);
    assert!(numbered_at(0.0), "the black wire gets a number");
    assert!(!numbered_at(-40.0), "the light-blue wire does not");
}

/// As linhas da grade de tipos de fio e os avisos de uma caixa AEWIRETYPE.
fn wire_type_grid(def: &ocs_plugin_api::dialog::DialogDef) -> (Vec<Vec<String>>, Vec<String>) {
    use ocs_plugin_api::dialog::{DialogControl, TextStyle};
    let mut rows = Vec::new();
    let mut warnings = Vec::new();
    for c in def.rows.iter().flat_map(|r| r.controls.iter()) {
        match c {
            DialogControl::Table { id, rows: r, .. } if id == "types" => rows = r.clone(),
            DialogControl::ListBox { id, options, .. } if id == "types" => {
                rows = options.iter().map(|r| r.split('\t').map(str::to_string).collect()).collect();
            }
            DialogControl::StyledText { text, style: TextStyle::Warning, .. } => warnings.push(text.clone()),
            _ => {}
        }
    }
    (rows, warnings)
}

/// F0-N01: o clique atravessa os widgets reais e o despacho do aplicativo,
/// antes de testar padrão, remoção livre e recusa de um tipo em uso.
#[test]
fn f0_n01_clicks_existing_wire_types_before_default_remove_and_in_use_refusal() {
    use crate::ui::window::plugin_dialog::PluginDialogMsg;
    use iced_test::Simulator;
    use ocs_plugin_api::dialog::DialogControl;

    fn click(app: &mut OpenCADStudio, label: &str) {
        let state = app.plugins.plugin_dialog_state.as_ref().expect("caixa aberta");
        let mut ui = Simulator::with_size(Default::default(), (950.0, 800.0), state.view());
        ui.click(label.to_string()).expect("controle visível");
        let messages: Vec<_> = ui.into_messages().collect();
        assert!(!messages.is_empty(), "o clique em {label:?} foi consumido sem ação");
        for message in messages {
            let _ = app.update(message);
        }
    }
    fn select(app: &mut OpenCADStudio, layer: &str) {
        let state = app.plugins.plugin_dialog_state.as_ref().unwrap();
        let (rows, _) = wire_type_grid(&state.def);
        let index = rows.iter().position(|r| r[4] == layer).expect("tipo existente");
        let label = state.def.rows.iter().flat_map(|r| &r.controls).find_map(|c| match c {
            DialogControl::ListBox { id, options, .. } if id == "types" => Some(if options[index].contains('\t') {layer.into()} else {options[index].clone()}),
            DialogControl::Table { id, .. } if id == "types" => Some(layer.to_string()),
            _ => None,
        }).unwrap();
        click(app, &label);
        assert_eq!(app.plugins.plugin_dialog_state.as_ref().unwrap().choice_values.get("types"), Some(&index), "a seleção visível acompanha o clique");
    }

    let (mut app, i) = app();
    let (black, blue) = with_wire_types(&mut app, i);
    let mut s = app.electrical_snapshot(i).schematic.settings;
    let free = s.add_wire_type("BRANCO", "2.5", true).unwrap();
    app.electrical(i, Request::WireTypes(s));
    draw_wire(&mut app, i, &[], &[(0.0, 0.0), (80.0, 0.0)]);
    let _ = app.dispatch_command("AEWIRETYPE");
    let def = app.tabs[i].active_cmd.as_ref().unwrap().dialog_command().unwrap().modal_dialog().unwrap();
    app.open_plugin_dialog(def);
    let _ = app.update(Message::PluginDialog(PluginDialogMsg::ChoiceSelect("color".into(), 1)));
    click(&mut app, &crate::t!("Add wire type"));

    // A linha azul já existia antes do Adicionar; a seleção não pode ficar na vermelha nova.
    select(&mut app, &blue);
    click(&mut app, &crate::t!("Mark as default"));
    let state = app.plugins.plugin_dialog_state.as_ref().unwrap();
    let (rows, warnings) = wire_type_grid(&state.def);
    assert!(warnings.is_empty());
    assert_eq!((&rows[0][0], &rows[0][4]), (&"*".to_string(), &blue));
    assert_eq!(state.choice_values.get("types"), Some(&0));

    select(&mut app, &free);
    click(&mut app, &crate::t!("Remove wire type"));
    let state = app.plugins.plugin_dialog_state.as_ref().unwrap();
    let (rows, warnings) = wire_type_grid(&state.def);
    assert!(warnings.is_empty());
    assert!(!rows.iter().any(|r| r[4] == free));
    assert_eq!(state.choice_values.get("types"), Some(&0), "a remoção realça a primeira linha");

    select(&mut app, &black);
    click(&mut app, &crate::t!("Remove wire type"));
    let (rows, warnings) = wire_type_grid(&app.plugins.plugin_dialog_state.as_ref().unwrap().def);
    assert!(rows.iter().any(|r| r[4] == black));
    assert_eq!(warnings, vec![crate::t!("%{layer} has wires in this drawing; change them to another type with Change/Convert Wire Type first.", layer = black).into_owned()]);
    assert_eq!(app.electrical_snapshot(i).schematic.settings.default_wire_layer(), black, "o desenho só muda no OK");
}

/// A caixa AEWIRETYPE: acrescentar, recusar a remoção do padrão, marcar outro
/// como padrão; nada vai para o desenho antes do OK.
#[test]
fn the_wire_type_dialog_adds_marks_the_default_and_refuses_removing_it() {
    use ocs_plugin_api::dialog::{DialogActionResponse, DialogEvent, DialogResponse, DialogValue};
    let (mut app, i) = app();
    let _ = app.dispatch_command("AEWIRETYPE");
    let cmd = app.tabs[i].active_cmd.as_mut().expect("AEWIRETYPE runs");
    let dlg = cmd.dialog_command_mut().expect("a dialog");
    let event = |id: &str, action: &str, value: Option<DialogValue>| DialogEvent {
        control_id: id.into(),
        action: action.into(),
        value,
        current_values: [
            ("color".to_string(), DialogValue::Choice { index: 1, text: "VERMELHO".into() }),
            ("size".to_string(), DialogValue::Choice { index: 4, text: "2,5 mm²".into() }),
            ("numbered".to_string(), DialogValue::Bool(false)),
        ]
        .into_iter()
        .collect(),
    };
    let def = |r: DialogActionResponse| match r {
        DialogActionResponse::ReplaceDialog(d) => *d,
        _ => panic!("the dialog is redrawn"),
    };
    let (rows, _) = wire_type_grid(&def(dlg.on_dialog_action(event("add", "click", None))));
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1][2..5].iter().map(|c| dot(c)).collect::<Vec<_>>(), ["VERMELHO", "2.5 mm²", "VERMELHO_2_5MM2"]);
    // A linha 0 é a WIRES, padrão: não sai.
    assert!(matches!(dlg.on_dialog_action(event("types", "select", Some(DialogValue::Choice { index: 0, text: String::new() }))), DialogActionResponse::None));
    let (rows, warnings) = wire_type_grid(&def(dlg.on_dialog_action(event("remove", "click", None))));
    assert_eq!(rows.len(), 2);
    assert_eq!(warnings.len(), 1, "a warning says why");
    // A vermelha vira o padrão (marcada com *).
    let _ = dlg.on_dialog_action(event("types", "select", Some(DialogValue::Choice { index: 1, text: String::new() })));
    let (rows, _) = wire_type_grid(&def(dlg.on_dialog_action(event("default", "click", None))));
    assert_eq!((rows[0][0].as_str(), rows[0][4].as_str()), ("*", "VERMELHO_2_5MM2"));
    assert!(app.electrical_snapshot(i).schematic.settings.wire_types.is_empty(), "nothing saved before OK");
    let r = app.tabs[i].active_cmd.as_mut().unwrap().dialog_command_mut().unwrap().on_dialog_response(DialogResponse::Submitted(Default::default()));
    let _ = app.apply_cmd_result(r);
    let s = app.electrical_snapshot(i).schematic.settings;
    assert_eq!(s.default_wire_layer(), "VERMELHO_2_5MM2");
    assert!(!s.wire_numbered("VERMELHO_2_5MM2"));
}

/// AECONVERTWIRETYPE pela caixa: escolhe o tipo, os fios já selecionados são
/// trocados ao responder.
#[test]
fn convert_wire_type_takes_the_preselected_wires() {
    use ocs_plugin_api::dialog::{DialogResponse, DialogValue};
    let (mut app, i) = app();
    let (_, blue) = with_wire_types(&mut app, i);
    draw_wire(&mut app, i, &[], &[(0.0, 0.0), (80.0, 0.0)]);
    let key = app.electrical_snapshot(i).schematic.wires[0].key;
    app.tabs[i].scene.session.selection_set.selected = vec![document::Handle::new(key)].into_iter().collect();
    let _ = app.dispatch_command("AECONVERTWIRETYPE");
    let dlg = app.tabs[i].active_cmd.as_mut().expect("AECONVERTWIRETYPE runs").dialog_command_mut().expect("a dialog");
    assert!(dlg.modal_dialog().is_some());
    // A ordem da lista: PRETO (padrão), WIRES, AZUL-CLARO.
    let values = [("type".to_string(), DialogValue::Choice { index: 2, text: String::new() })].into_iter().collect();
    let r = dlg.on_dialog_response(DialogResponse::Submitted(values));
    let _ = app.apply_cmd_result(r);
    assert_eq!(wire_layers(&app, i), [((0.0, 0.0), (80.0, 0.0), blue)]);
}

/// Muitos tipos de fio: o `OCS_WIRETYPES` e o `WIRELAYS` passam de 255
/// caracteres e precisam voltar inteiros do DXF e do DWG.
#[test]
fn many_wire_types_survive_save_and_reopen() {
    let (mut app, i) = app();
    let mut s = app.electrical_snapshot(i).schematic.settings;
    let mut layers = Vec::new();
    for size in el::settings::WIRE_SIZES {
        for color in ["PRETO", "AZUL-CLARO"] {
            layers.push(s.add_wire_type(color, size, true).unwrap());
        }
    }
    app.electrical(i, Request::WireTypes(s));
    app.finish_all_pending_history();
    let pairs = app.electrical_snapshot(i).schematic.settings.to_pairs();
    let long = pairs.iter().find(|(k, _)| k == "OCS_WIRETYPES").unwrap().1.len();
    assert!(long > 255, "{long}");
    let dir = std::env::temp_dir().join(format!("ocs_ae_manytypes_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    for ext in ["dxf", "dwg"] {
        let path = dir.join(format!("tipos.{ext}")).to_string_lossy().replace('\\', "/");
        assert_eq!(app.automation_op(&format!(r#"{{"op":"save","path":"{path}"}}"#))["ok"], true, "{ext}");
        let mut back = OpenCADStudio::new_for_test();
        assert_eq!(back.automation_op(&format!(r#"{{"op":"open","path":"{path}"}}"#))["ok"], true, "{ext}");
        let j = back.active_tab;
        let s = back.electrical_snapshot(j).schematic.settings;
        assert_eq!(s.wire_types.len(), layers.len(), "{ext}");
        for layer in &layers {
            assert!(s.is_wire_layer(layer), "{ext}: {layer}");
        }
        assert_eq!(dot(&s.wire_type_label(layers.last().unwrap())), "AZUL-CLARO 35.0 mm²", "{ext}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Tipos de fio, camadas dos fios e etiquetas de cor/seção voltam iguais depois
/// de salvar e reabrir (DXF e DWG); um AEASSIGNIDS depois disso não muda nada.
#[test]
fn wire_types_and_labels_survive_save_and_reopen() {
    let (mut app, i) = app();
    let (black, blue) = with_wire_types(&mut app, i);
    let mut settings = app.electrical_snapshot(i).schematic.settings;
    let user: [String; 20] = std::array::from_fn(|i| format!("Área {} | % ;",i+1));
    settings.wire_types.iter_mut().find(|t| t.layer == black).unwrap().user = user.clone();
    settings.layer_format = "%C_%S-%1".into();
    app.electrical(i, Request::WireTypes(settings));
    draw_wire(&mut app, i, &[], &[(0.0, 0.0), (80.0, 0.0)]);
    let _ = app.dispatch_command("AEWIRECOLORLABEL");
    for (x, y) in [(40.0, 0.0), (60.0, 15.0)] {
        let r = app.tabs[i].active_cmd.as_mut().unwrap().on_point(glam::DVec3::new(x, y, 0.0));
        let _ = app.apply_cmd_result(r);
    }
    let r = app.tabs[i].active_cmd.as_mut().unwrap().on_enter();
    let _ = app.apply_cmd_result(r);
    app.finish_all_pending_history();
    let dir = std::env::temp_dir().join(format!("ocs_ae_wiretypes_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    for ext in ["dxf", "dwg"] {
        let path = dir.join(format!("tipos.{ext}")).to_string_lossy().replace('\\', "/");
        let saved = app.automation_op(&format!(r#"{{"op":"save","path":"{path}"}}"#));
        assert_eq!(saved["ok"], true, "{ext}: {saved}");
        let mut back = OpenCADStudio::new_for_test();
        let opened = back.automation_op(&format!(r#"{{"op":"open","path":"{path}"}}"#));
        assert_eq!(opened["ok"], true, "{ext}: {opened}");
        let j = back.active_tab;
        let snap = back.electrical_snapshot(j);
        let s = &snap.schematic.settings;
        assert_eq!(s.default_wire_layer(), black, "{ext}");
        assert_eq!(s.layer_format, "%C_%S-%1", "{ext}");
        assert_eq!(s.wire_type(&black).unwrap().user,user,"{ext}");
        assert_eq!(dot(&s.wire_type_label(&blue)), "AZUL-CLARO 0.75 mm²", "{ext}");
        assert!(!s.wire_numbered(&blue), "{ext}");
        assert_eq!(wire_layers(&back, j), [((0.0, 0.0), (80.0, 0.0), black.clone())], "{ext}");
        assert_eq!(snap.wire_labels.len(), 1, "{ext}");
        assert_eq!(dot(&snap.wire_labels[0].value), "PRETO 1.5 mm²", "{ext}");
        assert_eq!(back.el_assign_ids(j), 0, "{ext}: every label part keeps its own id");
        assert_eq!(back.electrical_snapshot(j).wire_labels.len(), 1, "{ext}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
