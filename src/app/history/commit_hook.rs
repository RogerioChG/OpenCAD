//! Post-commit hook: internal (Rust) observers that learn, after a history
//! step closed, which entities it added, modified and removed on which
//! drawing.
//!
//! # Life cycle
//!
//! 1. **Record.** Every new undo entry goes through
//!    [`OpenCADStudio::push_undo_entry`]; [`OpenCADStudio::note_commit`]
//!    copies the entry's entity changes (handle + kind, plus the shared
//!    before-image of what was modified or removed — an `Arc` clone, never a
//!    deep copy) into the tab's [`CommitQueue`]. UNDO and REDO record the
//!    entries they replay through [`OpenCADStudio::note_history_replay`].
//! 2. **Dispatch.** At the message boundary, after
//!    [`OpenCADStudio::finish_all_pending_history`] closed every scope it
//!    may close, [`OpenCADStudio::dispatch_commit_observers`] hands each
//!    tab's coalesced delta to every registered [`CommitObserver`]. A tab
//!    whose history scope is still open (a plugin scope, a grouping command,
//!    a held group, a node-graph evaluation) keeps its notice until the
//!    scope closes: observers never run *during* a commit.
//!
//! # Undo / redo
//!
//! UNDO and REDO deliver their delta too, with [`CommitOrigin::Undo`] or
//! [`CommitOrigin::Redo`], so caches (a connectivity index, a cross-reference
//! table) can follow the restored state. Observers must NOT edit the drawing
//! for those origins: whatever an observer derived from the original edit
//! was fused into that edit's step (see below), so the replay already
//! restores it; an edit here would also clear the redo stack. An edit that
//! is followed by an UNDO/REDO before the boundary dispatches is folded into
//! the replay notice (its step may no longer be on top of the stack), so it
//! is delivered with the replay origin, never as an editable
//! [`CommitOrigin::Edit`].
//!
//! # Observer edits and recursion
//!
//! An observer that reacts to [`CommitOrigin::Edit`] may edit the drawing
//! with the usual history calls (`push_undo_snapshot` /
//! `finish_pending_history`, `begin_undo` / `commit_undo_delta`, or a
//! request that does so). While a tab dispatches:
//! - entries pushed on ANY tab record no new notice, so an observer never
//!   sees (and never re-reacts to) its own or another observer's derived
//!   edits — no loops, also across drawings;
//! - entries pushed on the dispatching tab are counted, and once every
//!   observer returned they become one *atom* with the entries the delta
//!   came from ([`super::memory`]'s `fuse_newest_into_atom`). The history
//!   never takes an atom apart: UNDO (also inside a command that still
//!   runs, where it otherwise takes one entry at a time), REDO and a
//!   command's own Undo option (COPY's `U`) take back or bring back the
//!   edit and its derived updates together. A scope an observer left open
//!   is closed first, so it joins the same atom. Trimming the history to
//!   its limits waits until the atom is formed, and the newest atom is
//!   never split by the limits (a byte limit may drop the whole atom).
//!
//! Atoms only add to the existing step rules: REDO ends a running command
//! (`finish_history_apply` clears it), so after a REDO inside COPY the next
//! UNDO takes back the whole finished COPY run, derived edits included.
//!
//! A delta normally covers one entry, since every message boundary
//! dispatches. When several entries closed before one boundary (a script,
//! a direct call), the derived edit is fused with all of them: it was
//! computed from all of them.
//!
//! A live entity's create entry temporarily has no final after-image.
//! Its Edit notice waits for the explicit handle/entry to be finalized.
//! This can also hold coalesced earlier sources; cancellation withdraws
//! only the live entry, so those sources still deliver. LINE segments and
//! COPY entries without a deferred live image keep their normal timing.
//! An unnotified write from another drawing that lies above a pending
//! source joins that target's atom while the source survives. Withdrawing
//! the provisional source preserves the foreign entry's own history; a
//! count-only contribution does not become a phantom Edit notification.
//!
//! # Cost
//!
//! Recording is O(k) in the k entities the step changed — the step itself
//! already allocated one tuple per change — with one `Arc` clone per
//! modified/removed entity. Dispatch sorts the k handles once
//! (O(k log k)); with no observer registered nothing is recorded at all, and
//! a boundary with no pending notice costs one emptiness check per tab.

use std::sync::Arc;

use document::{EntityType, Handle};

use super::OpenCADStudio;
use crate::app::tab_document::{DeltaSnapshot, HistorySnapshot};
use crate::scene::ChangeKind;

