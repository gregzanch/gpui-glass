//! Where the floating panels sit, and the gestures that change it.
//!
//! [`PanelLayout`] is the model: which panes share a panel (a group shows a
//! tab strip when more than one of its panes is visible), where each group
//! is anchored, where the user dragged it, its size once resized, and
//! whether it is minimized or pinned in place. Groups keep a [`GroupId`]
//! as they merge and split, so per-group state never shifts to another.
//!
//! Where the panels start is up to the app: a group is anchored in a
//! corner of the window ([`Anchor::Corner`], side by side or stacked),
//! centered along the bottom, or free. The room the panels keep from the
//! window's edges is the layout's [`Insets`], which an app sets to fit its
//! own bars ([`PanelLayout::set_insets`]).
//!
//! Gestures: drag a header to move a group, and drop it on another group to
//! merge them into one tabbed group, or on the lower part of another group
//! to split that panel and show the dropped panes below its own; drag a tab
//! out (or the lower section's header) to make it its own group; drag a
//! panel's left, right or bottom edge (or a bottom corner) to resize it,
//! and double-click one to give the panel back its own size; drag the
//! divider of a split panel to share its height. A panel that is moved or
//! resized snaps to the insets and to its neighbors' edges when it comes
//! within [`SNAP_DISTANCE`] of them ([`PanelLayout::set_snap_distance`]).
//! The whole layout is written to and read from one line of the interface
//! prefs ([`PanelLayout::to_pref`], [`PanelLayout::from_pref`]).
//!
//! The module is split by concern: this file holds the types and the
//! model's state, `arrange` places the groups, `gesture` follows the
//! pointer, `snap` is the snapping arithmetic, `edit` merges, splits and
//! pins, and `pref` is the saved line.

use std::collections::HashMap;
use std::fmt::Debug;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::theme;

mod arrange;
mod edit;
mod gesture;
mod insets;
mod pref;
mod snap;
#[cfg(test)]
mod tests;

use gesture::Gesture;

pub use gesture::resize_rect;
pub use insets::Insets;
pub use snap::{snap_move, snap_resize, SnapLines, SNAP_DISTANCE};

/// What an app's panes are to the layout: a small copyable id (usually an
/// enum) that says how wide the pane is, how it is named in the saved
/// layout, and where the panes start out.
///
/// ```
/// use gpui_glass::layout::{Anchor, Pane, PanelLayout};
///
/// #[derive(Clone, Copy, Debug, PartialEq)]
/// enum Demo {
///     Files,
///     Details,
/// }
///
/// impl Pane for Demo {
///     const FIXED: &'static [Self] = &[Demo::Files, Demo::Details];
///
///     fn width(self) -> f32 {
///         280.0
///     }
///
///     fn key(self) -> Option<&'static str> {
///         Some(match self {
///             Demo::Files => "files",
///             Demo::Details => "details",
///         })
///     }
///
///     fn default_groups() -> Vec<(Vec<Self>, Anchor)> {
///         vec![
///             (vec![Demo::Files], Anchor::Left(0)),
///             (vec![Demo::Details], Anchor::Right(0)),
///         ]
///     }
/// }
///
/// let layout = PanelLayout::<Demo>::default();
/// let saved = layout.to_pref();
/// assert!(PanelLayout::<Demo>::from_pref(&saved).is_some());
/// ```
pub trait Pane: Copy + PartialEq + Debug + 'static {
    /// The panes every layout holds exactly once: the ones a saved layout
    /// must account for. Panes that come and go while the app runs (a
    /// panel pinned to one object, say) are left out.
    const FIXED: &'static [Self];

    /// Content width of the pane in points, at interface scale 1.
    fn width(self) -> f32;

    /// The pane's name in the saved layout line: letters, digits and
    /// underscores. `None` for a pane that is not saved.
    fn key(self) -> Option<&'static str>;

    /// The starting layout: each group's panes and where it is anchored.
    fn default_groups() -> Vec<(Vec<Self>, Anchor)>;

    /// The pane named `key` in a saved layout line.
    fn from_key(key: &str) -> Option<Self> {
        Self::FIXED.iter().copied().find(|p| p.key() == Some(key))
    }

    /// Bring groups read from a line saved by an older version of the app
    /// up to date (a pane added since, say) before they are checked to
    /// hold every fixed pane once. The default changes nothing.
    fn migrate(groups: &mut Vec<PanelGroup<Self>>) {
        let _ = groups;
    }
}

