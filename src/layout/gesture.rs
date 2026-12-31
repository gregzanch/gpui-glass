//! The pointer gestures on the panels: moving a group, tearing a tab out,
//! resizing, and dragging a split panel's divider.

use super::snap::{snap_move, snap_resize};
use super::{
    Corner, DropKind, GroupId, Pane, PanelLayout, ResizeEdges, SnapLines, CONTENT_WIDTH_RANGE,
    KEEP_VISIBLE, MIN_PANEL_HEIGHT, MIN_SECTION, SPLIT_FRACTION,
};
use crate::theme;

/// The lower part of a panel, as a share of its height, where a drop
/// splits it rather than merging.
const SPLIT_ZONE: f32 = 0.3;
/// How far a pressed tab moves before it tears out of its group.
const TEAR_DISTANCE: f32 = 10.0;
/// Where a torn-out tab's new panel is held, from its top-left.
pub(super) const TEAR_GRAB: [f32; 2] = [64.0, 22.0];

/// A pointer gesture on the panels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Gesture<P> {
    /// Moving a group by its header; `target` is the group it would merge
    /// into if dropped now.
    Move {
        group: GroupId,
        grab: [f32; 2],
        target: Option<(GroupId, DropKind)>,
    },
    /// A tab pressed but not yet dragged far enough to tear out.
    Tab {
        group: GroupId,
        pane: P,
        start: [f32; 2],
    },
    /// Resizing a group from its bounds `rect` when the drag began.
    Resize {
        group: GroupId,
        edges: ResizeEdges,
        start: [f32; 2],
        rect: [f32; 4],
    },
    /// Moving the divider of a split group whose sections share `span`
    /// points.
    Divider {
        group: GroupId,
        start: f32,
        fraction: f32,
        span: f32,
    },
}

/// The narrowest and widest a panel may be, padding included, in a window
/// `viewport` points across.
fn width_limits(viewport: [f32; 2]) -> [f32; 2] {
    let pad = 2.0 * theme::PANEL_PAD;
    let min_w = CONTENT_WIDTH_RANGE[0] + pad;
    let max_w = (CONTENT_WIDTH_RANGE[1] + pad)
        .min(viewport[0] - 16.0)
        .max(min_w);
    [min_w, max_w]
}

/// The tallest a panel whose top is at `y` may be.
fn max_height(y: f32, viewport: [f32; 2]) -> f32 {
    (viewport[1] - y - 8.0).max(MIN_PANEL_HEIGHT)
}

/// New bounds of a panel at `rect` (`[x, y, w, h]`) whose `edges` were
/// dragged by `delta`, kept within the size limits and the `viewport`.
/// The opposite edges stay put.
pub fn resize_rect(
    rect: [f32; 4],
    edges: ResizeEdges,
    delta: [f32; 2],
    viewport: [f32; 2],
) -> [f32; 4] {
    let [x, y, w, h] = rect;
    let [min_w, max_w] = width_limits(viewport);
    let (mut nx, mut nw, mut nh) = (x, w, h);
    if edges.right {
        nw = (w + delta[0]).clamp(min_w, max_w);
    }
    if edges.left {
        nw = (w - delta[0]).clamp(min_w, max_w);
        nx = x + w - nw;
    }
    if edges.bottom {
        nh = (h + delta[1]).clamp(MIN_PANEL_HEIGHT, max_height(y, viewport));
    }
    [nx, y, nw, nh]
}

/// `p` inside `[x, y, w, h]`.
fn contains(r: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
}

impl<P: Pane> PanelLayout<P> {
    /// Start dragging group `g` by its header from window point `at`.
    pub fn begin_drag(&mut self, g: GroupId, at: [f32; 2]) {
        let at = self.inside(at);
        let Some(&[x, y, _, _]) = self.bounds.get(&g) else {
            return;
        };
        self.raise(g);
        if self.group(g).is_none_or(|group| group.locked) {
            return;
        }
        self.snapped = SnapLines::default();
        self.gesture = Some(Gesture::Move {
            group: g,
            grab: [at[0] - x, at[1] - y],
            target: None,
        });
    }

    /// A tab of group `g` was pressed at `at`: dragged far enough, it tears
    /// out into a group of its own.
    pub fn press_tab(&mut self, g: GroupId, pane: P, at: [f32; 2]) {
        let at = self.inside(at);
        if self.group(g).is_none_or(|group| group.locked) {
            return;
        }
        self.gesture = Some(Gesture::Tab {
            group: g,
            pane,
            start: at,
        });
    }

