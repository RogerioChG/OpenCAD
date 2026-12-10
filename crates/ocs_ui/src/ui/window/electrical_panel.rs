//! The Electrical Components pallet (AECOMPONENTVIEW): the electrical
//! components of the current drawing as a tree — by installation and
//! location, or by family — over the list of the components of the chosen
//! branch, with a filter field and a context menu (Zoom to, Edit
//! Component). It plays the part of the Location View and Components tabs
//! of AutoCAD Electrical's Project Manager for one drawing.
//!
//! The pallet only draws what it is given: `app::electrical::panel` reads
//! the drawing into [`ComponentRow`]s and keeps one [`DocState`] per
//! document tab, so the filter, the folded branches and the selection of
//! one drawing never show in another. Every message names the document tab
//! it was drawn for: the application applies it to that tab (an action on
//! a component brings that tab forward first) and drops it when the tab is
//! gone.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::HashSet;
use std::rc::Rc;

use iced::widget::{column, container};
use iced::{Element, Length};

use crate::ui::dock::{ElectricalPanelKind, PanelId};
use crate::ui::kit;
use crate::ui::message::Message;

/// One electrical component as the pallet lists it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ComponentRow {
    /// The component's block reference handle.
    pub key: u64,
    pub tag: String,
    /// Family code (`CR`, `PB`, `LT`).
    pub family: String,
    /// Block name (`HCR1`).
    pub symbol: String,
    /// The description lines that are not empty, joined by spaces.
    pub description: String,
    pub installation: String,
    pub location: String,
    pub manufacturer: String,
    pub catalog: String,
}

impl ComponentRow {
    /// Whether the row matches `query` (lower case, trimmed): its tag,
    /// description, symbol, family, installation, location, manufacturer
    /// or catalog contains it.
    fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || [
                &self.tag,
                &self.description,
                &self.symbol,
                &self.family,
                &self.installation,
                &self.location,
                &self.manufacturer,
                &self.catalog,
            ]
            .iter()
            .any(|field| field.to_lowercase().contains(query))
    }
}

/// How the tree groups the components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroupBy {
    /// Installation, then location (AutoCAD Electrical's Location View).
    #[default]
    Location,
    /// Family code.
    Family,
}

/// A branch of the tree. Empty codes are a branch of their own (shown as
/// "(unassigned)").
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Node {
    Installation(String),
    Location { installation: String, location: String },
    Family(String),
}

impl Node {
    /// Whether `row` belongs to this branch.
    pub fn contains(&self, row: &ComponentRow) -> bool {
        match self {
            Node::Installation(inst) => row.installation == *inst,
            Node::Location {
                installation,
                location,
            } => row.installation == *installation && row.location == *location,
            Node::Family(family) => row.family == *family,
        }
    }

    /// Whether the branch belongs to the tree `group_by` draws.
    fn grouped_by(&self, group_by: GroupBy) -> bool {
        matches!(
            (self, group_by),
            (Node::Installation(_) | Node::Location { .. }, GroupBy::Location)
                | (Node::Family(_), GroupBy::Family)
        )
    }
}

/// What the cached rows were read at: the owner's mark of the drawing's
/// content (for the application, the document generation and a count of
/// the closed steps that touched electrical objects).
pub type Revision = (u64, u64);

/// The pallet's state of one drawing.
#[derive(Debug, Default)]
pub struct DocState {
    pub filter: String,
    pub group_by: GroupBy,
    /// Folded branches (every branch starts open).
    pub folded: HashSet<Node>,
    /// The chosen branch: the list shows its components; `None` = all.
    pub node: Option<Node>,
    /// The chosen component.
    pub selected: Option<u64>,
    /// The rows read from the drawing, and the drawing revision they were
    /// read at; read again when the drawing changes.
    pub rows: RefCell<Option<(Revision, Rc<Vec<ComponentRow>>)>>,
}

impl DocState {
    /// The cached rows if they were read at `revision`, else the ones
    /// `read` gives, kept for that revision.
    pub fn rows_at(
        &self,
        revision: Revision,
        read: impl FnOnce() -> Vec<ComponentRow>,
    ) -> Rc<Vec<ComponentRow>> {
        let mut cache = self.rows.borrow_mut();
        match cache.as_ref() {
            Some((at, rows)) if *at == revision => rows.clone(),
            _ => {
                let rows = Rc::new(read());
                *cache = Some((revision, rows.clone()));
                rows
            }
        }
    }