/// What made the delta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum CommitOrigin {
    /// A new history step: a command, a grip edit, a property change.
    /// Observers may edit; their edits join this step.
    Edit,
    /// UNDO took steps back. Read-only for observers.
    Undo,
    /// REDO brought steps back. Read-only for observers.
    Redo,
}

/// The delta of one closed history step (or of the coalesced steps closed
/// since the last boundary) on one drawing.
#[derive(Debug, Clone)]
pub(in crate::app) struct CommitDelta {
    /// The drawing's stable tab id.
    pub tab_id: u64,
    /// The drawing's tab index at dispatch time.
    pub tab: usize,
    pub origin: CommitOrigin,
    /// Absent before, present after. Ascending, unique.
    pub added: Vec<Handle>,
    /// Present on both sides with changed data. Ascending, unique.
    pub modified: Vec<Handle>,
    /// Present before, absent after. Ascending, unique.
    pub removed: Vec<Handle>,
    /// The state before the delta of every modified or removed entity,
    /// ascending by handle (shared with the history entry, not copied).
    pub before: Vec<(Handle, Arc<EntityType>)>,
    /// The step also changed tables or objects (layers, blocks, groups) or
    /// restored a whole-document state: an observer that depends on them
    /// must re-read them.
    pub structure_changed: bool,
}

impl CommitDelta {
    /// The entity as it was before the delta, when it was modified or removed.
    pub fn before(&self, handle: Handle) -> Option<&Arc<EntityType>> {
        self.before
            .binary_search_by_key(&handle, |(h, _)| *h)
            .ok()
            .map(|index| &self.before[index].1)
    }

    /// Every handle the delta touched.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn touched(&self) -> impl Iterator<Item = Handle> + '_ {
        self.added
            .iter()
            .chain(&self.modified)
            .chain(&self.removed)
            .copied()
    }
}

/// An internal observer of closed history steps. Register one with
/// `inventory::submit!(CommitObserver { name, notify })` next to its code.
pub(in crate::app) struct CommitObserver {
    pub name: &'static str,
    pub notify: fn(&mut OpenCADStudio, &CommitDelta),
}

inventory::collect!(CommitObserver);

fn has_observers() -> bool {
    inventory::iter::<CommitObserver>.into_iter().next().is_some()
}

/// One undelivered notice: raw per-entry changes, coalesced on dispatch.
#[derive(Debug)]
struct Notice {
    origin: CommitOrigin,
    /// Undo entries pushed since this edit notice opened (0 for replays).
    entries: usize,
    changes: Vec<(Handle, ChangeKind)>,
    before: Vec<(Handle, Arc<EntityType>)>,
    structure_changed: bool,
    /// One rollback point per physical undo entry covered by this notice.
    edits: Vec<EditCheckpoint>,
}

#[derive(Debug)]
struct EditCheckpoint {
    undo_index: usize,
    changes: usize,
    before: usize,
    entry_structure_changed: bool,
}

impl Notice {
    fn begin_entry(&mut self, undo_index: usize, entry_structure_changed: bool) {
        self.edits.push(EditCheckpoint {
            undo_index,
            changes: self.changes.len(),
            before: self.before.len(),
            entry_structure_changed,
        });
        self.entries += 1;
    }
}

/// Per-tab hook state, kept in the tab's history.
#[derive(Default)]
pub(in crate::app) struct CommitQueue {
    notices: Vec<Notice>,
    /// This tab is handing its notices to the observers.
    dispatching: bool,
    /// Entries pushed on this tab while it dispatches.
    pushed_while_dispatching: usize,
    /// A source trim postponed until delivery, even if an intervening undo
    /// turns its Edit notice into a read-only replay notice.
    trim_deferred: bool,
    /// Deferred after-images, tied to their actual source entry, not the top.
    live_sources: Vec<(Handle, usize)>,
}