    /// Start resizing group `g` by `edges` from window point `at`. A group
    /// whose anchor would not keep the opposite edges still is set free
    /// where it stands.
    pub fn begin_resize(&mut self, g: GroupId, edges: ResizeEdges, at: [f32; 2]) {
        let at = self.inside(at);
        let Some(rect) = self.bounds.get(&g).copied() else {
            return;
        };
        let Some(group) = self.group_mut(g) else {
            return;
        };
        if group.locked {
            return;
        }
        // a group docked in a top corner keeps its top and its outer edge
        // where the insets put them, so it stays docked while resized from
        // its inner edge or the bottom
        let stays = group.moved.is_none()
            && match group.anchor.dock() {
                Some((Corner::TopLeft, ..)) => !edges.left,
                Some((Corner::TopRight, ..)) => !edges.right,
                _ => false,
            };
        if !stays {
            group.moved = Some([rect[0], rect[1]]);
        }
        self.raise(g);
        self.snapped = SnapLines::default();
        self.gesture = Some(Gesture::Resize {
            group: g,
            edges,
            start: at,
            rect,
        });
    }

    /// True while a panel gesture is under way.
    pub fn dragging(&self) -> bool {
        self.gesture.is_some()
    }

    /// The group a dragged panel would join if dropped now, and how.
    pub fn merge_target(&self) -> Option<(GroupId, DropKind)> {
        match self.gesture {
            Some(Gesture::Move { target, .. }) => target,
            _ => None,
        }
    }

    /// The topmost drawn group under `at`, other than `except`, that can
    /// take another group's panes, and whether `at` is in its lower part
    /// (a split) or not (a merge). A minimized panel only merges.
    fn drop_target(&self, at: [f32; 2], except: GroupId) -> Option<(GroupId, DropKind)> {
        let g = self
            .drawn
            .iter()
            .rev()
            .copied()
            .filter(|&g| g != except)
            .filter(|&g| self.group(g).is_some_and(|group| !group.locked))
            .find(|g| self.bounds.get(g).is_some_and(|&b| contains(b, at)))?;
        let [_, y, _, h] = self.bounds[&g];
        let minimized = self.group(g).is_some_and(|group| group.minimized);
        let kind = if !minimized && at[1] >= y + h * (1.0 - SPLIT_ZONE) {
            DropKind::Split
        } else {
            DropKind::Merge
        };
        Some((g, kind))
    }

    /// Start moving the divider of split group `g` from window point `at`;
    /// `span` is the height its two sections share.
    pub fn begin_divider(&mut self, g: GroupId, at: [f32; 2], span: f32) {
        let at = self.inside(at);
        let Some(fraction) = self
            .group(g)
            .and_then(|group| group.split.as_ref())
            .map(|s| s.fraction)
        else {
            return;
        };
        if span <= 0.0 || !span.is_finite() {
            return;
        }
        self.raise(g);
        self.gesture = Some(Gesture::Divider {
            group: g,
            start: at[1],
            fraction,
            span,
        });
    }

    /// Give split group `g`'s sections equal shares again.
    pub fn reset_divider(&mut self, g: GroupId) {
        self.gesture = None;
        if let Some(s) = self.group_mut(g).and_then(|group| group.split.as_mut()) {
            s.fraction = SPLIT_FRACTION;
            self.changed();
        }
    }

    /// Give group `g` back its own size along `edges`: its pane's width
    /// for a side, its content's height for the bottom.
    pub fn reset_size(&mut self, g: GroupId, edges: ResizeEdges) {
        self.gesture = None;
        if let Some(group) = self.group_mut(g) {
            if group.locked {
                return;
            }
            if edges.left || edges.right {
                group.width = None;
            }
            if edges.bottom {
                group.height = None;
            }
            self.changed();
        }
    }

    /// Follow the pointer at `at` with the gesture under way. A panel that
    /// is moved or resized snaps to the insets and to its neighbors
    /// ([`set_snap_distance`](Self::set_snap_distance)).
    pub fn drag_to(&mut self, at: [f32; 2], viewport: [f32; 2]) {
        self.follow(at, viewport, true);
    }

    /// Follow the pointer like [`drag_to`](Self::drag_to), without
    /// snapping: for a drag with a modifier key held, say.
    pub fn drag_free_to(&mut self, at: [f32; 2], viewport: [f32; 2]) {
        self.follow(at, viewport, false);
    }

    /// What a panel of group `group` snaps to: the window inside the
    /// insets, and the other groups drawn last frame plus the dock.
    fn snap_targets(&self, group: GroupId, viewport: [f32; 2]) -> ([f32; 4], Vec<[f32; 4]>) {
        let others = self
            .drawn
            .iter()
            .filter(|&&g| g != group)
            .filter_map(|g| self.bounds.get(g).copied())
            .chain(self.dock)
            .collect();
        (self.insets.frame(viewport), others)
    }