    /// Apply a state edit of `msg` (anything but the actions on a
    /// component). Returns whether it was one.
    pub fn edit(&mut self, msg: &ElectricalPanelMsg) -> bool {
        match msg {
            ElectricalPanelMsg::Filter { text, .. } => self.filter = text.clone(),
            ElectricalPanelMsg::GroupBy { group_by, .. } => {
                self.group_by = *group_by;
                // A branch of the other tree chooses nothing here.
                if self.node.as_ref().is_some_and(|n| !n.grouped_by(*group_by)) {
                    self.node = None;
                }
            }
            ElectricalPanelMsg::Fold { node, .. } => {
                if !self.folded.remove(node) {
                    self.folded.insert(node.clone());
                }
            }
            ElectricalPanelMsg::ChooseNode { node, .. } => self.node = node.clone(),
            ElectricalPanelMsg::Select { key, .. } => self.selected = Some(*key),
            ElectricalPanelMsg::ZoomTo { .. } | ElectricalPanelMsg::Edit { .. } => return false,
        }
        true
    }

    /// Forget a chosen component that the drawing no longer has.
    pub fn retain_selection(&mut self, rows: &[ComponentRow]) {
        if self
            .selected
            .is_some_and(|key| !rows.iter().any(|row| row.key == key))
        {
            self.selected = None;
        }
    }
}

/// What the pallet sends. `doc` is the id of the document tab it was drawn
/// for.
#[derive(Debug, Clone, PartialEq)]
pub enum ElectricalPanelMsg {
    Filter { doc: u64, text: String },
    GroupBy { doc: u64, group_by: GroupBy },
    /// Fold or unfold a branch.
    Fold { doc: u64, node: Node },
    /// Choose a branch (`None`: every component).
    ChooseNode { doc: u64, node: Option<Node> },
    /// Choose a component in the list.
    Select { doc: u64, key: u64 },
    /// Zoom to a component and select it (context menu, double click).
    ZoomTo { doc: u64, key: u64 },
    /// Edit a component (AEEDITCOMPONENT's dialog).
    Edit { doc: u64, key: u64 },
}

impl ElectricalPanelMsg {
    /// The document tab the message was drawn for.
    pub fn doc(&self) -> u64 {
        match self {
            ElectricalPanelMsg::Filter { doc, .. }
            | ElectricalPanelMsg::GroupBy { doc, .. }
            | ElectricalPanelMsg::Fold { doc, .. }
            | ElectricalPanelMsg::ChooseNode { doc, .. }
            | ElectricalPanelMsg::Select { doc, .. }
            | ElectricalPanelMsg::ZoomTo { doc, .. }
            | ElectricalPanelMsg::Edit { doc, .. } => *doc,
        }
    }
}

fn msg(m: ElectricalPanelMsg) -> Message {
    Message::ElectricalPanel(m)
}

/// One branch of the tree as it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    pub node: Node,
    /// Its code (empty: unassigned).
    pub label: String,
    pub depth: u16,
    /// How many of the filtered components it holds.
    pub count: usize,
    /// Whether it has branches under it (installations do).
    pub has_children: bool,
    pub open: bool,
}

/// The components that pass the filter, in tag order.
pub fn filtered<'r>(rows: &'r [ComponentRow], filter: &str) -> Vec<&'r ComponentRow> {
    let query = filter.trim().to_lowercase();
    let mut out: Vec<&ComponentRow> = rows.iter().filter(|r| r.matches(&query)).collect();
    out.sort_by(|a, b| {
        a.tag
            .to_lowercase()
            .cmp(&b.tag.to_lowercase())
            .then_with(|| a.key.cmp(&b.key))
    });
    out
}