impl CommitQueue {
    pub(super) fn has_unfinalized_live(&self) -> bool { !self.live_sources.is_empty() }
    /// Withdraw just the queued contribution of an entry that was removed.
    /// The index also distinguishes a suppressed cross-document derivation
    /// above a queued source from the source itself.
    fn discard_entry(&mut self, undo_index: usize) {
        self.live_sources.retain(|(_, index)| *index != undo_index);
        for (_, index) in &mut self.live_sources {
            if *index > undo_index { *index -= 1; }
        }
        for notice in &mut self.notices {
            if let Some(position) = notice.edits.iter().position(|entry| entry.undo_index == undo_index) {
                let entry = notice.edits.remove(position);
                let changes_end = notice.edits.get(position).map_or(notice.changes.len(), |next| next.changes);
                let before_end = notice.edits.get(position).map_or(notice.before.len(), |next| next.before);
                let changes_removed = changes_end - entry.changes;
                let before_removed = before_end - entry.before;
                notice.changes.drain(entry.changes..changes_end);
                notice.before.drain(entry.before..before_end);
                for later in &mut notice.edits[position..] {
                    later.changes -= changes_removed;
                    later.before -= before_removed;
                }
                notice.structure_changed = false;
                for remaining in &notice.edits {
                    notice.structure_changed |= remaining.entry_structure_changed;
                }
                notice.entries = notice.edits.len();
            }
            for entry in &mut notice.edits {
                if entry.undo_index > undo_index { entry.undo_index -= 1; }
            }
        }
        // Count-only foreign entries are still independently undoable, but
        // do not become new notifications when their provisional source left.
        self.notices.retain(|notice| notice.origin != CommitOrigin::Edit
            || (notice.entries != 0 && (!notice.changes.is_empty() || notice.structure_changed)));
    }

    /// The source and any future derived edits have not formed their atom yet.
    pub(in crate::app) fn defer_trimming(&mut self) -> bool {
        let defer = self.dispatching || self.notices.iter().any(|notice| notice.origin == CommitOrigin::Edit);
        self.trim_deferred |= defer;
        defer
    }

    fn record(
        &mut self,
        origin: CommitOrigin,
        undo_index: Option<usize>,
        entries: impl Iterator<Item = (Handle, Option<Arc<EntityType>>, bool)>,
        structure_changed: bool,
    ) {
        // An edit followed by a replay: the edit's step may no longer be on
        // top, so nothing may be fused into it — fold every notice into the
        // replay one.
        if origin != CommitOrigin::Edit {
            self.live_sources.clear();
            if let Some(first) = self.notices.first_mut() {
                first.origin = origin;
            }
            if self.notices.len() > 1 {
                let rest: Vec<Notice> = self.notices.drain(1..).collect();
                let first = &mut self.notices[0];
                first.entries = 0;
                for notice in rest {
                    first.changes.extend(notice.changes);
                    first.before.extend(notice.before);
                    first.structure_changed |= notice.structure_changed;
                }
            }
        }
        if self.notices.last().is_none_or(|last| last.origin != origin) {
            self.notices.push(Notice {
                origin,
                entries: 0,
                changes: Vec::new(),
                before: Vec::new(),
                structure_changed: false,
                edits: Vec::new(),
            });
        }
        let Some(notice) = self.notices.last_mut() else {
            return;
        };
        if origin == CommitOrigin::Edit {
            notice.begin_entry(undo_index.expect("an edit has an undo entry"), structure_changed);
        } else {
            notice.entries = 0;
            notice.edits.clear();
        }
        notice.structure_changed |= structure_changed;
        for (handle, before, after) in entries {
            let kind = match (&before, after) {
                (None, true) => ChangeKind::Added,
                (Some(_), true) => ChangeKind::Modified,
                (Some(_), false) => ChangeKind::Removed,
                (None, false) => continue,
            };
            notice.changes.push((handle, kind));
            if let Some(before) = before {
                notice.before.push((handle, before));
            }
        }
    }
}

/// Split classified changes into ascending, deduplicated added / modified /
/// removed lists. The plugin boundary (`DocumentChangedDelta`, API v27) and
/// the commit hook classify through this one function.
pub(in crate::app) fn split_changes(
    changes: impl IntoIterator<Item = (Handle, ChangeKind)>,
) -> (Vec<Handle>, Vec<Handle>, Vec<Handle>) {
    let (mut added, mut modified, mut removed) = (Vec::new(), Vec::new(), Vec::new());
    for (handle, kind) in changes {
        match kind {
            ChangeKind::Added => added.push(handle),
            ChangeKind::Modified => modified.push(handle),
            ChangeKind::Removed => removed.push(handle),
        }
    }
    for list in [&mut added, &mut modified, &mut removed] {
        list.sort_unstable();
        list.dedup();
    }
    (added, modified, removed)
}

fn delta_structure_changed(delta: &DeltaSnapshot) -> bool {
    delta.structure.is_some()
}

impl OpenCADStudio {
    pub(super) fn defer_commit_live(&mut self, i: usize, handle: Handle, undo_index: usize) {
        let sources = &mut self.tabs[i].history.commit_hook.live_sources;
        sources.retain(|(existing, _)| *existing != handle);
        sources.push((handle, undo_index));
    }

