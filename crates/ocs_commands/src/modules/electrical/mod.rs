// A guia Elétrica: esquemas de comando à maneira do AutoCAD
// Electrical — escadas, o menu de ícones de símbolos esquemáticos, fios e números
// de fio, tags de componente e referências cruzadas, relatórios e a auditoria. Os
// comandos mantêm os nomes do AutoCAD Electrical (AELADDER, AECOMPONENT, AEWIRE,
// ...) e são executados por `app::electrical`; as regras ficam no crate do motor
// `ocs_electrical`.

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

/// Todos os comandos da guia, para o autocompletar e a ajuda da linha de comando.
pub const COMMANDS: &[&str] = &[
    "AEPROJECT","AENEWPROJECT","AEOPENPROJECT","AECLOSEPROJECT","AEPROJECTPROPERTIES",
    "AEADDDRAWINGS","AEADDCURRENT","AENEWSHEET","AESHEETPROPERTIES","AEMOVESHEETUP","AEMOVESHEETDOWN","AEREMOVESHEET","AEPREV","AENEXT",
    "AESAVEPROJECT","AEREBUILDINDEX","AEPROJUPDATE","AEUTILITIES","AESETUPTITLEBLOCK","AEUPDATETITLEBLOCK",
    "AECOPYPROJECT","AEZIPPROJECT","AEDELETEPROJECT","AEIMPORTPROJECT","AEIMPORTWDP","AEEXPORTWDP","AESURF","AESURFCONT",
    "AEPLANFUNCTION","AEPLACEFUNCTION","AEUNPLACEFUNCTION","AEPROJECTUNDO","AEPROJECTREDO",
    "AEPROPERTIES",
    "AECOMPONENTVIEW",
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
    "AEWIRETYPE",
    "AESYNCWIRETYPE",
    "AELIVEUPDATE",
    "AECONVERTWIRETYPE",
    "AEWIRECOLORLABEL",
    "AEWIRESIZEMARK",
    "AEWIRENO",
    "AELADDER",
    "AERUNG",
    "AEXYGRID", "AEXZONE", "AEREVISELADDER", "AERENUMBERLADDER", "AELOCATIONBOX", "AELOCATIONSYMBOL", "AECOPYINSTLOC", "AEUPDATEIECTAG", "AELINK", "AEREFARROWFROM", "AEREFARROWTO",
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
    // Interno (sem botão na faixa de opções): dá a todo objeto elétrico um ID estável.
    "AEASSIGNIDS",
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
                    tools: vec![
                        RibbonItem::LargeTool(def("AEPROJECT", "Project Manager", IconKind::Svg(include_bytes!("../../../../../assets/icons/sheetset.svg")))),
                        RibbonItem::LabeledTool(def("AENEWPROJECT", "New Project", icon!("properties"))),
                        RibbonItem::LabeledTool(def("AEOPENPROJECT", "Open Project", icon!("properties"))),
                        RibbonItem::LabeledTool(def("AEPROJECTPROPERTIES", "Project Properties", icon!("properties"))),
                        RibbonItem::LargeTool(def("AEPROPERTIES", "Drawing Properties", icon!("properties"))),
                        RibbonItem::LargeTool(def("AECOMPONENTVIEW", "Components", icon!("component_view"))),
                    ],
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
                        RibbonItem::LabeledTool(def("AEWIRETYPE", "Create/Edit Wire Type", icon!("wire_numbers_settings"))),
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
                        RibbonItem::LabeledTool(def("AECONVERTWIRETYPE", "Change/Convert Wire Type", icon!("wire"))),
                        RibbonItem::LabeledTool(def("AESYNCWIRETYPE", "Synchronize Wire Types", icon!("sync_wire_type"))),
                        RibbonItem::LabeledTool(def("AELIVEUPDATE", "Apply Electrical Updates", icon!("wire_numbers_settings"))),
                        RibbonItem::LabeledTool(def("AEWIRECOLORLABEL", "Wire Color/Gauge Labels", icon!("edit_wireno"))),
                        RibbonItem::LabeledTool(def("AEWIRESIZEMARK", "Wire Size Mark", icon!("edit_wireno"))),
                        RibbonItem::LabeledTool(def("AERUNG", "Add Rung", icon!("rung"))),
                    ],
                },
                RibbonGroup {
                    title: "Graphical References",
                    tools: vec![RibbonItem::ToolGrid {
                        columns: vec![
                            vec![def("AEXYGRID", "XY Grid", icon!("xygrid")), def("AEXZONE", "X Zones", icon!("xzone"))],
                            vec![def("AEREVISELADDER", "Revise Ladder", icon!("reviseladder")), def("AERENUMBERLADDER", "Renumber Ladders", icon!("renumberladder"))],
                        ],
                    }],
                },
                RibbonGroup {
                    title: "IEC Designations",
                    tools: vec![RibbonItem::ToolGrid {
                        columns: vec![
                            vec![def("AELOCATIONBOX", "Location Box", icon!("locationbox")), def("AELOCATIONSYMBOL", "Location Symbol", icon!("locationsymbol"))],
                            vec![def("AECOPYINSTLOC", "Copy Installation/Location", icon!("copyinstloc")), def("AEUPDATEIECTAG", "Update IEC Tags", icon!("updateiectag"))],
                            vec![def("AELINK", "Link Components", icon!("link")), def("AEREFARROWFROM", "Reference Arrow From", icon!("refarrowfrom")), def("AEREFARROWTO", "Reference Arrow To", icon!("refarrowto"))],
                        ],
                    }],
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

#[cfg(test)]
mod reference_tests {
    use super::*;

    #[test]
    fn electrical_live_buttons_help_and_icons() {
        let groups = ElectricalModule.ribbon_groups();
        for name in ["AESYNCWIRETYPE", "AELIVEUPDATE"] {
            assert_eq!(COMMANDS.iter().filter(|c| **c == name).count(), 1);
            let page = crate::help::lookup(name).unwrap();
            assert_ne!(page.source("pt-BR"), page.source("en-US"));
            let buttons: Vec<_> = groups.iter().flat_map(|group| &group.tools).filter_map(|item| {
                match item {
                    RibbonItem::LabeledTool(button) if button.id == name => Some(button),
                    _ => None,
                }
            }).collect();
            let [button] = buttons.as_slice() else { panic!("{name}") };
            assert!(matches!(&button.event, ModuleEvent::Command(cmd) if cmd == name));
            let IconKind::Svg(bytes) = button.icon else { panic!("{name}") };
            assert!(!std::str::from_utf8(bytes).unwrap().contains("<circle"));
        }
    }

    #[test]
    fn electrical_reference_buttons_help_and_icons() {
        let groups = ElectricalModule.ribbon_groups();
        for name in ["AEXYGRID", "AEXZONE", "AEREVISELADDER", "AERENUMBERLADDER", "AELOCATIONBOX", "AELOCATIONSYMBOL", "AECOPYINSTLOC", "AEUPDATEIECTAG", "AELINK", "AEREFARROWFROM", "AEREFARROWTO"] {
            assert_eq!(COMMANDS.iter().filter(|c| **c == name).count(), 1);
            let page = crate::help::lookup(name).unwrap();
            assert_ne!(page.source("pt-BR"), page.source("en-US"));
            let buttons: Vec<_> = groups.iter().flat_map(|group| &group.tools).filter_map(|item| {
                if let RibbonItem::ToolGrid {columns} = item { Some(columns.iter().flatten()) } else { None }
            }).flatten().filter(|button|button.id==name).collect();
            let [button] = buttons.as_slice() else { panic!("{name}") };
            assert!(matches!(&button.event,ModuleEvent::Command(cmd) if cmd==name));
            let IconKind::Svg(bytes) = button.icon else { panic!("{name}") };
            let svg=std::str::from_utf8(bytes).unwrap();
            assert!(svg.contains("<path"));
            for part in svg.split('<').skip(1) {
                let tag=part.trim_start_matches('/').split([' ', '>']).next().unwrap();
                assert!(matches!(tag, "svg"|"path"|"g"|"mask"|"clipPath"|"defs"),"{name} {tag}");
            }
        }
    }
}