/// The tree's branches, top to bottom, of the filtered components: those
/// under a folded branch are left out.
pub fn branches(rows: &[&ComponentRow], state: &DocState) -> Vec<Branch> {
    let mut out = Vec::new();
    match state.group_by {
        GroupBy::Location => {
            let mut tree: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
            for row in rows {
                *tree
                    .entry(row.installation.as_str())
                    .or_default()
                    .entry(row.location.as_str())
                    .or_default() += 1;
            }
            for (inst, locations) in tree {
                let node = Node::Installation(inst.to_string());
                let open = !state.folded.contains(&node);
                out.push(Branch {
                    node,
                    label: inst.to_string(),
                    depth: 0,
                    count: locations.values().sum(),
                    has_children: true,
                    open,
                });
                if open {
                    for (loc, count) in locations {
                        out.push(Branch {
                            node: Node::Location {
                                installation: inst.to_string(),
                                location: loc.to_string(),
                            },
                            label: loc.to_string(),
                            depth: 1,
                            count,
                            has_children: false,
                            open: false,
                        });
                    }
                }
            }
        }
        GroupBy::Family => {
            let mut families: BTreeMap<&str, usize> = BTreeMap::new();
            for row in rows {
                *families.entry(row.family.as_str()).or_default() += 1;
            }
            for (family, count) in families {
                out.push(Branch {
                    node: Node::Family(family.to_string()),
                    label: family.to_string(),
                    depth: 0,
                    count,
                    has_children: false,
                    open: false,
                });
            }
        }
    }
    out
}

/// The list: the filtered components of the chosen branch.
pub fn listed<'r>(rows: &[&'r ComponentRow], state: &DocState) -> Vec<&'r ComponentRow> {
    rows.iter()
        .copied()
        .filter(|row| state.node.as_ref().is_none_or(|node| node.contains(row)))
        .collect()
}

/// A branch's code, or "(unassigned)".
fn code_label(code: &str) -> String {
    if code.is_empty() {
        crate::t!("(unassigned)").into_owned()
    } else {
        code.to_string()
    }
}

/// The context menu of a component row.
fn row_menu(doc: u64, key: u64) -> Element<'static, Message> {
    use crate::ui::kit::menu::Item;
    kit::menu::view(vec![
        Item::new(
            crate::t!("Zoom to").into_owned(),
            msg(ElectricalPanelMsg::ZoomTo { doc, key }),
        ),
        Item::new(
            crate::t!("Edit Component").into_owned(),
            msg(ElectricalPanelMsg::Edit { doc, key }),
        ),
    ])
}