    pub(super) fn live_commit_index(&self, i: usize, handle: Handle) -> Option<usize> {
        self.tabs[i].history.commit_hook.live_sources.iter()
            .find_map(|(existing, index)| (*existing == handle).then_some(*index))
    }

    pub(super) fn release_commit_live(&mut self, i: usize, handle: Handle) {
        self.tabs[i].history.commit_hook.live_sources.retain(|(existing, _)| *existing != handle);
    }

    /// A replay must carry the real current image even when it interrupts
    /// a live gesture before Enter/Esc. It remains a read-only notification.
    pub(super) fn finish_deferred_live_history(&mut self, i: usize) {
        let handles: Vec<_> = self.tabs[i].history.commit_hook.live_sources.iter()
            .map(|(handle, _)| *handle).collect();
        for handle in handles {
            self.finish_live_entity_history(i, handle);
        }
    }

    fn any_tab_dispatching(&self) -> bool {
        self.tabs
            .iter()
            .any(|tab| tab.history.commit_hook.dispatching)
    }

    /// Record a new undo entry of tab `i` for the observers (called by
    /// `push_undo_entry` just before the entry lands on the stack).
    pub(in crate::app) fn note_commit(&mut self, i: usize, snapshot: &HistorySnapshot) {
        let undo_index = self.tabs[i].history.undo_stack.len();
        if self.any_tab_dispatching() {
            // A derived edit: never re-notified; counted for fusion on the
            // tab that dispatches.
            let queue = &mut self.tabs[i].history.commit_hook;
            if queue.dispatching {
                queue.pushed_while_dispatching += 1;
            } else if let Some(last) = queue.notices.last_mut() {
                if last.origin == CommitOrigin::Edit {
                    // This unnotified derivation lies between B's source and
                    // what B's own observers will append. Include the entry
                    // in that future atom without notifying it recursively.
                    last.begin_entry(undo_index, false);
                }
            }
            return;
        }
        let changed = match snapshot {
            HistorySnapshot::Delta(delta) => (!delta.entities.is_empty()
                || delta_structure_changed(delta))
            .then_some(delta),
            _ => None,
        };
        let Some(delta) = changed.filter(|_| has_observers()) else {
            // An entry with nothing to report still lies between the edit
            // and what its observers will derive: it joins the atom.
            if let Some(last) = self.tabs[i].history.commit_hook.notices.last_mut() {
                if last.origin == CommitOrigin::Edit {
                    last.begin_entry(undo_index, false);
                }
            }
            return;
        };
        let structure_changed = delta_structure_changed(delta);
        let entries = delta
            .entities
            .iter()
            .map(|(handle, before, after)| (*handle, before.clone(), after.is_some()));
        self.tabs[i]
            .history
            .commit_hook
            .record(CommitOrigin::Edit, Some(undo_index), entries, structure_changed);
    }

    /// Called immediately after a closed entry was discarded or replaced,
    /// unlike replay (which is reported by `note_history_replay`).
    pub(super) fn forget_discarded_commit(&mut self, i: usize) {
        let undo_index = self.tabs[i].history.undo_stack.len();
        self.forget_discarded_commit_at(i, undo_index);
    }

    pub(super) fn forget_discarded_commit_at(&mut self, i: usize, undo_index: usize) {
        let trim = {
            let queue = &mut self.tabs[i].history.commit_hook;
            if queue.dispatching {
                queue.pushed_while_dispatching = queue.pushed_while_dispatching.saturating_sub(1);
                return;
            }
            queue.discard_entry(undo_index);
            if queue.notices.is_empty() {
                std::mem::take(&mut queue.trim_deferred)
            } else {
                false
            }
        };
        if trim {
            self.trim_history(i);
        }
    }

    /// Record an entry that UNDO (`undo` true) or REDO replayed on tab `i`.
    pub(in crate::app) fn note_history_replay(
        &mut self,
        i: usize,
        snapshot: &HistorySnapshot,
        undo: bool,
    ) {
        let HistorySnapshot::Delta(delta) = snapshot else {
            return;
        };
        if self.any_tab_dispatching() || !has_observers() {
            return;
        }
        let structure_changed = delta_structure_changed(delta);
        if delta.entities.is_empty() && !structure_changed {
            return;
        }
        // Undo goes from the entry's after side to its before side.
        let origin = if undo { CommitOrigin::Undo } else { CommitOrigin::Redo };
        let entries = delta.entities.iter().map(|(handle, before, after)| {
            if undo {
                (*handle, after.clone(), before.is_some())
            } else {
                (*handle, before.clone(), after.is_some())
            }
        });
        self.tabs[i]
            .history
            .commit_hook
            .record(origin, None, entries, structure_changed);
    }

