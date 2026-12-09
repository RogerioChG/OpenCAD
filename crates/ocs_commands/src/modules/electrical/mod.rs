// The Electrical tab: control schematics in the manner of AutoCAD
// Electrical — ladders, the icon menu of schematic symbols, wires and wire
// numbers, component tags and cross-references, reports and the audit. The
// commands keep AutoCAD Electrical's names (AELADDER, AECOMPONENT, AEWIRE,
// ...) and are carried out by `app::electrical`; the rules live in the
// `ocs_electrical` engine crate.

use std::sync::OnceLock;

use crate::modules::{CadModule, IconKind, ModuleEvent, RibbonGroup, RibbonItem, ToolDef};

pub struct ElectricalModule;

macro_rules! icon {
    ($name:literal) => {
        IconKind::Svg(include_bytes!(concat!("../../../../../assets/icons/electrical/", $name, ".svg")))
    };
}

fn def(id: &'static str, label: &'static str, icon: IconKind) -> ToolDef {
    ToolDef { id, label, icon, event: ModuleEvent::Command(id.to_string()) }
}

/// Every command of the tab, for the command line's completion and help.
pub const COMMANDS: &[&str] = &[
    "AEPROPERTIES",
    "AECOMPONENT",
    "AERELAYMENU",
    "AEPUSHBUTTONSMENU",
    "AESELECTORSWITCHMENU",
    "AELIMITSWITCHMENU",
    "AEPILOTLIGHTSMENU",
    "AETERMINALMENU",
    "AEEDITCOMPONENT",
    "AEERASECOMP",
    "AERETAG",
    "AETOGGLENONC",
    "AEFIXTAG",
    "AEXREF",
    "AEWIRE",
    "AEWIRENO",
    "AELADDER",
    "AERUNG",
    "AEDOTTEE",
    "AEMULTIBUS",
    "AESOURCE",
    "AEDESTINATION",
    "AEUPDATESIGREF",
    "AEEDITWIRENO",
    "AEFIXWIRENO",
    "AEERASEWIRENUM",
    "AESCHEMATICREPORT",
    "AEMISSINGCATREPORT",
    "AEAUDIT",
];

inventory::submit!(crate::command::CommandRegistration { names: COMMANDS });

impl CadModule for ElectricalModule {
    fn id(&self) -> &'static str {
        "electrical"
    }

    fn title(&self) -> &'static str {
        "Electrical"
    }

    fn ribbon_groups(&self) -> &[RibbonGroup] {
        static GROUPS: OnceLock<Vec<RibbonGroup>> = OnceLock::new();
        GROUPS.get_or_init(|| {
            vec![
                RibbonGroup {
                    title: "Project",
                    tools: vec![RibbonItem::LargeTool(def("AEPROPERTIES", "Drawing Properties", icon!("properties")))],
                },
                RibbonGroup {
                    title: "Insert Components",
                    tools: vec![
                        RibbonItem::LargeTool(def("AECOMPONENT", "Icon Menu", icon!("component"))),
                        RibbonItem::ToolGrid {
                            columns: vec![
                                vec![def("AERELAYMENU", "Relays", icon!("relay")), def("AEPUSHBUTTONSMENU", "Push Buttons", icon!("pushbutton"))],
                                vec![def("AESELECTORSWITCHMENU", "Selector Switches", icon!("selector")), def("AELIMITSWITCHMENU", "Limit Switches", icon!("limit"))],
                                vec![def("AEPILOTLIGHTSMENU", "Pilot Lights", icon!("pilot")), def("AETERMINALMENU", "Terminals", icon!("terminal"))],
                            ],
                        },
                    ],
                },
                RibbonGroup {
                    title: "Edit Components",
                    tools: vec![
                        RibbonItem::LargeTool(def("AEEDITCOMPONENT", "Edit Component", icon!("edit_component"))),
                        RibbonItem::LabeledTool(def("AEERASECOMP", "Delete Component", icon!("erase_component"))),
                        RibbonItem::LabeledTool(def("AERETAG", "Retag Components", icon!("retag"))),
                        RibbonItem::LabeledTool(def("AETOGGLENONC", "Toggle NO/NC", icon!("toggle_nonc"))),
                        RibbonItem::LabeledTool(def("AEFIXTAG", "Fix/UnFix Tag", icon!("retag"))),
                        RibbonItem::LargeTool(def("AEXREF", "Cross-Reference", icon!("xref"))),
                    ],
                },
                RibbonGroup {
                    title: "Insert Wires/Wire Numbers",
                    tools: vec![
                        RibbonItem::LargeTool(def("AEWIRE", "Wire", icon!("wire"))),
                        RibbonItem::LargeTool(def("AEWIRENO", "Wire Numbers", icon!("wireno"))),
                        RibbonItem::LargeTool(def("AELADDER", "Insert Ladder", icon!("ladder"))),
                        RibbonItem::LabeledTool(def("AEDOTTEE", "Dot Tee Markers", icon!("dot_tee"))),
                        RibbonItem::LargeTool(def("AEMULTIBUS", "Multiple Bus", icon!("multibus"))),
                        RibbonItem::ToolGrid {
                            columns: vec![vec![
                                def("AESOURCE", "Source Arrow", icon!("signal_source")),
                                def("AEDESTINATION", "Destination Arrow", icon!("signal_destination")),
                                def("AEUPDATESIGREF", "Update Signal References", icon!("update_signals")),
                            ]],
                        },
                    ],
                },
                RibbonGroup {
                    title: "Edit Wires/Wire Numbers",
                    tools: vec![
                        RibbonItem::LabeledTool(def("AEEDITWIRENO", "Edit Wire Number", icon!("edit_wireno"))),
                        RibbonItem::LabeledTool(def("AEFIXWIRENO", "Fix Wire Numbers", icon!("wire_numbers_settings"))),
                        RibbonItem::LabeledTool(def("AEERASEWIRENUM", "Delete Wire Numbers", icon!("erase_wireno"))),
                        RibbonItem::LabeledTool(def("AERUNG", "Add Rung", icon!("rung"))),
                    ],
                },
                RibbonGroup {
                    title: "Reports",
                    tools: vec![
                        RibbonItem::LargeTool(def("AESCHEMATICREPORT", "Schematic Reports", icon!("report"))),
                        RibbonItem::LabeledTool(def("AEMISSINGCATREPORT", "Missing Catalog", icon!("missing_catalog"))),
                        RibbonItem::LargeTool(def("AEAUDIT", "Electrical Audit", icon!("audit"))),
                    ],
                },
            ]
        })
    }
}