/// Content width of a pane, in points, widened with the interface
/// `scale` (`theme::tokens(cx).text_scale`) so its text still fits.
pub fn pane_width<P: Pane>(pane: P, scale: f32) -> f32 {
    scale * pane.width()
}

/// Stable identity of a panel group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupId(pub u32);

/// Where an unmoved group sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// Along the top left; `0` is the leftmost slot. The same as
    /// `Corner(Corner::TopLeft, Flow::Row, slot)`.
    Left(usize),
    /// Down the top right; `0` is the topmost slot, and each later slot
    /// sits under the earlier ones drawn this frame. The same as
    /// `Corner(Corner::TopRight, Flow::Column, slot)`.
    Right(usize),
    /// Centered along the bottom.
    Bottom,
    /// Nowhere in particular: a group split off or opened beside another,
    /// placed by `moved`.
    Free,
    /// In a corner of the window, inside the layout's [`Insets`]. Slot `0`
    /// sits in the corner itself and later slots run away from it, side by
    /// side or stacked as the [`Flow`] says.
    Corner(Corner, Flow, usize),
}

/// A corner of the window, for [`Anchor::Corner`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    /// On the top edge (rather than the bottom).
    pub fn is_top(self) -> bool {
        matches!(self, Corner::TopLeft | Corner::TopRight)
    }

    /// On the left edge (rather than the right).
    pub fn is_left(self) -> bool {
        matches!(self, Corner::TopLeft | Corner::BottomLeft)
    }
}

/// How the slots of a corner run, for [`Anchor::Corner`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Side by side along the top or bottom edge. Every earlier slot keeps
    /// its width, whether or not its group is showing, so a panel stays in
    /// its column.
    Row,
    /// Stacked along the left or right edge: down from a top corner, up
    /// from a bottom one. A slot sits against the earlier ones drawn this
    /// frame, so the stack closes up when one is hidden or dragged away.
    Column,
}

impl Anchor {
    /// The corner the group is docked in, how that corner's slots run and
    /// the group's slot; `None` for [`Anchor::Bottom`] and
    /// [`Anchor::Free`].
    pub fn dock(self) -> Option<(Corner, Flow, usize)> {
        match self {
            Anchor::Left(slot) => Some((Corner::TopLeft, Flow::Row, slot)),
            Anchor::Right(slot) => Some((Corner::TopRight, Flow::Column, slot)),
            Anchor::Corner(corner, flow, slot) => Some((corner, flow, slot)),
            Anchor::Bottom | Anchor::Free => None,
        }
    }
}

/// The lower section of a split panel: its own tabs, under the group's.
#[derive(Clone, Debug, PartialEq)]
pub struct Split<P> {
    pub panes: Vec<P>,
    /// The tab on show when several of its panes are visible.
    pub active: Option<P>,
    /// The upper section's share of the body's height.
    pub fraction: f32,
}

/// Panes drawn as one panel.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelGroup<P> {
    pub id: GroupId,
    /// The panes of the panel's upper (or only) section.
    pub panes: Vec<P>,
    /// The lower section, when the panel is split.
    pub split: Option<Split<P>>,
    pub anchor: Anchor,
    /// Top-left in window points once the user has dragged it.
    pub moved: Option<[f32; 2]>,
    pub minimized: bool,
    /// The tab on show when several panes are visible.
    pub active: Option<P>,
    /// Content width the user resized the group to, in points.
    pub width: Option<f32>,
    /// Outer height the user resized the group to, in points.
    pub height: Option<f32>,
    /// Pinned in place: it cannot be moved, resized, merged or split.
    pub locked: bool,
}

impl<P: Pane> PanelGroup<P> {
    pub(super) fn new(id: GroupId, panes: Vec<P>, anchor: Anchor) -> Self {
        PanelGroup {
            id,
            panes,
            split: None,
            anchor,
            moved: None,
            minimized: false,
            active: None,
            width: None,
            height: None,
            locked: false,
        }
    }

    /// Every pane of the group, upper section first.
    pub fn all_panes(&self) -> impl Iterator<Item = P> + '_ {
        self.panes
            .iter()
            .chain(self.split.iter().flat_map(|s| s.panes.iter()))
            .copied()
    }

    pub(super) fn holds(&self, pane: P) -> bool {
        self.all_panes().any(|p| p == pane)
    }
}

/// What a dragged panel does when dropped on another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropKind {
    /// Its panes join the target's tabs.
    Merge,
    /// Its panes become the target's lower section.
    Split,
}