/// The pallet of kind `kind` for document tab `doc`: `rows` are the
/// drawing's components, `state` the pallet's state of that drawing.
pub fn view<'a>(
    kind: ElectricalPanelKind,
    doc: u64,
    rows: &[ComponentRow],
    state: &'a DocState,
    width: f32,
    chrome: crate::ui::dock::Chrome,
) -> Element<'a, Message> {
    let id = PanelId::Electrical(kind);
    let title_bar = crate::ui::dock::title_bar(id, crate::t!(id.title()).into_owned(), chrome);
    let filter = kit::band(kit::search_field(
        &crate::t!("Filter components"),
        &state.filter,
        move |text| msg(ElectricalPanelMsg::Filter { doc, text }),
    ));
    let group_tabs = kit::tabs(
        vec![
            (
                crate::t!("By Location").into_owned(),
                msg(ElectricalPanelMsg::GroupBy {
                    doc,
                    group_by: GroupBy::Location,
                }),
            ),
            (
                crate::t!("By Family").into_owned(),
                msg(ElectricalPanelMsg::GroupBy {
                    doc,
                    group_by: GroupBy::Family,
                }),
            ),
        ],
        match state.group_by {
            GroupBy::Location => 0,
            GroupBy::Family => 1,
        },
    );
    if rows.is_empty() {
        let body = column![
            filter,
            group_tabs,
            kit::empty_state(crate::t!("No electrical components in this drawing.").into_owned())
        ];
        return kit::palette(title_bar, body, width);
    }

    let shown = filtered(rows, &state.filter);
    // The tree: every component, then the branches.
    let mut tree = column![
        kit::tree_row(crate::t!("All Components").into_owned())
            .icon(crate::ui::icons::semantic(id.icon(), crate::ui::style::kit_metrics::ROW_ICON))
            .trailing(kit::number_cell(shown.len().to_string()))
            .selected(state.node.is_none())
            .on_press(msg(ElectricalPanelMsg::ChooseNode { doc, node: None }))
            .view()
    ];
    for branch in branches(&shown, state) {
        let mut row = kit::tree_row(code_label(&branch.label))
            .depth(branch.depth + 1)
            .trailing(kit::number_cell(branch.count.to_string()))
            .selected(state.node.as_ref() == Some(&branch.node))
            .on_press(msg(ElectricalPanelMsg::ChooseNode {
                doc,
                node: Some(branch.node.clone()),
            }));
        row = if branch.has_children {
            row.fold(
                branch.open,
                msg(ElectricalPanelMsg::Fold {
                    doc,
                    node: branch.node.clone(),
                }),
            )
        } else {
            row.caret_room()
        };
        tree = tree.push(row.view());
    }

    // The list of the chosen branch.
    let tag_w = Length::Fixed(90.0);
    let symbol_w = Length::Fixed(72.0);
    let header = kit::column_header(vec![
        kit::column(crate::tr!("electrical-panel", "col-tag"), tag_w),
        kit::column(crate::t!("Description").into_owned(), Length::Fill),
        kit::column(crate::t!("Symbol").into_owned(), symbol_w),
    ]);
    let listed = listed(&shown, state);
    let mut list = column![];
    for row in &listed {
        let key = row.key;
        let line = kit::list_row(vec![
            (kit::text_cell(row.tag.clone(), row.tag.is_empty()), tag_w),
            (kit::text_cell(row.description.clone(), true), Length::Fill),
            (kit::text_cell(row.symbol.clone(), true), symbol_w),
        ])
        .selected(state.selected == Some(key))
        .on_press(msg(ElectricalPanelMsg::Select { doc, key }))
        .on_double_click(msg(ElectricalPanelMsg::ZoomTo { doc, key }))
        .view();
        list = list.push(iced_aw::ContextMenu::new(line, move || row_menu(doc, key)));
    }
    let list: Element<'a, Message> = if listed.is_empty() {
        kit::empty_state(crate::t!("No components match the filter.").into_owned())
    } else {
        kit::scroll_area(list)
    };
    let footer = kit::footer(kit::footer_text(crate::t!(
        "%{shown} of %{total} component(s)",
        shown = listed.len(),
        total = rows.len()
    )));
    let body = column![
        filter,
        group_tabs,
        container(kit::scroll_area(tree)).height(Length::FillPortion(2)),
        header,
        container(list).height(Length::FillPortion(3)),
        footer,
    ];
    kit::palette(title_bar, body, width)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: u64, tag: &str, family: &str, inst: &str, loc: &str) -> ComponentRow {
        ComponentRow {
            key,
            tag: tag.into(),
            family: family.into(),
            symbol: format!("H{family}1"),
            // No letter pair of any tag or family ("cr", "pb", "lt") in it.
            description: format!("{tag} part"),
            installation: inst.into(),
            location: loc.into(),
            ..Default::default()
        }
    }

    fn sample() -> Vec<ComponentRow> {
        let mut light = row(4, "LT104", "LT", "", "");
        light.description = "PUMP RUNNING".into();
        vec![
            row(1, "CR101", "CR", "PLANT", "MCC1"),
            row(2, "PB102", "PB", "PLANT", "DESK"),
            row(3, "CR103", "CR", "PLANT", "MCC1"),
            light,
        ]
    }

    #[test]
    fn a_description_match_is_kept_even_when_the_tag_and_family_do_not_match() {
        let mut rows = sample();
        let pb = rows.iter_mut().find(|r| r.key == 2).unwrap();
        pb.description = "description".into();
        let shown = filtered(&rows, " cr ");
        let mut keys: Vec<_> = shown.iter().map(|r| r.key).collect();
        keys.sort_unstable();
        assert_eq!(keys, vec![1, 2, 3], "description contains cr and must remain searchable");
    }

    #[test]
    fn the_tree_groups_by_installation_and_location() {
        let rows = sample();
        let state = DocState::default();
        let shown = filtered(&rows, "");
        let tree = branches(&shown, &state);
        let labels: Vec<(u16, &str, usize)> =
            tree.iter().map(|b| (b.depth, b.label.as_str(), b.count)).collect();
        assert_eq!(
            labels,
            vec![(0, "", 1), (1, "", 1), (0, "PLANT", 3), (1, "DESK", 1), (1, "MCC1", 2)]
        );
    }

    #[test]
    fn a_folded_installation_hides_its_locations() {
        let rows = sample();
        let mut state = DocState::default();
        state.edit(&ElectricalPanelMsg::Fold {
            doc: 1,
            node: Node::Installation("PLANT".into()),
        });
        let shown = filtered(&rows, "");
        let tree = branches(&shown, &state);
        assert_eq!(tree.len(), 3);
        assert!(!tree[2].open);
    }

    #[test]
    fn the_filter_and_the_chosen_branch_narrow_the_list() {
        let rows = sample();
        let mut state = DocState::default();
        state.edit(&ElectricalPanelMsg::Filter {
            doc: 1,
            text: " cr".into(),
        });
        let shown = filtered(&rows, &state.filter);
        assert_eq!(shown.iter().map(|r| r.key).collect::<Vec<_>>(), vec![1, 3]);
        // The description is searched too: only LT104's says "pump".
        let shown = filtered(&rows, "Pump ");
        assert_eq!(shown.iter().map(|r| r.key).collect::<Vec<_>>(), vec![4]);
        state.filter.clear();
        state.edit(&ElectricalPanelMsg::ChooseNode {
            doc: 1,
            node: Some(Node::Location {
                installation: "PLANT".into(),
                location: "DESK".into(),
            }),
        });
        let shown = filtered(&rows, &state.filter);
        assert_eq!(listed(&shown, &state).iter().map(|r| r.key).collect::<Vec<_>>(), vec![2]);
        // By family: the location branch no longer applies.
        state.edit(&ElectricalPanelMsg::GroupBy {
            doc: 1,
            group_by: GroupBy::Family,
        });
        assert_eq!(state.node, None);
        let tree = branches(&shown, &state);
        let families: Vec<&str> = tree.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(families, vec!["CR", "LT", "PB"]);
    }

    #[test]
    fn rows_are_read_again_only_when_the_revision_changes() {
        let state = DocState::default();
        let mut reads = 0;
        let first = state.rows_at((0, 5), || {
            reads += 1;
            sample()
        });
        let again = state.rows_at((0, 5), || {
            reads += 1;
            Vec::new()
        });
        assert!(Rc::ptr_eq(&first, &again));
        let changed = state.rows_at((0, 6), || {
            reads += 1;
            Vec::new()
        });
        assert!(changed.is_empty());
        assert_eq!(reads, 2);
    }

    #[test]
    fn a_selection_the_drawing_lost_is_dropped() {
        let mut state = DocState::default();
        state.edit(&ElectricalPanelMsg::Select { doc: 1, key: 9 });
        state.retain_selection(&sample());
        assert_eq!(state.selected, None);
        state.edit(&ElectricalPanelMsg::Select { doc: 1, key: 2 });
        state.retain_selection(&sample());
        assert_eq!(state.selected, Some(2));
        assert!(!state.edit(&ElectricalPanelMsg::ZoomTo { doc: 1, key: 2 }));
    }

    /// The pallet draws its tree, list and footer without a panic, and a
    /// click on a row chooses that component of that drawing.
    #[test]
    fn the_pallet_renders_and_chooses_a_component() {
        use iced_test::simulator::Simulator;
        let rows = sample();
        let state = DocState::default();
        let mut ui = Simulator::with_size(
            iced::Settings::default(),
            (320.0, 600.0),
            view(
                ElectricalPanelKind::Components,
                42,
                &rows,
                &state,
                320.0,
                crate::ui::dock::Chrome::default(),
            ),
        );
        ui.find("PLANT").expect("the installation");
        ui.find("MCC1").expect("the location");
        ui.find("4 of 4 component(s)").expect("the footer");
        ui.click("PB102").expect("a component");
        let messages: Vec<_> = ui.into_messages().collect();
        assert!(
            messages.iter().any(|m| matches!(
                m,
                Message::ElectricalPanel(ElectricalPanelMsg::Select { doc: 42, key: 2 })
            )),
            "{messages:?}"
        );
        // An empty drawing shows its note instead.
        let ui = Simulator::with_size(
            iced::Settings::default(),
            (320.0, 400.0),
            view(
                ElectricalPanelKind::Components,
                42,
                &[],
                &state,
                320.0,
                crate::ui::dock::Chrome::default(),
            ),
        );
        drop(ui);
    }
}
