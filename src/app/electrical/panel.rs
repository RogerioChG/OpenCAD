//! The Electrical Components pallet (`AECOMPONENTVIEW`) on the drawings:
//! reads each drawing's components for the pallet the UI draws
//! (`ui::window::electrical_panel`), keeps the pallet's state per document
//! tab and carries out its actions on the drawing they were drawn for.
//!
//! # Per document
//!
//! The pallet is open or closed for the whole program, and always shows
//! the drawing it is drawn with (the current one). Its filter, grouping,
//! folded branches, chosen branch and chosen component live in the
//! document tab ([`super::TabState`]), so they go with the tab when it
//! closes and never show in another drawing. Every message the pallet
//! sends names the tab id it was drawn for: a state edit lands on that
//! tab; Zoom to and Edit Component bring that tab forward and run there; a
//! message for a tab that has closed is dropped. While a dialog is open
//! (of any drawing) the actions are refused, so they never replace it.
//!
//! # Refresh
//!
//! The rows are read from the drawing when the pallet is drawn and kept
//! until the drawing changes: the cache is keyed by the tab's document
//! generation (a whole document replaced the tab's content) and by a count
//! the post-commit observer below bumps when a closed step (also UNDO and
//! REDO) touched an electrical object. Opening the pallet and drawing it
//! for another drawing than last time read it again.

use std::cell::Cell;
use std::rc::Rc;

use iced::{Element, Task};

use super::{drawing, live, Request};
use crate::app::history::commit_hook::{CommitDelta, CommitObserver};
use crate::app::tab_document::DocumentTab;
use crate::app::{Message, OpenCADStudio};
use crate::ui::dock::{ElectricalPanelKind, PanelId};
use crate::ui::window::electrical_panel::{self as ui, ComponentRow, DocState, ElectricalPanelMsg};

/// The Electrical Components pallet.
pub(in crate::app) const COMPONENTS: PanelId = PanelId::Electrical(ElectricalPanelKind::Components);

/// The Electrical pallets of the whole program: whether each is open, and
/// which drawing the Components pallet was last drawn for.
#[derive(Debug, Default)]
pub(in crate::app) struct Pallets {
    pub(in crate::app) components: bool,
    /// The tab id the pallet was last drawn for: drawn for another, it
    /// reads that drawing again.
    last_doc: Cell<Option<u64>>,
    #[cfg(feature="electrical-project")]
    pub(in crate::app) project: super::project::Host,
    #[cfg(not(feature="electrical-project"))]
    pub(in crate::app) project: ProjectDevelopment,
}

#[cfg(not(feature="electrical-project"))]
#[derive(Debug,Default)]
pub(in crate::app) struct ProjectDevelopment {pub open:bool,pub recents:Vec<String>}

/// The pallet's state of one document tab.
#[derive(Debug, Default)]
pub(in crate::app) struct PanelTab {
    pub(in crate::app) state: DocState,
    /// Closed steps that touched an electrical object of this drawing.
    changes: u64,
}

impl PanelTab {
    /// Read the drawing again the next time the pallet is drawn.
    fn invalidate(&self) {
        self.state.rows.borrow_mut().take();
    }
}

/// The components of `doc`, as the pallet lists them.
pub(in crate::app) fn rows(doc: &document::Document) -> Vec<ComponentRow> {
    drawing::read(doc)
        .schematic
        .components
        .into_iter()
        .map(|c| ComponentRow {
            key: c.key,
            description: c
                .desc
                .iter()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join(" "),
            tag: c.tag,
            family: c.family,
            symbol: c.symbol,
            installation: c.inst,
            location: c.loc,
            manufacturer: c.mfg,
            catalog: c.cat,
        })
        .collect()
}

/// The rows of `tab`'s drawing, read again only when it changed.
fn tab_rows(tab: &DocumentTab) -> Rc<Vec<ComponentRow>> {
    let panel = &tab.electrical.panel;
    panel
        .state
        .rows_at((tab.document_generation, panel.changes), || rows(&tab.scene.session.document))
}

/// Post-commit observer: a closed step that touched an electrical object
/// (or the drawing's tables) makes the pallet read that drawing again.
/// Read-only: it never edits the drawing.
fn observe(app: &mut OpenCADStudio, delta: &CommitDelta) {
    let open = app.palettes.electrical.components;
    let Some(tab) = app.tabs.get_mut(delta.tab).filter(|tab| tab.id == delta.tab_id) else {
        return;
    };
    // A closed pallet reads every drawing again when it opens, so the
    // count need not be exact then: skip the look at the entities.
    let touched = !open
        || delta.structure_changed
        || delta.touched().any(|handle| {
            tab.scene.session.document.get_entity(handle).is_some_and(live::is_electrical)
                || delta.before(handle).is_some_and(|e| live::is_electrical(e))
        });
    if touched {
        let panel = &mut tab.electrical.panel;
        panel.changes = panel.changes.wrapping_add(1);
    }
}

inventory::submit!(CommitObserver { name: "electrical-panel", notify: observe });

