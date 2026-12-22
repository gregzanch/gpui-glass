//! Changes to which panes share a panel: merging, splitting, tearing out,
//! removing, and pinning a pane to something.

use super::{
    pane_width, Anchor, GroupId, Pane, PanelGroup, PanelLayout, Position, Split, KEEP_VISIBLE,
    SPLIT_FRACTION, SPLIT_HEIGHT,
};
use crate::theme;

impl<P: Pane> PanelLayout<P> {
    /// Move every pane of group `from` into group `into`, showing the pane
    /// `from` showed. `into` keeps its place and size.
    pub fn merge(&mut self, from: GroupId, into: GroupId) {
        if from == into || self.group(into).is_none() {
            return;
        }
        let Some(i) = self.groups.iter().position(|g| g.id == from) else {
            return;
        };
        let source = self.groups.remove(i);
        let shown = source.active.or(source.panes.first().copied());
        if let Some(target) = self.group_mut(into) {
            // a split source's lower panes join as tabs too
            target.panes.extend(source.all_panes());
            target.active = shown;
            target.minimized = false;
        }
        self.forget(from);
        self.raise(into);
        self.changed();
    }

    /// Show every pane of group `from` in group `into`'s lower section
    /// (adding to its tabs if it is split already), showing the pane `from`
    /// showed. `into` keeps its place and width; one never resized gets
    /// the height of a split panel.
    pub fn split_into(&mut self, from: GroupId, into: GroupId) {
        if from == into || self.group(into).is_none() {
            return;
        }
        let Some(i) = self.groups.iter().position(|g| g.id == from) else {
            return;
        };
        let source = self.groups.remove(i);
        let shown = source.active.or(source.panes.first().copied());
        if let Some(target) = self.group_mut(into) {
            let split = target.split.get_or_insert(Split {
                panes: Vec::new(),
                active: None,
                fraction: SPLIT_FRACTION,
            });
            split.panes.extend(source.all_panes());
            split.active = shown;
            target.minimized = false;
            target.height.get_or_insert(SPLIT_HEIGHT);
        }
        self.forget(from);
        self.raise(into);
        self.changed();
    }

    /// Move group `g`'s lower panes into its upper tabs, ending the split.
    pub fn unsplit(&mut self, g: GroupId) {
        if let Some(group) = self.group_mut(g) {
            if let Some(split) = group.split.take() {
                group.panes.extend(split.panes);
                self.changed();
            }
        }
    }

    /// Take `pane` (from either section) out of group `g` into a new group
    /// with its top-left at `top_left`. Returns the new group, or None when
    /// `pane` is the only pane of `g`.
    pub fn tear_out(&mut self, g: GroupId, pane: P, top_left: [f32; 2]) -> Option<GroupId> {
        let group = self.group(g)?;
        if group.all_panes().count() < 2 || !group.holds(pane) {
            return None;
        }
        self.take_pane(g, pane);
        let id = self.new_group(vec![pane], Some(top_left));
        self.changed();
        Some(id)
    }

    /// Take `pane` out of group `g`: an emptied lower section closes, and
    /// an emptied upper one takes the lower section's panes. Returns
    /// whether the group is left empty.
    pub(super) fn take_pane(&mut self, g: GroupId, pane: P) -> bool {
        let Some(group) = self.group_mut(g) else {
            return false;
        };
        group.panes.retain(|&p| p != pane);
        if group.active == Some(pane) {
            group.active = None;
        }
        if let Some(split) = &mut group.split {
            split.panes.retain(|&p| p != pane);
            if split.active == Some(pane) {
                split.active = None;
            }
        }
        if group.split.as_ref().is_some_and(|s| s.panes.is_empty()) {
            group.split = None;
        }
        if group.panes.is_empty() {
            if let Some(split) = group.split.take() {
                group.panes = split.panes;
                group.active = split.active;
            }
        }
        group.panes.is_empty()
    }

    /// Add a free group of `panes` at `top_left` (or the default free spot),
    /// in front of the others.
    pub(super) fn new_group(&mut self, panes: Vec<P>, top_left: Option<[f32; 2]>) -> GroupId {
        let id = GroupId(self.next_id);
        self.next_id += 1;
        let mut group = PanelGroup::new(id, panes, Anchor::Free);
        group.moved = top_left;
        self.groups.push(group);
        self.order.push(id);
        id
    }

    /// Drop group `g`'s per-group records once it is gone.
    fn forget(&mut self, g: GroupId) {
        self.order.retain(|&o| o != g);
        self.drawn.retain(|&o| o != g);
        self.bounds.remove(&g);
        self.natural.remove(&g);
    }