/// The upper section's share of a newly split panel.
pub const SPLIT_FRACTION: f32 = 0.5;
/// Least share of a split panel's body either section keeps.
const MIN_SECTION: f32 = 0.15;
/// Outer height given to a split panel that was never resized, so both
/// sections have room.
pub const SPLIT_HEIGHT: f32 = 640.0;

/// A group's top-left, or its bottom edge for bottom-anchored groups.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Position {
    Top { x: f32, y: f32 },
    Bottom { x: f32, bottom: f32 },
}

/// Where a group is drawn this frame and the most height it may take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub position: Position,
    pub max_height: f32,
}

/// Which edges a resize drags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResizeEdges {
    pub left: bool,
    pub right: bool,
    pub bottom: bool,
}

impl ResizeEdges {
    pub const LEFT: ResizeEdges = ResizeEdges {
        left: true,
        right: false,
        bottom: false,
    };
    pub const RIGHT: ResizeEdges = ResizeEdges {
        left: false,
        right: true,
        bottom: false,
    };
    pub const BOTTOM: ResizeEdges = ResizeEdges {
        left: false,
        right: false,
        bottom: true,
    };
    pub const BOTTOM_LEFT: ResizeEdges = ResizeEdges {
        left: true,
        right: false,
        bottom: true,
    };
    pub const BOTTOM_RIGHT: ResizeEdges = ResizeEdges {
        left: false,
        right: true,
        bottom: true,
    };
}

/// Gap kept to the bottom edge by bottom-centered panels before the dock
/// has been measured: the dock's height plus its margin and a gap.
const DOCK_GUESS: f32 = 84.0;
/// Narrowest and widest a panel's content can be resized to, in points.
pub const CONTENT_WIDTH_RANGE: [f32; 2] = [220.0, 960.0];
/// Shortest a panel can be resized to, in points.
pub const MIN_PANEL_HEIGHT: f32 = 140.0;
/// Part of a panel kept inside the window when it is dragged or restored.
const KEEP_VISIBLE: f32 = 40.0;

/// Where every panel sits. Held by the root view as an `Entity`.
pub struct PanelLayout<P: Pane> {
    pub groups: Vec<PanelGroup<P>>,
    gesture: Option<Gesture<P>>,
    /// Each group's last drawn bounds `[x, y, w, h]`.
    bounds: HashMap<GroupId, [f32; 4]>,
    /// Each group's last height had its body not been capped.
    natural: HashMap<GroupId, f32>,
    /// Groups back to front.
    pub order: Vec<GroupId>,
    /// Groups drawn last frame, back to front.
    drawn: Vec<GroupId>,
    /// The window's size last frame, in points.
    viewport: [f32; 2],
    /// Where the window's content starts, from the corner of the window:
    /// what comes in is measured from there, what is kept from here.
    origin: [f32; 2],
    /// The interface scale last frame, which panes are widened with.
    scale: f32,
    /// Gap a bottom-centered group ([`Anchor::Bottom`]) keeps to the bottom
    /// edge while no dock has been measured ([`set_dock`](Self::set_dock)).
    /// It starts out with room for a dock; an app without one sets it to
    /// its bottom inset.
    pub bottom_edge: f32,
    /// Room the panels keep from the window's edges.
    insets: Insets,
    /// How near an edge comes to another before it snaps; 0 for never.
    snap_distance: f32,
    /// The lines the gesture under way has snapped to.
    snapped: SnapLines,
    /// The bottom dock's last drawn bounds `[x, y, w, h]`: panels keep
    /// clear of it like they do of bottom-docked groups.
    dock: Option<[f32; 4]>,
    next_id: u32,
    /// Bumped on every change worth saving.
    revision: u64,
    /// The pane each section showed last and, while it turns into another,
    /// the one it turns from. By group, and whether it is the lower one.
    turns: HashMap<(GroupId, bool), Turn<P>>,
}

/// See [`PanelLayout::turn`].
struct Turn<P> {
    shown: P,
    from: Option<P>,
    // Keep PanelLayout Send + Sync for thread-safe panes. This flag
    // communicates only its own value, so relaxed ordering suffices.
    busy: Arc<AtomicBool>,
}

impl<P: Pane> Default for PanelLayout<P> {
    /// The app's starting layout ([`Pane::default_groups`]).
    fn default() -> Self {
        PanelLayout::with_groups(P::default_groups())
    }
}