    fn follow(&mut self, at: [f32; 2], viewport: [f32; 2], snap: bool) {
        let at = self.inside(at);
        let Some(gesture) = self.gesture else {
            return;
        };
        let distance = if snap { self.snap_distance } else { 0.0 };
        match gesture {
            Gesture::Move { group, grab, .. } => {
                let bounds = self.bounds.get(&group).copied();
                let w = bounds.map_or(200.0, |b| b[2]);
                // some of the panel stays inside the window
                let keep = |[x, y]: [f32; 2]| {
                    [
                        x.clamp(KEEP_VISIBLE - w, (viewport[0] - KEEP_VISIBLE).max(0.0)),
                        y.clamp(0.0, (viewport[1] - KEEP_VISIBLE).max(0.0)),
                    ]
                };
                let mut place = keep([at[0] - grab[0], at[1] - grab[1]]);
                let target = self.drop_target(at, group);
                self.snapped = SnapLines::default();
                // a panel about to be dropped into another, or one not yet
                // drawn (a tab just torn out), follows the pointer as it is
                if let (None, Some([_, _, w, h])) = (target, bounds) {
                    let (frame, others) = self.snap_targets(group, viewport);
                    let (snapped, lines) = snap_move(
                        [place[0], place[1], w, h],
                        &others,
                        frame,
                        theme::GAP,
                        distance,
                    );
                    if keep(snapped) == snapped {
                        place = snapped;
                        self.snapped = lines;
                    }
                }
                if let Some(g) = self.group_mut(group) {
                    g.moved = Some(place);
                }
                self.gesture = Some(Gesture::Move {
                    group,
                    grab,
                    target,
                });
            }
            Gesture::Tab { group, pane, start } => {
                let moved = (at[0] - start[0]).hypot(at[1] - start[1]);
                if moved < TEAR_DISTANCE {
                    return;
                }
                let top_left = [at[0] - TEAR_GRAB[0], at[1] - TEAR_GRAB[1]];
                match self.tear_out(group, pane, top_left) {
                    Some(new) => {
                        self.gesture = Some(Gesture::Move {
                            group: new,
                            grab: TEAR_GRAB,
                            target: None,
                        });
                        self.follow(at, viewport, snap);
                    }
                    None => self.gesture = None,
                }
            }
            Gesture::Resize {
                group,
                edges,
                start,
                rect,
            } => {
                let mut sized =
                    resize_rect(rect, edges, [at[0] - start[0], at[1] - start[1]], viewport);
                let (frame, others) = self.snap_targets(group, viewport);
                let (snapped, mut lines) =
                    snap_resize(sized, edges, &others, frame, theme::GAP, distance);
                // a snap that would take the panel past its size limits is
                // let go, each way by itself
                let [min_w, max_w] = width_limits(viewport);
                if (min_w..=max_w).contains(&snapped[2]) {
                    (sized[0], sized[2]) = (snapped[0], snapped[2]);
                } else {
                    lines.x = None;
                }
                if (MIN_PANEL_HEIGHT..=max_height(sized[1], viewport)).contains(&snapped[3]) {
                    sized[3] = snapped[3];
                } else {
                    lines.y = None;
                }
                self.snapped = lines;
                let [x, y, w, h] = sized;
                if let Some(g) = self.group_mut(group) {
                    if edges.left || edges.right {
                        g.width = Some(w - 2.0 * theme::PANEL_PAD);
                    }
                    if edges.bottom {
                        g.height = Some(h);
                    }
                    // a free panel follows its left edge; a docked right
                    // column is placed from its width, so it stays docked
                    if edges.left && g.moved.is_some() {
                        g.moved = Some([x, y]);
                    }
                }
                // later frames are drawn at the new size
                self.bounds.insert(group, [x, y, w, h]);
            }
            Gesture::Divider {
                group,
                start,
                fraction,
                span,
            } => {
                let f = (fraction + (at[1] - start) / span).clamp(MIN_SECTION, 1.0 - MIN_SECTION);
                if let Some(s) = self.group_mut(group).and_then(|g| g.split.as_mut()) {
                    s.fraction = f;
                }
            }
        }
    }

    /// End the gesture: a panel dropped on another merges into it.
    pub fn end_drag(&mut self) {
        self.snapped = SnapLines::default();
        match self.gesture.take() {
            Some(Gesture::Move {
                group,
                target: Some((target, DropKind::Merge)),
                ..
            }) => self.merge(group, target),
            Some(Gesture::Move {
                group,
                target: Some((target, DropKind::Split)),
                ..
            }) => self.split_into(group, target),
            Some(Gesture::Move { .. })
            | Some(Gesture::Resize { .. })
            | Some(Gesture::Divider { .. }) => self.changed(),
            Some(Gesture::Tab { .. }) | None => {}
        }
    }
}