    /// Take `pane` out of the layout, dropping its group if it empties.
    pub fn remove_pane(&mut self, pane: P) {
        let Some(g) = self.group_of(pane) else {
            return;
        };
        if self.take_pane(g, pane) {
            self.groups.retain(|group| group.id != g);
            self.forget(g);
        }
        self.changed();
    }

    /// Every pane of the layout, group by group.
    pub fn panes(&self) -> impl Iterator<Item = P> + '_ {
        self.groups.iter().flat_map(|g| g.all_panes())
    }

    /// Pin what the pane `live` shows: the panel showing `live` becomes
    /// `pinned` where it stands, and `live` moves to a new panel beside
    /// it: to its right where that fits the window, else to its left (a
    /// right-column panel), else cascaded over it.
    pub fn pin(&mut self, live: P, pinned: P) {
        let Some(g) = self.group_of(live) else {
            return;
        };
        self.rename_pane(g, live, pinned);
        let place = self.beside(g, pinned, live);
        self.new_group(vec![live], Some(place));
        self.changed();
    }

    /// Open a panel of its own showing `pane`, beside the panel that holds
    /// `near` (or cascaded in from the top left without one), leaving
    /// every other panel as it is. `cascade` steps it down and right, one
    /// step for each such panel already open. A `pane` already open is
    /// raised instead.
    pub fn open_beside(&mut self, pane: P, near: P, cascade: usize) {
        if self.group_of(pane).is_some() {
            self.focus(pane);
            return;
        }
        let open = cascade as f32;
        let place = match self.group_of(near) {
            Some(g) => {
                let [x, y] = self.beside(g, near, near);
                [x + 28.0 * open, y + 28.0 * open]
            }
            None => [
                self.insets.left + 28.0 * (open + 1.0),
                self.insets.top + 28.0 * (open + 1.0),
            ],
        };
        let [x, y] = place;
        let place = [
            x.clamp(0.0, (self.viewport[0] - KEEP_VISIBLE).max(0.0)),
            y.clamp(0.0, (self.viewport[1] - KEEP_VISIBLE).max(0.0)),
        ];
        self.new_group(vec![pane], Some(place));
        self.changed();
    }

    /// Replace `from` with `to` in group `g`'s sections and active tabs.
    fn rename_pane(&mut self, g: GroupId, from: P, to: P) {
        let Some(group) = self.group_mut(g) else {
            return;
        };
        let swap = |p: &mut P| {
            if *p == from {
                *p = to;
            }
        };
        group.panes.iter_mut().for_each(swap);
        group.active.iter_mut().for_each(swap);
        if let Some(split) = &mut group.split {
            split.panes.iter_mut().for_each(swap);
            split.active.iter_mut().for_each(swap);
        }
    }

    /// Top-left for a new panel as wide as `new` beside group `g` (showing
    /// `shown`): to its right where that fits the window, else to its left,
    /// else cascaded over it.
    fn beside(&self, g: GroupId, shown: P, new: P) -> [f32; 2] {
        let w = pane_width(new, self.scale) + 2.0 * theme::PANEL_PAD;
        // where group g is, or will be drawn if it has not been yet
        let [x, y, bw] = match self.bounds.get(&g) {
            Some(&[x, y, bw, _]) => [x, y, bw],
            None => {
                let bw = self.outer_width(g, shown);
                match self.position(g, shown, self.viewport) {
                    Position::Top { x, y } => [x, y, bw],
                    Position::Bottom { x, .. } => [x, self.insets.top, bw],
                }
            }
        };
        let right = x + bw + theme::GAP;
        let left = x - theme::GAP - w;
        if right + w <= self.viewport[0] - self.insets.right * 0.5 {
            [right, y]
        } else if left >= self.insets.left * 0.5 {
            [left, y]
        } else {
            [x + 28.0, y + 28.0]
        }
    }

    /// Undo [`pin`](Self::pin): `pinned` turns back into `live` where it
    /// stands, and the panel `live` had of its own goes.
    pub fn unpin(&mut self, pinned: P, live: P) {
        let Some(g) = self.group_of(pinned) else {
            return;
        };
        self.remove_pane(live);
        // the pinned panel may have been the live panel's only neighbor,
        // so look it up again
        if let Some(g) = self.group_of(pinned).or(Some(g)) {
            self.rename_pane(g, pinned, live);
        }
        self.changed();
    }
}