impl<P: Pane> PanelLayout<P> {
    /// A layout of `groups` (panes and anchor), ids in order from 0.
    pub fn with_groups(groups: Vec<(Vec<P>, Anchor)>) -> Self {
        let groups: Vec<PanelGroup<P>> = groups
            .into_iter()
            .enumerate()
            .map(|(i, (panes, anchor))| PanelGroup::new(GroupId(i as u32), panes, anchor))
            .collect();
        let order = groups.iter().map(|g| g.id).collect();
        PanelLayout {
            next_id: groups.len() as u32,
            groups,
            gesture: None,
            bounds: HashMap::new(),
            natural: HashMap::new(),
            order,
            drawn: Vec::new(),
            viewport: [1440.0, 900.0],
            origin: [0.0; 2],
            scale: 1.0,
            bottom_edge: DOCK_GUESS,
            insets: Insets::default(),
            snap_distance: SNAP_DISTANCE,
            snapped: SnapLines::default(),
            dock: None,
            revision: 0,
            turns: HashMap::new(),
        }
    }

    /// Note that a section of group `g` (its `lower` one, or the only one)
    /// shows `shown` this frame.
    ///
    /// # Returns
    ///
    /// The pane it is turning from, if a view transition is under way, and
    /// the flag that says whether it still is, which the transition keeps.
    /// A pane that left the group is not turned from: it is drawn wherever
    /// it went.
    pub(crate) fn turn(
        &mut self,
        g: GroupId,
        lower: bool,
        shown: P,
    ) -> (Option<P>, Arc<AtomicBool>) {
        let section: Vec<P> = match self.group(g) {
            Some(group) if !lower => group.panes.clone(),
            Some(group) => group
                .split
                .as_ref()
                .map(|s| s.panes.clone())
                .unwrap_or_default(),
            None => Vec::new(),
        };
        let turn = self.turns.entry((g, lower)).or_insert_with(|| Turn {
            shown,
            from: None,
            busy: Arc::default(),
        });
        if turn.shown != shown {
            turn.from = Some(std::mem::replace(&mut turn.shown, shown));
            turn.busy.store(true, Ordering::Relaxed);
        } else if !turn.busy.load(Ordering::Relaxed) {
            turn.from = None;
        }
        turn.from = turn.from.filter(|pane| section.contains(pane));
        (turn.from, turn.busy.clone())
    }

