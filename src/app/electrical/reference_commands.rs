//! Diálogos, pontos e seleção de componentes das referências gráficas e IEC.
use super::super::graphics::Action;
use super::*;
use el::reference::Mode;

struct ReferenceCmd {
    name: &'static str,
    q: DocQueue,
    s: Settings,
    dialog: bool,
    source: Option<u64>,
    corner: Option<P2>,
}

impl ReferenceCmd {
    fn push(&self, a: Action) -> CmdResult {
        self.q.push(Request::Graphics(a))
    }
}

impl CadCommand for ReferenceCmd {
    fn name(&self) -> &'static str {
        self.name
    }
    fn prompt(&self) -> String {
        if self.dialog {
            return String::new();
        }
        match self.name {
            "AEXYGRID" | "AEXZONE" => crate::t!("Pick the grid origin.").into(),
            "AELOCATIONBOX" if self.corner.is_none() => crate::t!("Pick the first corner.").into(),
            "AELOCATIONBOX" => crate::t!("Pick the opposite corner.").into(),
            "AEREVISELADDER" => crate::t!("Select a ladder rail or reference number.").into(),
            "AEREFARROWFROM" | "AEREFARROWTO" if self.source.is_some() => crate::t!("Pick the reference arrow tip.").into(),
            _ if self.source.is_some() => crate::t!("Select the target component.").into(),
            _ => crate::t!("Select component:").into(),
        }
    }
    fn needs_entity_pick(&self) -> bool {
        !self.dialog
            && match self.name {
                "AELOCATIONBOX" | "AEXYGRID" | "AEXZONE" => false,
                "AEREFARROWFROM" | "AEREFARROWTO" => self.source.is_none(),
                _ => true,
            }
    }
    fn on_entity_pick(&mut self, handle: Handle, _: DVec3) -> CmdResult {
        if handle == Handle::NULL {
            return CmdResult::NeedPoint;
        }
        let key = handle.value();
        match self.name {
            "AEREVISELADDER" => self.q.push(Request::ReviseDialog(key)),
            "AELOCATIONSYMBOL" => self.push(Action::Symbol(key)),
            _ => match self.source {
                Some(a) if self.name == "AELINK" => self.push(Action::Link(a, key)),
                Some(a) => self.push(Action::Copy(a, key)),
                None => {
                    self.source = Some(key);
                    CmdResult::NeedPoint
                }
            },
        }
    }
    fn on_point(&mut self, pt: DVec3) -> CmdResult {
        if self.dialog || self.needs_entity_pick() {
            return CmdResult::NeedPoint;
        }
        let tip = dv3(pt);
        match self.name {
            "AEXYGRID" | "AEXZONE" => {
                self.s.grid.origin = tip;
                self.push(Action::Grid(self.s.grid.clone()))
            }
            "AELOCATIONBOX" => match self.corner {
                None => {
                    self.corner = Some(tip);
                    CmdResult::NeedPoint
                }
                Some(a) => self.push(Action::Box {
                    a,
                    b: tip,
                    inst: self.s.installation.clone(),
                    loc: self.s.location.clone(),
                }),
            },
            _ => match self.source {
                Some(key) => self.push(Action::Arrow {
                    key,
                    tip,
                    from: self.name == "AEREFARROWFROM",
                }),
                None => CmdResult::NeedPoint,
            },
        }
    }
    fn on_preview_wires(&mut self, pt: DVec3) -> Vec<WireModel> {
        if self.dialog {
            return vec![];
        }
        if let Some(a) = self.corner {
            return preview(&[Prim::rect(a.x, a.y, pt.x, pt.y)]);
        }
        if matches!(self.name, "AEXYGRID" | "AEXZONE") {
            let mut grid = self.s.grid.clone();
            grid.origin = dv3(pt);
            return preview(&grid.marks(self.s.text_height));
        }
        vec![]
    }
    fn on_enter(&mut self) -> CmdResult {
        CmdResult::Cancel
    }
    fn dialog_command(&self) -> Option<&dyn crate::command::DialogCommand> {
        Some(self)
    }
    fn dialog_command_mut(&mut self) -> Option<&mut dyn crate::command::DialogCommand> {
        Some(self)
    }
}