    /// Hand every tab's closed-step delta to the registered observers. Runs
    /// at the end of [`Self::finish_all_pending_history`]; see the module
    /// documentation for the contract.
    pub(in crate::app) fn dispatch_commit_observers(&mut self) {
        if self.graph_undo_open || self.plugins.plugin_request_active || self.any_tab_dispatching() {
            return;
        }
        for i in 0..self.tabs.len() {
            let history = &self.tabs[i].history;
            if history.commit_hook.notices.is_empty()
                || history.commit_hook.dispatching
                || history.pending.is_some()
            {
                continue;
            }
            // Keep later notices visible to the trim guard. A replay can
            // precede a new Edit at the same boundary; delivering that replay
            // must not evict the later source before its observers run.
            while i < self.tabs.len() && !self.tabs[i].history.commit_hook.notices.is_empty() {
                let queue = &self.tabs[i].history.commit_hook;
                if queue.notices[0].origin == CommitOrigin::Edit && !queue.live_sources.is_empty() {
                    break;
                }
                let notice = self.tabs[i].history.commit_hook.notices.remove(0);
                let entries = notice.entries;
                let delta = self.build_commit_delta(i, notice);
                self.deliver_commit_delta(i, &delta, entries);
            }
        }
    }

    fn build_commit_delta(&self, i: usize, notice: Notice) -> CommitDelta {
        let Notice {
            origin,
            entries: _,
            changes,
            mut before,
            structure_changed,
            ..
        } = notice;
        let net = super::net_entity_changes(&changes);
        let (added, modified, removed) = split_changes(net);
        // First before-image of each handle wins (the state before the
        // whole coalesced delta); keep only modified and removed handles.
        before.sort_by_key(|(handle, _)| *handle);
        before.dedup_by_key(|(handle, _)| *handle);
        before.retain(|(handle, _)| {
            modified.binary_search(handle).is_ok() || removed.binary_search(handle).is_ok()
        });
        CommitDelta {
            tab_id: self.tabs[i].id,
            tab: i,
            origin,
            added,
            modified,
            removed,
            before,
            structure_changed,
        }
    }

    /// `entries`: the undo entries the delta came from, on top of the stack.
    fn deliver_commit_delta(&mut self, i: usize, delta: &CommitDelta, entries: usize) {
        {
            let queue = &mut self.tabs[i].history.commit_hook;
            queue.dispatching = true;
            queue.pushed_while_dispatching = 0;
        }
        let tab_id = self.tabs[i].id;
        for observer in inventory::iter::<CommitObserver> {
            log::trace!("commit observer {} on drawing {tab_id}", observer.name);
            (observer.notify)(self, delta);
            // An observer must not close or reorder drawings; stop if it did.
            if self.tabs.get(i).is_none_or(|tab| tab.id != tab_id) {
                break;
            }
        }
        // Follow the drawing by id, in case an observer moved it anyway.
        let Some(i) = self.tabs.iter().position(|tab| tab.id == tab_id) else {
            return;
        };
        // A scope an observer opened and left open joins the same step.
        if self.tabs[i].history.pending.is_some() {
            self.finish_pending_history_inner(i);
        }
        let queue = &mut self.tabs[i].history.commit_hook;
        queue.dispatching = false;
        let pushed = std::mem::take(&mut queue.pushed_while_dispatching);
        let deferred_trim = std::mem::take(&mut queue.trim_deferred);
        if pushed > 0 && delta.origin == CommitOrigin::Edit {
            self.tabs[i]
                .history
                .fuse_newest_into_atom(pushed + entries.max(1));
        } else if pushed > 0 {
            debug_assert!(
                false,
                "a commit observer edited the drawing during {:?}",
                delta.origin
            );
            log::warn!(
                "commit observer edited drawing {} during {:?}; the edit is a step of its own",
                tab_id,
                delta.origin
            );
        }
        // Release precisely the trim we deferred, including zero writes or
        // a source undone before delivery. An ordinary read-only replay
        // deferred nothing; trimming it would newly evict its redo atom.
        if deferred_trim || pushed > 0 {
            self.trim_history(i);
        }
    }
}

#[cfg(test)]
mod tests;