    /// Bumped on every change worth saving.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn changed(&mut self) {
        self.revision += 1;
    }

    /// The same layout keeping `insets` from the window's edges.
    pub fn with_insets(mut self, insets: Insets) -> Self {
        self.set_insets(insets);
        self
    }

    /// Room the panels keep from the window's edges.
    pub fn insets(&self) -> Insets {
        self.insets
    }

    /// Keep `insets` from the window's edges: docked groups sit inside
    /// them and moved ones snap to them. They are the app's, so they are
    /// not part of the saved line.
    pub fn set_insets(&mut self, insets: Insets) {
        self.insets = insets.sanitized();
    }

    /// How near, in points, a moved or resized panel's edge comes to an
    /// inset or a neighbor's edge before it snaps to it.
    pub fn snap_distance(&self) -> f32 {
        self.snap_distance
    }

    /// Snap within `points` ([`SNAP_DISTANCE`] to start with); 0 turns
    /// snapping off.
    pub fn set_snap_distance(&mut self, points: f32) {
        self.snap_distance = if points.is_finite() {
            points.max(0.0)
        } else {
            0.0
        };
    }

    /// The lines the move or resize under way has snapped to, for a view
    /// that draws guides. Empty between gestures.
    pub fn snap_lines(&self) -> SnapLines {
        self.snapped
    }

    pub fn group(&self, id: GroupId) -> Option<&PanelGroup<P>> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub(super) fn group_mut(&mut self, id: GroupId) -> Option<&mut PanelGroup<P>> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    /// The group holding `pane`, in either section.
    pub fn group_of(&self, pane: P) -> Option<GroupId> {
        self.groups.iter().find(|g| g.holds(pane)).map(|g| g.id)
    }

    /// The visible panes of group `g`'s lower section, in tab order.
    pub fn visible_below(&self, g: GroupId, visible: &[P]) -> Vec<P> {
        self.group(g)
            .and_then(|group| group.split.as_ref())
            .map(|s| {
                s.panes
                    .iter()
                    .copied()
                    .filter(|p| visible.contains(p))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The tab group `g`'s lower section shows, when both of its sections
    /// have a visible pane.
    pub fn shown_below(&self, g: GroupId, visible: &[P]) -> Option<P> {
        if self.visible_in(g, visible).is_empty() {
            return None;
        }
        let panes = self.visible_below(g, visible);
        self.group(g)?
            .split
            .as_ref()?
            .active
            .filter(|a| panes.contains(a))
            .or_else(|| panes.first().copied())
    }

    /// The panes of group `g` that are visible this frame, in tab order.
    pub fn visible_in(&self, g: GroupId, visible: &[P]) -> Vec<P> {
        self.group(g)
            .map(|group| {
                group
                    .panes
                    .iter()
                    .copied()
                    .filter(|p| visible.contains(p))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The tab group `g` shows: its active pane if visible, else its first
    /// visible pane; with nothing visible above, the lower section's.
    pub fn shown_pane(&self, g: GroupId, visible: &[P]) -> Option<P> {
        let panes = self.visible_in(g, visible);
        let group = self.group(g)?;
        if panes.is_empty() {
            let below = self.visible_below(g, visible);
            return group
                .split
                .as_ref()?
                .active
                .filter(|a| below.contains(a))
                .or_else(|| below.first().copied());
        }
        group
            .active
            .filter(|a| panes.contains(a))
            .or_else(|| panes.first().copied())
    }

    /// Show `pane`'s tab and raise its group.
    pub fn focus(&mut self, pane: P) {
        if let Some(g) = self.group_of(pane) {
            if let Some(group) = self.group_mut(g) {
                match &mut group.split {
                    Some(s) if s.panes.contains(&pane) => s.active = Some(pane),
                    _ => group.active = Some(pane),
                }
                group.minimized = false;
            }
            self.raise(g);
            self.changed();
        }
    }

    /// Bring group `g` to the front.
    pub fn raise(&mut self, g: GroupId) {
        self.order.retain(|&o| o != g);
        self.order.push(g);
    }

    pub fn toggle_minimized(&mut self, g: GroupId) {
        if let Some(group) = self.group_mut(g) {
            group.minimized = !group.minimized;
            self.changed();
        }
    }

    /// Pin group `g` in place, or free it.
    pub fn toggle_locked(&mut self, g: GroupId) {
        if let Some(group) = self.group_mut(g) {
            group.locked = !group.locked;
            self.changed();
        }
    }

    /// Content width of group `g` showing `pane`: the width it was resized
    /// to, else the pane's own.
    pub fn content_width(&self, g: GroupId, pane: P) -> f32 {
        self.group(g)
            .and_then(|group| group.width)
            .unwrap_or_else(|| pane_width(pane, self.scale))
    }

    /// Outer width of group `g` showing `pane`: content plus padding.
    pub fn outer_width(&self, g: GroupId, pane: P) -> f32 {
        self.content_width(g, pane) + 2.0 * theme::PANEL_PAD
    }

    /// Record the groups drawn this frame (back to front) and the window
    /// size, for hit tests between frames, and the interface `scale`
    /// (`theme::tokens(cx).text_scale`): panes never resized are that
    /// much wider, so their text still fits.
    pub fn set_drawn(&mut self, drawn: Vec<GroupId>, viewport: [f32; 2], scale: f32) {
        self.drawn = drawn;
        self.viewport = viewport;
        self.scale = theme::clamp_text_scale(scale);
    }

    /// Record how tall group `g` would be with its whole body showing.
    pub fn set_natural_height(&mut self, g: GroupId, height: f32) {
        self.natural.insert(g, height);
    }

    /// Where the window's content starts in the window, which is not its
    /// corner where the app draws the frame
    /// ([`window_frame`](crate::window_frame)).
    pub(crate) fn set_origin(&mut self, origin: [f32; 2]) {
        self.origin = origin;
    }

    /// The window point `at`, from the corner of the content.
    fn inside(&self, at: [f32; 2]) -> [f32; 2] {
        [at[0] - self.origin[0], at[1] - self.origin[1]]
    }

    /// Record where group `g` was drawn in the window.
    pub fn set_bounds(&mut self, g: GroupId, [x, y, w, h]: [f32; 4]) {
        let [x, y] = self.inside([x, y]);
        self.bounds.insert(g, [x, y, w, h]);
    }

    /// Where group `g` was drawn last in the window's content,
    /// `[x, y, w, h]`.
    pub fn bounds(&self, g: GroupId) -> Option<[f32; 4]> {
        self.bounds.get(&g).copied()
    }
}