impl OpenCADStudio {
    /// The Electrical pallet `kind` drawn for `tab`.
    pub(in crate::app) fn electrical_panel_view<'a>(
        &'a self,
        kind: ElectricalPanelKind,
        tab: &'a DocumentTab,
        width: f32,
        chrome: crate::ui::dock::Chrome,
    ) -> Element<'a, Message> {
        if kind==ElectricalPanelKind::Project {
            #[cfg(feature="electrical-project")]
            return self.electrical_project_view(width,chrome);
            #[cfg(not(feature="electrical-project"))]
            return crate::ui::kit::empty_state(crate::t!("Electrical project integration is under development.").into_owned());
        }
        let panel = &tab.electrical.panel;
        // Drawn for another drawing than last time: read it again, the
        // way the pallet refreshes when it comes to a drawing.
        if self.palettes.electrical.last_doc.replace(Some(tab.id)) != Some(tab.id) {
            panel.invalidate();
        }
        let rows = tab_rows(tab);
        ui::view(kind, tab.id, &rows, &panel.state, width, chrome)
    }

    /// Open or close the Electrical pallet `id` (the dock's open/close
    /// path). Opening reads every drawing again.
    pub(in crate::app) fn set_electrical_panel(&mut self, kind: ElectricalPanelKind, open: bool) {
        match kind {
            ElectricalPanelKind::Project => {
                self.palettes.electrical.project.open=open;
                if open {self.dock_open_at_default(PanelId::Electrical(kind));}
            }
            ElectricalPanelKind::Components => {
                if open {
                    for tab in &self.tabs {
                        tab.electrical.panel.invalidate();
                    }
                    self.palettes.electrical.components = true;
                    self.dock_open_at_default(PanelId::Electrical(kind));
                } else {
                    self.palettes.electrical.components = false;
                }
            }
        }
    }

    /// Whether the Electrical pallet `kind` is open.
    pub(in crate::app) fn electrical_panel_open(&self, kind: ElectricalPanelKind) -> bool {
        match kind {
            ElectricalPanelKind::Project => self.palettes.electrical.project.open,
            ElectricalPanelKind::Components => self.palettes.electrical.components,
        }
    }

    /// A message of the Electrical Components pallet, for the document tab
    /// it was drawn for.
    pub(in crate::app) fn on_electrical_panel(&mut self, msg: ElectricalPanelMsg) -> Task<Message> {
        let doc = msg.doc();
        // The drawing the message was drawn for has closed: nothing to do.
        let Some(j) = self.tabs.iter().position(|tab| tab.id == doc) else {
            return Task::none();
        };
        if self.tabs[j].electrical.panel.state.edit(&msg) {
            return Task::none();
        }
        let (key, edit) = match msg {
            ElectricalPanelMsg::ZoomTo { key, .. } => (key, false),
            ElectricalPanelMsg::Edit { key, .. } => (key, true),
            _ => return Task::none(),
        };
        // The component may have gone since the pallet was drawn.
        let rows = tab_rows(&self.tabs[j]);
        let state = &mut self.tabs[j].electrical.panel.state;
        state.retain_selection(&rows);
        if !rows.iter().any(|row| row.key == key) {
            self.el_error(crate::t!("That component is no longer in the drawing."));
            return Task::none();
        }
        state.selected = Some(key);
        // A dialog is open (of this drawing or another one): the pallet
        // stays clickable under it, but its actions would take the dialog's
        // place (there is one dialog for the whole program) or switch the
        // drawing under it, and its values would be lost. Refuse instead.
        if self.plugins.plugin_dialog_state.is_some() || self.active_modal.is_some() {
            self.el_error(crate::t!("Finish or cancel the open dialog first."));
            return Task::none();
        }
        // The action runs on the drawing that owns the component, brought
        // forward so its result is seen.
        let mut task = Task::none();
        if j != self.active_tab {
            task = self.update(Message::Tab(crate::ui::messages::TabMsg::Switch(j)));
            if self.active_tab != j || self.tabs.get(j).is_none_or(|tab| tab.id != doc) {
                return task;
            }
        }
        if !edit {
            self.electrical(j, Request::ZoomTo(key));
        } else if self.tabs[j].active_cmd.is_some() {
            self.el_error(crate::t!("Finish the current command first"));
        } else {
            self.electrical(j, Request::EditDialog(key));
        }
        task
    }
}

/// AECOMPONENTVIEW: open the Electrical Components pallet.
fn start_component_view(app: &mut OpenCADStudio, text: &str, _i: usize) -> Option<Task<Message>> {
    let open = app.dock_set_open(COMPONENTS, true);
    let raise = app.raise_pallet_window(COMPONENTS).unwrap_or_else(Task::none);
    Some(Task::batch([open, raise, app.finish_dispatch(text)]))
}

inventory::submit!(crate::app::commands::AppCommandStart {
    names: &["AECOMPONENTVIEW"],
    start: start_component_view,
});

#[cfg(test)]
mod tests;