impl crate::command::DialogCommand for ReferenceCmd {
    fn modal_dialog(&self) -> Option<DialogDef> {
        if !self.dialog {
            return None;
        }
        let s = &self.s;
        let g = &s.grid;
        let (title, controls) = match self.name {
            "AELOCATIONBOX" => (
                crate::t!("Location Box"),
                vec![
                    text("INST", &crate::t!("Installation"), &s.installation),
                    text("LOC", &crate::tr!("electrical-cmd", "location"), &s.location),
                ],
            ),
            "AERENUMBERLADDER" => (
                crate::t!("Renumber Ladders"),
                vec![
                    number("first", &crate::t!("First reference"), s.first_ref as f64, 0.),
                    number("inc", &crate::t!("Reference increment"), s.ref_increment as f64, 1.),
                ],
            ),
            "AEREVISELADDER" => (
                crate::t!("Revise Ladder"),
                vec![
                    number("first", &crate::t!("First reference"), s.first_ref as f64, 0.),
                    number("spacing", &crate::t!("Rung spacing"), s.rung_spacing, 0.1),
                    number("rungs", &crate::t!("Rungs"), s.rungs as f64, 1.),
                ],
            ),
            _ => {
                let mut controls = vec![
                    number("OCS_COLS", &crate::t!("Column count"), g.columns as f64, 1.),
                    number("DISTH", &crate::t!("Column spacing"), g.dx.abs(), 0.001),
                    text("CHAR_H", &crate::t!("First column (1 or A)"), &g.horizontal),
                    check("left", &crate::t!("Right to left"), g.dx < 0.),
                ];
                if g.mode == Mode::XY {
                    controls.extend([
                        number("OCS_ROWS", &crate::t!("Row count"), g.rows as f64, 1.),
                        number("DISTV", &crate::t!("Row spacing"), g.dy.abs(), 0.001),
                        text("CHAR_V", &crate::t!("First row (1 or A)"), &g.vertical),
                        check("up", &crate::t!("Bottom to top"), g.dy < 0.),
                        check("HORIZ_FIRST", &crate::t!("Column first"), g.horizontal_first),
                        text("XY_DELIM", &crate::t!("Reference separator"), &g.delimiter),
                    ]);
                }
                (
                    if g.mode == Mode::XY {
                        crate::t!("XY Grid")
                    } else {
                        crate::t!("X Zones")
                    },
                    controls,
                )
            }
        };
        Some(dialog(&title, vec![fields("ref", &title, controls)], 440.))
    }
    fn on_dialog_response(&mut self, response: DialogResponse) -> CmdResult {
        let DialogResponse::Submitted(values) = response else {
            return CmdResult::Cancel;
        };
        let a = Answers::new(values);
        self.dialog = false;
        let invalid = || CmdResult::CancelWithMessage(crate::t!("Invalid reference or location parameters.").into_owned());
        let uint = |id: &str| {
            a.num(id)
                .filter(|n| n.fract() == 0. && *n >= 0. && *n <= u32::MAX as f64)
                .map(|n| n as u32)
        };
        match self.name {
            "AELOCATIONBOX" => {
                self.s.installation = a.text("INST").unwrap_or_default().trim().into();
                self.s.location = a.text("LOC").unwrap_or_default().trim().into();
            }
            "AERENUMBERLADDER" => {
                let (Some(first), Some(increment)) = (uint("first"), uint("inc")) else {
                    return invalid();
                };
                return self.push(Action::Renumber { first, increment });
            }
            "AEREVISELADDER" => {
                let (Some(part), Some(first), Some(spacing), Some(rungs)) =
                    (self.source, uint("first"), a.num("spacing"), uint("rungs"))
                else {
                    return invalid();
                };
                return self.push(Action::Revise {
                    part,
                    first,
                    spacing,
                    rungs,
                });
            }
            _ => {
                let g = &mut self.s.grid;
                for k in [
                    "OCS_COLS",
                    "OCS_ROWS",
                    "DISTH",
                    "DISTV",
                    "CHAR_H",
                    "CHAR_V",
                    "XY_DELIM",
                    "HORIZ_FIRST",
                ] {
                    if let Some(v) = a.text(k) {
                        if !g.set(k, v.trim()) {
                            return invalid();
                        }
                    }
                }
                if a.flag("left") == Some(true) {
                    g.dx = -g.dx.abs();
                }
                if a.flag("up") == Some(true) {
                    g.dy = -g.dy.abs();
                }
            }
        }
        CmdResult::NeedPoint
    }
}

pub(in crate::app::electrical) fn revise(app: &mut OpenCADStudio, i: usize, key: u64) {
    let mut s = app.electrical_snapshot(i).schematic.settings;
    let ladder = app.tabs[i]
        .scene
        .session
        .document
        .get_entity(Handle::new(key))
        .and_then(super::super::drawing::record_of)
        .and_then(|r| el::ladder::Ladder::from_record(&r));
    let Some(l) = ladder else {
        app.command_line.push_error(&crate::t!("Select a ladder rail or reference number."));
        return;
    };
    s.first_ref = l.first_ref;
    s.rung_spacing = l.spacing;
    s.rungs = l.rungs;
    app.set_active_command(
        i,
        Box::new(ReferenceCmd {
            name: "AEREVISELADDER",
            q: app.el_queue(i),
            s,
            dialog: true,
            source: Some(key),
            corner: None,
        }),
    );
}

fn start(app: &mut OpenCADStudio, i: usize, name: &'static str) -> Option<Task<Message>> {
    if name == "AEUPDATEIECTAG" {
        app.reset_command_start_state(i);
        app.electrical(i, Request::Graphics(Action::Update));
        return Some(Task::none());
    }
    let mut s = app.electrical_snapshot(i).schematic.settings;
    if name == "AEXYGRID" {
        s.grid.mode = Mode::XY;
    }
    if name == "AEXZONE" {
        s.grid.mode = Mode::X;
    }
    let dialog = matches!(name, "AEXYGRID" | "AEXZONE" | "AELOCATIONBOX" | "AERENUMBERLADDER");
    start_with(
        app,
        i,
        Box::new(ReferenceCmd {
            name,
            q: app.el_queue(i),
            s,
            dialog,
            source: None,
            corner: None,
        }),
    )
}

macro_rules! register {
    ($name:literal) => {
        inventory::submit!(crate::app::commands::AppCommandStart::new(&[$name], |app, _, i| start(
            app, i, $name
        )));
    };
}
register!("AEXYGRID");
register!("AEXZONE");
register!("AEREVISELADDER");
register!("AERENUMBERLADDER");
register!("AELOCATIONBOX");
register!("AELOCATIONSYMBOL");
register!("AECOPYINSTLOC");
register!("AEUPDATEIECTAG");
register!("AELINK");
register!("AEREFARROWFROM");
register!("AEREFARROWTO");
