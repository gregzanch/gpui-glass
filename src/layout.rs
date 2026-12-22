//! Where the floating panels sit, and the gestures that change it.
//!
//! [`PanelLayout`] is the model: which panes share a panel (a group shows a
//! tab strip when more than one of its panes is visible), where each group
//! is anchored, where the user dragged it, its size once resized, and
//! whether it is minimized or pinned in place. Groups keep a [`GroupId`]
//! as they merge and split, so per-group state never shifts to another.
//!
//! Gestures: drag a header to move a group, and drop it on another group to
//! merge them into one tabbed group, or on the lower part of another group
//! to split that panel and show the dropped panes below its own; drag a tab
//! out (or the lower section's header) to make it its own group; drag a
//! panel's left, right or bottom edge (or a bottom corner) to resize it,
//! and double-click one to give the panel back its own size; drag the
//! divider of a split panel to share its height. The whole layout is
//! written to and read from one line of the interface prefs
//! ([`PanelLayout::to_pref`], [`PanelLayout::from_pref`]).
//! Not ported: snapping to edges and neighbors.

use std::collections::HashMap;
use std::fmt::Debug;

use super::theme;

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
    /// Along the top left; `0` is the leftmost slot.
    Left(usize),
    /// Down the top right; `0` is the topmost slot, and each later slot
    /// sits under the earlier ones drawn this frame.
    Right(usize),
    /// Centered along the bottom.
    Bottom,
    /// Nowhere in particular: a group split off or opened beside another,
    /// placed by `moved`.
    Free,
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
    fn new(id: GroupId, panes: Vec<P>, anchor: Anchor) -> Self {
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

    fn holds(&self, pane: P) -> bool {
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

/// The lower part of a panel, as a share of its height, where a drop
/// splits it rather than merging.
const SPLIT_ZONE: f32 = 0.3;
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

/// Room kept between a top-docked panel and the bottom edge.
const BOTTOM_MARGIN: f32 = 14.0;
/// Room a bottom-docked panel leaves for the top bar.
const TOP_BAR: f32 = theme::PANEL_TOP;
/// Gap kept to the bottom edge by bottom-docked panels before the dock has
/// been measured: the dock's height plus its margin and a gap.
const DOCK_GUESS: f32 = 84.0;
/// Version tag of the prefs line. Layouts saved before the redesign carry
/// none and are dropped for the new default.
const PREF_VERSION: &str = "2|";
/// The least height a capped panel is squeezed to.
const MIN_ROOM: f32 = 160.0;
/// Height assumed for a bottom panel before it has been drawn once.
const BOTTOM_GUESS: f32 = 280.0;
/// Narrowest and widest a panel's content can be resized to, in points.
pub const CONTENT_WIDTH_RANGE: [f32; 2] = [220.0, 960.0];
/// Shortest a panel can be resized to, in points.
pub const MIN_PANEL_HEIGHT: f32 = 140.0;
/// How far a pressed tab moves before it tears out of its group.
const TEAR_DISTANCE: f32 = 10.0;
/// Where a torn-out tab's new panel is held, from its top-left.
const TEAR_GRAB: [f32; 2] = [64.0, 22.0];
/// Part of a panel kept inside the window when it is dragged or restored.
const KEEP_VISIBLE: f32 = 40.0;

/// A pointer gesture on the panels.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gesture<P> {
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
    /// The interface scale last frame, which panes are widened with.
    scale: f32,
    /// Gap kept to the bottom edge while the dock is unmeasured.
    pub bottom_edge: f32,
    /// The bottom dock's last drawn bounds `[x, y, w, h]`: panels keep
    /// clear of it like they do of bottom-docked groups.
    dock: Option<[f32; 4]>,
    next_id: u32,
    /// Bumped on every change worth saving.
    revision: u64,
}

impl<P: Pane> Default for PanelLayout<P> {
    /// The app's starting layout ([`Pane::default_groups`]).
    fn default() -> Self {
        PanelLayout::with_groups(P::default_groups())
    }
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
    let pad = 2.0 * theme::PANEL_PAD;
    let min_w = CONTENT_WIDTH_RANGE[0] + pad;
    let max_w = (CONTENT_WIDTH_RANGE[1] + pad)
        .min(viewport[0] - 16.0)
        .max(min_w);
    let (mut nx, mut nw, mut nh) = (x, w, h);
    if edges.right {
        nw = (w + delta[0]).clamp(min_w, max_w);
    }
    if edges.left {
        nw = (w - delta[0]).clamp(min_w, max_w);
        nx = x + w - nw;
    }
    if edges.bottom {
        let max_h = (viewport[1] - y - 8.0).max(MIN_PANEL_HEIGHT);
        nh = (h + delta[1]).clamp(MIN_PANEL_HEIGHT, max_h);
    }
    [nx, y, nw, nh]
}

/// `p` inside `[x, y, w, h]`.
fn contains(r: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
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
            scale: 1.0,
            bottom_edge: DOCK_GUESS,
            dock: None,
            revision: 0,
        }
    }

    /// Bumped on every change worth saving.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn changed(&mut self) {
        self.revision += 1;
    }

    pub fn group(&self, id: GroupId) -> Option<&PanelGroup<P>> {
        self.groups.iter().find(|g| g.id == id)
    }

    fn group_mut(&mut self, id: GroupId) -> Option<&mut PanelGroup<P>> {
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

    /// Where group `g` goes in a window of `viewport` points.
    pub fn position(&self, g: GroupId, shown: P, viewport: [f32; 2]) -> Position {
        let Some(group) = self.group(g) else {
            return Position::Top {
                x: theme::EDGE,
                y: theme::PANEL_TOP,
            };
        };
        let w = self.outer_width(g, shown);
        if let Some([x, y]) = group.moved {
            // a window made smaller since keeps the header within reach
            return Position::Top {
                x: x.clamp(KEEP_VISIBLE - w, (viewport[0] - KEEP_VISIBLE).max(0.0)),
                y: y.clamp(0.0, (viewport[1] - KEEP_VISIBLE).max(0.0)),
            };
        }
        match group.anchor {
            Anchor::Left(slot) => {
                // each earlier left slot takes its group's width
                let x = theme::EDGE
                    + self
                        .groups
                        .iter()
                        .filter_map(|o| match o.anchor {
                            Anchor::Left(s) if s < slot => {
                                o.panes.first().map(|&p| self.outer_width(o.id, p))
                            }
                            _ => None,
                        })
                        .map(|w| w + theme::GAP)
                        .sum::<f32>();
                Position::Top {
                    x,
                    y: theme::PANEL_TOP,
                }
            }
            Anchor::Right(slot) => {
                // under each earlier right slot drawn this frame, docked
                let above: f32 = self
                    .groups
                    .iter()
                    .filter(|o| {
                        matches!(o.anchor, Anchor::Right(s) if s < slot)
                            && o.moved.is_none()
                            && self.drawn.contains(&o.id)
                    })
                    .filter_map(|o| self.bounds.get(&o.id))
                    .map(|b| b[3] + theme::GAP)
                    .sum();
                Position::Top {
                    x: (viewport[0] - theme::EDGE - w).max(0.0),
                    y: theme::PANEL_TOP + above,
                }
            }
            Anchor::Bottom => Position::Bottom {
                x: ((viewport[0] - w) * 0.5).max(0.0),
                bottom: self.bottom_gap(viewport),
            },
            Anchor::Free => Position::Top {
                x: ((viewport[0] - w) * 0.5).max(0.0),
                y: theme::PANEL_TOP,
            },
        }
    }

    /// Height group `g` would take uncapped, as last drawn; unknown groups
    /// are assumed to run to the bottom of the window.
    fn natural_height(&self, g: GroupId, top: f32, viewport: [f32; 2]) -> f32 {
        self.natural
            .get(&g)
            .or_else(|| self.bounds.get(&g).map(|b| &b[3]))
            .copied()
            .unwrap_or(viewport[1] - top)
    }

    /// Place every shown group, `(group, pane on show)`, for this frame.
    ///
    /// A bottom-docked group slides
    /// sideways to clear the side columns it would cover (judged by their
    /// uncapped heights, so the result does not depend on the cap below),
    /// or failing a clear gap takes the spot that covers the least. A
    /// top-docked group that still shares columns with it stops above it
    /// and scrolls.
    pub fn arrange(&self, shown: &[(GroupId, P)], viewport: [f32; 2]) -> Vec<(GroupId, Placement)> {
        let docked = |g: GroupId| self.group(g).is_some_and(|group| group.moved.is_none());
        let sides: Vec<[f32; 4]> = shown
            .iter()
            .filter(|&&(g, _)| {
                docked(g)
                    && self.group(g).is_some_and(|group| {
                        matches!(group.anchor, Anchor::Left(_) | Anchor::Right(_))
                    })
            })
            .filter_map(|&(g, pane)| match self.position(g, pane, viewport) {
                Position::Top { x, y } => Some([
                    x,
                    y,
                    self.outer_width(g, pane),
                    self.natural_height(g, y, viewport),
                ]),
                Position::Bottom { .. } => None,
            })
            .collect();
        let placed: Vec<(GroupId, Position)> = shown
            .iter()
            .map(|&(g, pane)| {
                let position = match self.position(g, pane, viewport) {
                    Position::Bottom { x, bottom } if docked(g) => {
                        let w = self.outer_width(g, pane);
                        let h = self.bounds.get(&g).map_or(BOTTOM_GUESS, |b| b[3]);
                        let top = viewport[1] - bottom - h;
                        Position::Bottom {
                            x: slide_clear(x, [top, top + h], w, &sides, viewport[0]),
                            bottom,
                        }
                    }
                    other => other,
                };
                (g, position)
            })
            .collect();
        // where the unmoved bottom groups and the dock sit this frame:
        // [x, top, w]
        let floors: Vec<[f32; 3]> = placed
            .iter()
            .zip(shown)
            .filter_map(|(&(g, position), &(_, pane))| match position {
                Position::Bottom { x, bottom } => {
                    let h = self.bounds.get(&g).map_or(BOTTOM_GUESS, |b| b[3]);
                    Some([x, viewport[1] - bottom - h, self.outer_width(g, pane)])
                }
                Position::Top { .. } => None,
            })
            .chain(self.dock.map(|[x, y, w, _]| [x, y, w]))
            .collect();
        placed
            .into_iter()
            .zip(shown)
            .map(|((g, position), &(_, pane))| {
                let max_height = match position {
                    Position::Top { x, y } => {
                        let w = self.outer_width(g, pane);
                        let floor = floors
                            .iter()
                            .filter(|f| f[0] < x + w && x < f[0] + f[2] && f[1] > y)
                            .map(|f| f[1] - theme::GAP)
                            .fold(viewport[1] - BOTTOM_MARGIN, f32::min);
                        (floor - y).max(MIN_ROOM)
                    }
                    Position::Bottom { bottom, .. } => viewport[1] - bottom - TOP_BAR,
                };
                (
                    g,
                    Placement {
                        position,
                        max_height,
                    },
                )
            })
            .collect()
    }

    /// Record where the bottom dock was drawn, `[x, y, w, h]`.
    pub fn set_dock(&mut self, bounds: [f32; 4]) {
        self.dock = Some(bounds);
    }

    /// Gap a bottom-docked group keeps to the window's bottom edge: above
    /// the dock once it has been measured.
    fn bottom_gap(&self, viewport: [f32; 2]) -> f32 {
        self.dock.map_or(self.bottom_edge, |[_, y, _, _]| {
            viewport[1] - y + theme::GAP
        })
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

    /// Record where group `g` was drawn.
    pub fn set_bounds(&mut self, g: GroupId, bounds: [f32; 4]) {
        self.bounds.insert(g, bounds);
    }

    /// Where group `g` was drawn last, `[x, y, w, h]`.
    pub fn bounds(&self, g: GroupId) -> Option<[f32; 4]> {
        self.bounds.get(&g).copied()
    }

    /// Start dragging group `g` by its header from window point `at`.
    pub fn begin_drag(&mut self, g: GroupId, at: [f32; 2]) {
        let Some(&[x, y, _, _]) = self.bounds.get(&g) else {
            return;
        };
        self.raise(g);
        if self.group(g).is_none_or(|group| group.locked) {
            return;
        }
        self.gesture = Some(Gesture::Move {
            group: g,
            grab: [at[0] - x, at[1] - y],
            target: None,
        });
    }

    /// A tab of group `g` was pressed at `at`: dragged far enough, it tears
    /// out into a group of its own.
    pub fn press_tab(&mut self, g: GroupId, pane: P, at: [f32; 2]) {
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
        let Some(rect) = self.bounds.get(&g).copied() else {
            return;
        };
        let Some(group) = self.group_mut(g) else {
            return;
        };
        if group.locked {
            return;
        }
        // a docked column keeps its outer edge on the window edge, so it
        // stays docked while resized from its inner edge or the bottom
        let stays = group.moved.is_none()
            && match group.anchor {
                Anchor::Left(_) => !edges.left,
                Anchor::Right(_) => !edges.right,
                Anchor::Bottom | Anchor::Free => false,
            };
        if !stays {
            group.moved = Some([rect[0], rect[1]]);
        }
        self.raise(g);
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

    /// Follow the pointer at `at` with the gesture under way.
    pub fn drag_to(&mut self, at: [f32; 2], viewport: [f32; 2]) {
        let Some(gesture) = self.gesture else {
            return;
        };
        match gesture {
            Gesture::Move { group, grab, .. } => {
                let w = self.bounds.get(&group).map_or(200.0, |b| b[2]);
                let x = (at[0] - grab[0])
                    .clamp(KEEP_VISIBLE - w, (viewport[0] - KEEP_VISIBLE).max(0.0));
                let y = (at[1] - grab[1]).clamp(0.0, (viewport[1] - KEEP_VISIBLE).max(0.0));
                if let Some(g) = self.group_mut(group) {
                    g.moved = Some([x, y]);
                }
                let target = self.drop_target(at, group);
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
                        self.drag_to(at, viewport);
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
                let [x, y, w, h] =
                    resize_rect(rect, edges, [at[0] - start[0], at[1] - start[1]], viewport);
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
    fn take_pane(&mut self, g: GroupId, pane: P) -> bool {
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
    fn new_group(&mut self, panes: Vec<P>, top_left: Option<[f32; 2]>) -> GroupId {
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
                theme::EDGE + 28.0 * (open + 1.0),
                theme::PANEL_TOP + 28.0 * (open + 1.0),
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
                    Position::Bottom { x, .. } => [x, theme::PANEL_TOP, bw],
                }
            }
        };
        let right = x + bw + theme::GAP;
        let left = x - theme::GAP - w;
        if right + w <= self.viewport[0] - theme::EDGE * 0.5 {
            [right, y]
        } else if left >= theme::EDGE * 0.5 {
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

    /// The layout as one prefs line: a version tag (`2|`), then groups
    /// separated by ` / `, each
    /// `panes:anchor:x,y:width:height:active:flags:split`, `-` for none,
    /// where `split` is the lower section as `panes;active;fraction`.
    /// Panes without a [`Pane::key`] are left out.
    pub fn to_pref(&self) -> String {
        let num = |v: Option<f32>| v.map_or_else(|| "-".to_string(), |v| format!("{}", v.round()));
        let groups = self
            .order
            .iter()
            .filter_map(|&g| self.group(g))
            .filter_map(|g| {
                let mut panes: Vec<&str> = g.panes.iter().filter_map(|&p| p.key()).collect();
                let below: Vec<&str> = g
                    .split
                    .iter()
                    .flat_map(|s| s.panes.iter())
                    .filter_map(|&p| p.key())
                    .collect();
                let split = match &g.split {
                    Some(s) if !below.is_empty() && !panes.is_empty() => format!(
                        "{};{};{}",
                        below.join(","),
                        s.active.and_then(|p| p.key()).unwrap_or("-"),
                        (s.fraction * 1000.0).round() / 1000.0
                    ),
                    // a section of unsaved panes only: the saved
                    // panes stay in one section
                    _ => {
                        panes.extend(below);
                        "-".into()
                    }
                };
                if panes.is_empty() {
                    return None;
                }
                let anchor = match g.anchor {
                    Anchor::Left(n) => format!("L{n}"),
                    Anchor::Right(n) => format!("R{n}"),
                    Anchor::Bottom => "B".into(),
                    Anchor::Free => "F".into(),
                };
                let moved = g.moved.map_or_else(
                    || "-".to_string(),
                    |[x, y]| format!("{},{}", x.round(), y.round()),
                );
                let active = g.active.and_then(|p| p.key()).unwrap_or("-");
                let flags = format!(
                    "{}{}",
                    if g.minimized { "m" } else { "" },
                    if g.locked { "k" } else { "" }
                );
                Some(format!(
                    "{}:{anchor}:{moved}:{}:{}:{active}:{flags}:{split}",
                    panes.join(","),
                    num(g.width),
                    num(g.height)
                ))
            })
            .collect::<Vec<_>>()
            .join(" / ");
        format!("{PREF_VERSION}{groups}")
    }

    /// Read a layout written by [`to_pref`](Self::to_pref). None if it is
    /// from an older version, malformed or does not hold every pane exactly
    /// once.
    pub fn from_pref(text: &str) -> Option<PanelLayout<P>> {
        let text = text.trim().strip_prefix(PREF_VERSION)?;
        let num = |v: &str| -> Option<Option<f32>> {
            match v {
                "-" => Some(None),
                v => v
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .map(Some),
            }
        };
        let mut groups: Vec<PanelGroup<P>> = Vec::new();
        for part in text.split('/').map(str::trim).filter(|p| !p.is_empty()) {
            let fields: Vec<&str> = part.split(':').collect();
            // lines written before split panels have no eighth field
            let (fields, split) = match fields.as_slice() {
                [rest @ .., split] if rest.len() == 7 => (rest, *split),
                rest if rest.len() == 7 => (rest, "-"),
                _ => return None,
            };
            let [panes, anchor, moved, width, height, active, flags] = fields else {
                return None;
            };
            let panes: Vec<P> = panes
                .split(',')
                .map(|k| P::from_key(k.trim()))
                .collect::<Option<_>>()?;
            let anchor = match *anchor {
                "B" => Anchor::Bottom,
                "F" => Anchor::Free,
                a => match a.split_at_checked(1)? {
                    ("L", n) => Anchor::Left(n.parse().ok()?),
                    ("R", n) => Anchor::Right(n.parse().ok()?),
                    _ => return None,
                },
            };
            let moved = match *moved {
                "-" => None,
                m => {
                    let (x, y) = m.split_once(',')?;
                    Some([num(x)??, num(y)??])
                }
            };
            let id = GroupId(groups.len() as u32);
            let mut group = PanelGroup::new(id, panes, anchor);
            group.moved = moved;
            group.width =
                num(width)?.map(|w| w.clamp(CONTENT_WIDTH_RANGE[0], CONTENT_WIDTH_RANGE[1]));
            group.height = num(height)?.map(|h| h.max(MIN_PANEL_HEIGHT));
            group.active = match *active {
                "-" => None,
                a => Some(P::from_key(a)?),
            };
            group.minimized = flags.contains('m');
            group.locked = flags.contains('k');
            group.split = match split {
                "-" => None,
                s => {
                    let mut parts = s.split(';');
                    let (Some(panes), Some(active), Some(fraction), None) =
                        (parts.next(), parts.next(), parts.next(), parts.next())
                    else {
                        return None;
                    };
                    let panes: Vec<P> = panes
                        .split(',')
                        .map(|k| P::from_key(k.trim()))
                        .collect::<Option<_>>()?;
                    let fraction = num(fraction)??;
                    Some(Split {
                        panes,
                        active: match active {
                            "-" => None,
                            a => Some(P::from_key(a)?),
                        },
                        fraction: fraction.clamp(MIN_SECTION, 1.0 - MIN_SECTION),
                    })
                }
            };
            groups.push(group);
        }
        P::migrate(&mut groups);
        let every_pane_once = P::FIXED.iter().all(|p| {
            groups
                .iter()
                .flat_map(|g: &PanelGroup<P>| g.all_panes())
                .filter(|q| q == p)
                .count()
                == 1
        });
        let count: usize = groups.iter().map(|g| g.all_panes().count()).sum();
        if !every_pane_once || count != P::FIXED.len() {
            return None;
        }
        let mut layout = PanelLayout::with_groups(Vec::new());
        layout.next_id = groups.len() as u32;
        layout.order = groups.iter().map(|g| g.id).collect();
        layout.groups = groups;
        Some(layout)
    }
}

/// The x of a `w` wide bottom panel whose rows are `rows`, moved from `x`
/// to clear the `sides` (`[x, y, w, h]`) it overlaps when there is a gap
/// wide enough, else to whichever of center, left gap edge or right gap
/// edge covers the least side area.
fn slide_clear(x: f32, rows: [f32; 2], w: f32, sides: &[[f32; 4]], width: f32) -> f32 {
    let mid = width * 0.5;
    let overlapping = || {
        sides
            .iter()
            .filter(move |r| r[1] <= rows[1] && r[1] + r[3] >= rows[0])
    };
    let lo = overlapping()
        .filter(|r| r[0] + r[2] * 0.5 < mid)
        .map(|r| r[0] + r[2] + theme::GAP)
        .fold(theme::EDGE, f32::max);
    let hi = overlapping()
        .filter(|r| r[0] + r[2] * 0.5 >= mid)
        .map(|r| r[0] - theme::GAP)
        .fold(width - theme::EDGE, f32::min);
    if hi - lo >= w {
        return x.clamp(lo, hi - w);
    }
    let cover = |at: f32| -> f32 {
        overlapping()
            .map(|r| {
                let ix = (at + w).min(r[0] + r[2]) - at.max(r[0]);
                let iy = rows[1].min(r[1] + r[3]) - rows[0].max(r[1]);
                ix.max(0.0) * iy.max(0.0)
            })
            .sum()
    };
    [x, lo, hi - w]
        .into_iter()
        .min_by(|a, b| cover(*a).total_cmp(&cover(*b)))
        .unwrap_or(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panes of an app like the one this layout was written for: an
    /// outliner, an inspector that can be pinned to an object, readouts,
    /// and settings.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum PaneId {
        Hierarchy,
        Inspector,
        Polar,
        Scope,
        Spectrum,
        Scene,
        Settings,
        Variables,
        /// An inspector pinned to the object with this id.
        PinnedInspector(u64),
    }

    impl Pane for PaneId {
        const FIXED: &'static [Self] = &[
            PaneId::Hierarchy,
            PaneId::Inspector,
            PaneId::Polar,
            PaneId::Scope,
            PaneId::Spectrum,
            PaneId::Scene,
            PaneId::Settings,
            PaneId::Variables,
        ];

        fn width(self) -> f32 {
            match self {
                PaneId::Hierarchy | PaneId::Scene => 264.0,
                PaneId::Inspector | PaneId::PinnedInspector(_) => 288.0,
                PaneId::Polar | PaneId::Scope | PaneId::Spectrum => 288.0,
                PaneId::Settings | PaneId::Variables => 320.0,
            }
        }

        fn key(self) -> Option<&'static str> {
            Some(match self {
                PaneId::Hierarchy => "hierarchy",
                PaneId::Inspector => "inspector",
                PaneId::Polar => "polar",
                PaneId::Scope => "scope",
                PaneId::Spectrum => "spectrum",
                PaneId::Scene => "scene",
                PaneId::Settings => "settings",
                PaneId::Variables => "variables",
                PaneId::PinnedInspector(_) => return None,
            })
        }

        fn default_groups() -> Vec<(Vec<Self>, Anchor)> {
            vec![
                (vec![PaneId::Hierarchy, PaneId::Scene], Anchor::Left(0)),
                (
                    vec![PaneId::Scope, PaneId::Spectrum, PaneId::Polar],
                    Anchor::Right(0),
                ),
                (vec![PaneId::Inspector], Anchor::Right(1)),
                (vec![PaneId::Settings, PaneId::Variables], Anchor::Free),
            ]
        }

        /// Lines written before the Variables pane: it joins Settings.
        fn migrate(groups: &mut Vec<PanelGroup<Self>>) {
            if groups.iter().any(|g| g.holds(PaneId::Variables)) {
                return;
            }
            if let Some(g) = groups
                .iter_mut()
                .find(|g| g.panes.contains(&PaneId::Settings))
            {
                let at = g
                    .panes
                    .iter()
                    .position(|&p| p == PaneId::Settings)
                    .unwrap_or(0);
                g.panes.insert(at + 1, PaneId::Variables);
            } else if let Some(s) = groups.iter_mut().find_map(|g| {
                g.split
                    .as_mut()
                    .filter(|s| s.panes.contains(&PaneId::Settings))
            }) {
                s.panes.push(PaneId::Variables);
            }
        }
    }

    type PanelLayout = super::PanelLayout<PaneId>;

    /// Pinned inspectors, as an app builds them from [`PanelLayout::pin`],
    /// [`PanelLayout::open_beside`] and [`PanelLayout::unpin`].
    trait Pins {
        fn open_inspector(&mut self, id: u64);
        fn unpin_inspector(&mut self, id: u64);
        fn sync_pins(&mut self, pinned: &[u64]);
    }

    impl Pins for PanelLayout {
        fn open_inspector(&mut self, id: u64) {
            let open = self
                .panes()
                .filter(|p| matches!(p, PaneId::PinnedInspector(_)))
                .count();
            self.open_beside(PaneId::PinnedInspector(id), PaneId::Inspector, open);
        }

        fn unpin_inspector(&mut self, id: u64) {
            self.unpin(PaneId::PinnedInspector(id), PaneId::Inspector);
        }

        fn sync_pins(&mut self, pinned: &[u64]) {
            let stale: Vec<PaneId> = self
                .panes()
                .filter(|p| matches!(p, PaneId::PinnedInspector(id) if !pinned.contains(id)))
                .collect();
            for pane in stale {
                self.remove_pane(pane);
            }
            for &id in pinned {
                if self.group_of(PaneId::PinnedInspector(id)).is_none() {
                    self.pin(PaneId::Inspector, PaneId::PinnedInspector(id));
                }
            }
        }
    }

    const G0: GroupId = GroupId(0);
    const G1: GroupId = GroupId(1);
    const G2: GroupId = GroupId(2);
    const G3: GroupId = GroupId(3);
    const VP: [f32; 2] = [1440.0, 900.0];

    /// The pre-redesign arrangement (hierarchy and inspector top left, a
    /// tabbed right group, the plots along the bottom): four groups that
    /// exercise every anchor, for the tests of the layout's mechanics.
    fn classic() -> PanelLayout {
        PanelLayout::with_groups(vec![
            (vec![PaneId::Hierarchy], Anchor::Left(0)),
            (vec![PaneId::Inspector], Anchor::Left(1)),
            (
                vec![
                    PaneId::Polar,
                    PaneId::Scene,
                    PaneId::Settings,
                    PaneId::Variables,
                ],
                Anchor::Right(0),
            ),
            (vec![PaneId::Scope, PaneId::Spectrum], Anchor::Bottom),
        ])
    }

    fn placement(
        l: &PanelLayout,
        shown: &[(GroupId, PaneId)],
        vp: [f32; 2],
        g: GroupId,
    ) -> Placement {
        l.arrange(shown, vp)
            .into_iter()
            .find(|&(o, _)| o == g)
            .map(|(_, p)| p)
            .expect("group is shown")
    }

    const DEFAULT_SHOWN: [(GroupId, PaneId); 3] = [
        (G0, PaneId::Hierarchy),
        (G1, PaneId::Inspector),
        (G3, PaneId::Scope),
    ];

    fn every_pane_once(l: &PanelLayout) {
        for &pane in PaneId::FIXED {
            let count = l.groups.iter().filter(|g| g.panes.contains(&pane)).count();
            assert_eq!(count, 1, "{pane:?}");
        }
        assert!(l.groups.iter().all(|g| !g.panes.is_empty()));
        assert_eq!(l.order.len(), l.groups.len());
    }

    /// The classic layout with all its groups drawn at known bounds.
    fn drawn_layout() -> PanelLayout {
        let mut l = classic();
        l.set_bounds(G0, [32.0, 96.0, 284.0, 300.0]);
        l.set_bounds(G1, [328.0, 96.0, 344.0, 400.0]);
        l.set_bounds(G2, [1084.0, 96.0, 324.0, 500.0]);
        l.set_bounds(G3, [508.0, 600.0, 424.0, 260.0]);
        l.set_drawn(vec![G0, G1, G2, G3], VP, 1.0);
        l
    }

    #[test]
    fn panes_widen_with_the_scale_the_layout_is_told() {
        let mut l = classic();
        assert_eq!(l.content_width(G0, PaneId::Hierarchy), 264.0, "100%");
        l.set_drawn(Vec::new(), VP, 1.25);
        assert_eq!(l.content_width(G0, PaneId::Hierarchy), 330.0);
        assert_eq!(
            l.outer_width(G0, PaneId::Hierarchy),
            330.0 + 2.0 * theme::PANEL_PAD
        );
        assert_eq!(pane_width(PaneId::Settings, 1.25), 400.0);
        // a scale gpui cannot honor is clamped like the theme's own
        l.set_drawn(Vec::new(), VP, 9.0);
        assert_eq!(
            l.content_width(G0, PaneId::Hierarchy),
            264.0 * theme::TEXT_SCALE_MAX
        );
        // a second layout is not told, and stays at 100%
        assert_eq!(classic().content_width(G0, PaneId::Hierarchy), 264.0);
    }

    #[test]
    fn the_plots_slide_clear_of_a_tall_inspector() {
        for vp in [[1440.0, 900.0], [1280.0, 800.0], [1920.0, 1080.0]] {
            let mut l = classic();
            l.set_bounds(G3, [0.0, 0.0, 424.0, 260.0]);
            // the inspector wants more than the window has
            l.set_natural_height(G1, 2000.0);
            let inspector = placement(&l, &DEFAULT_SHOWN, vp, G1);
            let Position::Top { x: ix, y: iy } = inspector.position else {
                panic!("inspector docks at the top")
            };
            let Position::Bottom { x: sx, .. } = placement(&l, &DEFAULT_SHOWN, vp, G3).position
            else {
                panic!("scope docks at the bottom")
            };
            let inspector_right = ix + l.outer_width(G1, PaneId::Inspector);
            assert!(sx >= inspector_right + theme::GAP - 0.01, "{vp:?}: {sx}");
            assert_eq!(inspector.max_height, vp[1] - BOTTOM_MARGIN - iy, "{vp:?}");
        }
    }

    #[test]
    fn a_short_side_panel_leaves_the_plots_centered() {
        let mut l = classic();
        l.set_bounds(G3, [0.0, 0.0, 424.0, 260.0]);
        l.set_natural_height(G0, 300.0);
        l.set_natural_height(G1, 300.0);
        let Position::Bottom { x, .. } = placement(&l, &DEFAULT_SHOWN, VP, G3).position else {
            panic!()
        };
        assert_eq!(x, (VP[0] - l.outer_width(G3, PaneId::Scope)) * 0.5);
    }

    #[test]
    fn with_no_gap_a_top_panel_stops_above_the_plots() {
        let mut l = classic();
        // a window too narrow for the plots beside the left column and the
        // right column
        let vp = [1100.0, 800.0];
        let shown = [
            (G0, PaneId::Hierarchy),
            (G1, PaneId::Inspector),
            (G2, PaneId::Scene),
            (G3, PaneId::Scope),
        ];
        l.set_bounds(G3, [0.0, 0.0, 424.0, 260.0]);
        for g in [G0, G1, G2] {
            l.set_natural_height(g, 2000.0);
        }
        let placed = l.arrange(&shown, vp);
        let rect = |i: usize| {
            let (g, p) = placed[i];
            let w = l.outer_width(g, shown[i].1);
            match p.position {
                Position::Top { x, y } => [x, y, w, p.max_height],
                Position::Bottom { x, bottom } => [x, vp[1] - bottom - 260.0, w, 260.0],
            }
        };
        let scope = rect(3);
        for i in 0..3 {
            let r = rect(i);
            let cols = r[0] < scope[0] + scope[2] && scope[0] < r[0] + r[2];
            let rows = r[1] < scope[1] + scope[3] && scope[1] < r[1] + r[3];
            assert!(
                !(cols && rows),
                "group {i} overlaps the plots: {r:?} {scope:?}"
            );
        }
    }

    #[test]
    fn every_pane_starts_in_exactly_one_group() {
        every_pane_once(&PanelLayout::default());
        every_pane_once(&classic());
    }

    /// The default's groups: outliner card, readouts, inspector, settings.
    const OUTLINER: GroupId = G0;
    const READOUTS: GroupId = G1;
    const INSPECTOR: GroupId = G2;

    #[test]
    fn the_default_puts_the_outliner_left_and_readouts_above_the_inspector() {
        let mut l = PanelLayout::default();
        assert_eq!(l.group_of(PaneId::Scene), Some(OUTLINER));
        assert_eq!(
            l.position(OUTLINER, PaneId::Hierarchy, VP),
            Position::Top {
                x: theme::EDGE,
                y: theme::PANEL_TOP
            }
        );
        let right_x = VP[0] - theme::EDGE - l.outer_width(INSPECTOR, PaneId::Inspector);
        // no readouts drawn: the inspector takes the top of the column
        assert_eq!(
            l.position(INSPECTOR, PaneId::Inspector, VP),
            Position::Top {
                x: right_x,
                y: theme::PANEL_TOP
            }
        );
        // readouts drawn 300 tall: the inspector sits under them
        l.set_bounds(READOUTS, [right_x, theme::PANEL_TOP, 316.0, 300.0]);
        l.set_drawn(vec![OUTLINER, READOUTS, INSPECTOR], VP, 1.0);
        assert_eq!(
            l.position(INSPECTOR, PaneId::Inspector, VP),
            Position::Top {
                x: right_x,
                y: theme::PANEL_TOP + 300.0 + theme::GAP
            }
        );
        // a readouts group dragged away no longer pushes it down
        l.begin_drag(READOUTS, [right_x + 10.0, theme::PANEL_TOP + 10.0]);
        l.drag_to([600.0, 300.0], VP);
        l.end_drag();
        assert_eq!(
            l.position(INSPECTOR, PaneId::Inspector, VP),
            Position::Top {
                x: right_x,
                y: theme::PANEL_TOP
            }
        );
    }

    #[test]
    fn panels_keep_clear_of_the_dock() {
        let dock = [100.0, 832.0, 1240.0, 50.0];
        // a side panel over the dock's columns stops above it
        let mut l = PanelLayout::default();
        l.set_dock(dock);
        l.set_natural_height(INSPECTOR, 2000.0);
        let shown = [(INSPECTOR, PaneId::Inspector)];
        let p = placement(&l, &shown, VP, INSPECTOR);
        let Position::Top { y, .. } = p.position else {
            panic!("the inspector docks at the top")
        };
        assert_eq!(p.max_height, dock[1] - theme::GAP - y);
        // a bottom-docked group sits on top of it
        let mut l = classic();
        assert_eq!(
            l.position(G3, PaneId::Scope, VP),
            Position::Bottom {
                x: (VP[0] - l.outer_width(G3, PaneId::Scope)) * 0.5,
                bottom: DOCK_GUESS
            },
            "before the dock is measured"
        );
        l.set_dock(dock);
        let Position::Bottom { bottom, .. } = l.position(G3, PaneId::Scope, VP) else {
            panic!("the plots dock at the bottom")
        };
        assert_eq!(bottom, VP[1] - dock[1] + theme::GAP);
    }

    #[test]
    fn the_inspector_sits_right_of_the_hierarchy() {
        let l = classic();
        let Position::Top { x: hx, .. } = l.position(G0, PaneId::Hierarchy, VP) else {
            panic!()
        };
        let Position::Top { x: ix, .. } = l.position(G1, PaneId::Inspector, VP) else {
            panic!()
        };
        assert_eq!(hx, theme::EDGE);
        assert_eq!(
            ix,
            theme::EDGE + l.outer_width(G0, PaneId::Hierarchy) + theme::GAP
        );
        let Position::Top { x: rx, .. } = l.position(G2, PaneId::Polar, VP) else {
            panic!()
        };
        assert_eq!(rx + l.outer_width(G2, PaneId::Polar) + theme::EDGE, 1440.0);
        assert!(matches!(
            l.position(G3, PaneId::Scope, VP),
            Position::Bottom { .. }
        ));
    }

    #[test]
    fn dragging_moves_a_group_and_raises_it() {
        let mut l = classic();
        l.set_bounds(G0, [32.0, 96.0, 284.0, 300.0]);
        l.begin_drag(G0, [50.0, 100.0]);
        assert!(l.dragging());
        assert_eq!(l.order.last(), Some(&G0));
        l.drag_to([150.0, 300.0], VP);
        l.end_drag();
        assert_eq!(l.group(G0).and_then(|g| g.moved), Some([132.0, 296.0]));
        assert_eq!(
            l.position(G0, PaneId::Hierarchy, VP),
            Position::Top { x: 132.0, y: 296.0 }
        );
    }

    #[test]
    fn tabs_fall_back_to_the_first_visible_pane() {
        let mut l = classic();
        let visible = [PaneId::Scene, PaneId::Settings];
        assert_eq!(l.shown_pane(G2, &visible), Some(PaneId::Scene));
        l.focus(PaneId::Settings);
        assert_eq!(l.shown_pane(G2, &visible), Some(PaneId::Settings));
        assert_eq!(l.shown_pane(G2, &[PaneId::Scene]), Some(PaneId::Scene));
        assert_eq!(l.shown_pane(G3, &visible), None);
    }

    #[test]
    fn dropping_a_panel_on_another_merges_them() {
        let mut l = drawn_layout();
        l.begin_drag(G0, [100.0, 110.0]);
        // over the right group, which is drawn behind nothing
        l.drag_to([1200.0, 300.0], VP);
        assert_eq!(l.merge_target(), Some((G2, DropKind::Merge)));
        l.end_drag();
        assert!(l.group(G0).is_none(), "the dragged group is gone");
        let right = l.group(G2).expect("target kept");
        assert_eq!(right.panes.last(), Some(&PaneId::Hierarchy));
        assert_eq!(right.active, Some(PaneId::Hierarchy));
        assert_eq!(right.moved, None, "the target keeps its place");
        every_pane_once(&l);
    }

    #[test]
    fn dropping_on_empty_space_only_moves() {
        let mut l = drawn_layout();
        l.begin_drag(G0, [100.0, 110.0]);
        l.drag_to([700.0, 300.0], VP);
        assert_eq!(l.merge_target(), None);
        l.end_drag();
        assert_eq!(l.groups.len(), 4);
        assert!(l.group(G0).and_then(|g| g.moved).is_some());
    }

    #[test]
    fn a_locked_group_neither_moves_nor_takes_a_drop() {
        let mut l = drawn_layout();
        l.toggle_locked(G2);
        l.begin_drag(G2, [1100.0, 110.0]);
        assert!(!l.dragging());
        l.begin_drag(G0, [100.0, 110.0]);
        l.drag_to([1200.0, 300.0], VP);
        assert_eq!(l.merge_target(), None);
        l.begin_resize(G2, ResizeEdges::RIGHT, [1408.0, 200.0]);
        assert!(!l.dragging() || l.merge_target().is_none());
    }

    #[test]
    fn a_dragged_tab_tears_out_into_its_own_group() {
        let mut l = drawn_layout();
        l.press_tab(G2, PaneId::Scene, [1150.0, 120.0]);
        // a small wobble is still a click
        l.drag_to([1153.0, 122.0], VP);
        assert_eq!(l.groups.len(), 4);
        l.drag_to([800.0, 400.0], VP);
        assert_eq!(l.groups.len(), 5);
        let new = l.group_of(PaneId::Scene).expect("scene has a group");
        assert_ne!(new, G2);
        assert!(!l
            .group(G2)
            .is_some_and(|g| g.panes.contains(&PaneId::Scene)));
        assert_eq!(
            l.group(new).and_then(|g| g.moved),
            Some([800.0 - TEAR_GRAB[0], 400.0 - TEAR_GRAB[1]])
        );
        assert!(l.dragging(), "the torn tab keeps following the pointer");
        l.end_drag();
        every_pane_once(&l);
    }

    #[test]
    fn a_torn_tab_can_be_dropped_into_another_group() {
        let mut l = drawn_layout();
        l.press_tab(G2, PaneId::Settings, [1150.0, 120.0]);
        l.drag_to([600.0, 650.0], VP);
        assert_eq!(l.merge_target(), Some((G3, DropKind::Merge)));
        l.end_drag();
        let plots = l.group(G3).expect("plots");
        assert!(plots.panes.contains(&PaneId::Settings));
        assert_eq!(l.groups.len(), 4);
        every_pane_once(&l);
    }

    #[test]
    fn the_only_pane_of_a_group_does_not_split() {
        let mut l = drawn_layout();
        assert_eq!(l.tear_out(G0, PaneId::Hierarchy, [0.0, 0.0]), None);
    }

    #[test]
    fn resizing_keeps_to_the_limits() {
        let pad = 2.0 * theme::PANEL_PAD;
        let r = resize_rect(
            [100.0, 100.0, 300.0, 400.0],
            ResizeEdges::RIGHT,
            [50.0, 9.0],
            VP,
        );
        assert_eq!(r, [100.0, 100.0, 350.0, 400.0]);
        let r = resize_rect(
            [100.0, 100.0, 300.0, 400.0],
            ResizeEdges::LEFT,
            [-50.0, 0.0],
            VP,
        );
        assert_eq!(r, [50.0, 100.0, 350.0, 400.0], "the right edge stays");
        let r = resize_rect(
            [100.0, 100.0, 300.0, 400.0],
            ResizeEdges::BOTTOM_LEFT,
            [500.0, -900.0],
            VP,
        );
        assert_eq!(r[2], CONTENT_WIDTH_RANGE[0] + pad);
        assert_eq!(r[0] + r[2], 400.0);
        assert_eq!(r[3], MIN_PANEL_HEIGHT);
        let r = resize_rect(
            [100.0, 100.0, 300.0, 400.0],
            ResizeEdges::BOTTOM_RIGHT,
            [5000.0, 5000.0],
            VP,
        );
        assert_eq!(r[2], CONTENT_WIDTH_RANGE[1] + pad);
        assert_eq!(
            r[3],
            VP[1] - 100.0 - 8.0,
            "stops short of the window bottom"
        );
    }

    #[test]
    fn resizing_a_left_column_keeps_it_docked() {
        let mut l = drawn_layout();
        l.begin_resize(G0, ResizeEdges::BOTTOM_RIGHT, [316.0, 396.0]);
        l.drag_to([366.0, 456.0], VP);
        l.end_drag();
        let g = l.group(G0).expect("hierarchy");
        assert_eq!(g.moved, None);
        assert_eq!(g.width, Some(284.0 + 50.0 - 2.0 * theme::PANEL_PAD));
        assert_eq!(g.height, Some(360.0));
        // the inspector moves along with the wider hierarchy
        let Position::Top { x, .. } = l.position(G1, PaneId::Inspector, VP) else {
            panic!()
        };
        assert_eq!(x, theme::EDGE + 334.0 + theme::GAP);
    }

    #[test]
    fn resizing_a_right_column_from_its_inner_edge_keeps_it_docked() {
        let mut l = drawn_layout();
        l.begin_resize(G2, ResizeEdges::LEFT, [1084.0, 200.0]);
        l.drag_to([1034.0, 200.0], VP);
        l.end_drag();
        let g = l.group(G2).expect("right group");
        assert_eq!(g.moved, None);
        assert_eq!(g.width, Some(374.0 - 2.0 * theme::PANEL_PAD));
        // its right edge stays on the window edge
        let Position::Top { x, .. } = l.position(G2, PaneId::Polar, VP) else {
            panic!()
        };
        assert_eq!(x + l.outer_width(G2, PaneId::Polar) + theme::EDGE, VP[0]);
    }

    #[test]
    fn resizing_a_column_from_its_outer_edge_frees_it() {
        let mut l = drawn_layout();
        l.begin_resize(G2, ResizeEdges::RIGHT, [1407.0, 200.0]);
        l.drag_to([1387.0, 200.0], VP);
        l.end_drag();
        assert_eq!(l.group(G2).and_then(|g| g.moved), Some([1084.0, 96.0]));
        let mut l = drawn_layout();
        l.begin_resize(G0, ResizeEdges::LEFT, [32.0, 200.0]);
        l.end_drag();
        assert_eq!(l.group(G0).and_then(|g| g.moved), Some([32.0, 96.0]));
    }

    #[test]
    fn pinning_moves_the_selection_inspector_beside() {
        let mut l = drawn_layout();
        l.sync_pins(&[7]);
        assert_eq!(l.group_of(PaneId::PinnedInspector(7)), Some(G1));
        let g = l.group_of(PaneId::Inspector).expect("new inspector group");
        assert_ne!(g, G1);
        assert_eq!(
            l.group(g).and_then(|g| g.moved),
            Some([328.0 + 344.0 + theme::GAP, 96.0])
        );
        // unchanged pins leave the layout alone
        let before = l.groups.clone();
        l.sync_pins(&[7]);
        assert_eq!(l.groups, before);
        // unpinning in place puts the inspector back in the pinned spot
        l.unpin_inspector(7);
        assert_eq!(l.group_of(PaneId::Inspector), Some(G1));
        assert!(l.group(g).is_none());
        every_pane_once(&l);
    }

    #[test]
    fn pinning_a_right_column_inspector_opens_the_next_to_its_left() {
        let mut l = PanelLayout::default();
        let w = l.outer_width(INSPECTOR, PaneId::Inspector);
        let x = VP[0] - theme::EDGE - w;
        l.set_bounds(INSPECTOR, [x, 400.0, w, 300.0]);
        l.set_drawn(vec![OUTLINER, INSPECTOR], VP, 1.0);
        l.sync_pins(&[7]);
        let g = l.group_of(PaneId::Inspector).expect("new inspector group");
        assert_eq!(
            l.group(g).and_then(|g| g.moved),
            Some([x - theme::GAP - w, 400.0])
        );
        every_pane_once(&l);
    }

    #[test]
    fn a_closed_pin_leaves_its_group() {
        let mut l = drawn_layout();
        l.sync_pins(&[7, 9]);
        assert!(l.group_of(PaneId::PinnedInspector(9)).is_some());
        l.sync_pins(&[9]);
        assert!(l.group_of(PaneId::PinnedInspector(7)).is_none());
        assert!(l.group(G1).is_none(), "the emptied group goes");
        every_pane_once(&l);
    }

    #[test]
    fn the_layout_round_trips_through_the_prefs() {
        let mut l = drawn_layout();
        l.begin_drag(G0, [100.0, 110.0]);
        l.drag_to([1200.0, 300.0], VP);
        l.end_drag();
        l.press_tab(G2, PaneId::Scene, [1150.0, 120.0]);
        l.drag_to([800.0, 400.0], VP);
        l.end_drag();
        l.begin_resize(G3, ResizeEdges::BOTTOM_RIGHT, [900.0, 850.0]);
        l.drag_to([950.0, 870.0], VP);
        l.end_drag();
        l.toggle_minimized(G3);
        l.toggle_locked(G3);
        l.sync_pins(&[3]);
        let text = l.to_pref();
        assert!(!text.contains('\n'));
        let back = PanelLayout::from_pref(&text).expect("parses");
        every_pane_once(&back);
        assert_eq!(back.to_pref(), text);
        let plots = back
            .group(back.group_of(PaneId::Scope).expect("scope"))
            .expect("group");
        assert!(plots.minimized && plots.locked);
        assert!(plots.width.is_some() && plots.height.is_some());
    }

    #[test]
    fn a_line_saved_before_the_variables_pane_puts_it_after_settings() {
        let old = classic().to_pref().replace(",variables", "");
        assert!(!old.contains("variables"));
        let l = PanelLayout::from_pref(&old).expect("still read");
        every_pane_once(&l);
        let g = l
            .groups
            .iter()
            .find(|g| g.panes.contains(&PaneId::Settings))
            .unwrap();
        assert_eq!(
            g.panes,
            [
                PaneId::Polar,
                PaneId::Scene,
                PaneId::Settings,
                PaneId::Variables
            ]
        );
    }

    #[test]
    fn a_bad_prefs_line_is_refused() {
        assert!(PanelLayout::from_pref("").is_none());
        assert!(PanelLayout::from_pref("hierarchy:L0:-:-:-:-:").is_none());
        let good = classic().to_pref();
        // a line saved before the redesign (no version) gives the default
        let unversioned = good.strip_prefix(PREF_VERSION).expect("versioned");
        assert!(PanelLayout::from_pref(unversioned).is_none());
        assert!(PanelLayout::from_pref(&PanelLayout::default().to_pref()).is_some());
        assert!(PanelLayout::from_pref(&good.replace(":R0:", ":Rx:")).is_none());
        assert!(PanelLayout::from_pref(&good).is_some());
        assert!(PanelLayout::from_pref(&good.replace("scope", "nope")).is_none());
        assert!(PanelLayout::from_pref(&format!("{good} / scene:R:-:-:-:-:")).is_none());
        assert!(PanelLayout::from_pref(&good.replace(":L1:", ":Lx:")).is_none());
    }

    #[test]
    fn dropping_on_a_panels_lower_part_splits_it() {
        let mut l = drawn_layout();
        // drag the bottom group by its header over the hierarchy's top half
        l.begin_drag(G3, [520.0, 610.0]);
        l.drag_to([100.0, 120.0], VP);
        assert_eq!(l.merge_target(), Some((G0, DropKind::Merge)));
        // its lower part asks for a split
        l.drag_to([100.0, 380.0], VP);
        assert_eq!(l.merge_target(), Some((G0, DropKind::Split)));
        l.end_drag();
        let g = l.group(G0).unwrap();
        assert!(l.group(G3).is_none());
        assert_eq!(g.panes, vec![PaneId::Hierarchy]);
        let split = g.split.as_ref().expect("split");
        assert_eq!(split.panes, vec![PaneId::Scope, PaneId::Spectrum]);
        assert_eq!(split.fraction, SPLIT_FRACTION);
        assert_eq!(g.height, Some(SPLIT_HEIGHT), "room for both sections");
        let visible = [PaneId::Hierarchy, PaneId::Scope, PaneId::Spectrum];
        assert_eq!(l.shown_pane(G0, &visible), Some(PaneId::Hierarchy));
        assert_eq!(l.shown_below(G0, &visible), Some(PaneId::Scope));
        l.focus(PaneId::Spectrum);
        assert_eq!(l.shown_below(G0, &visible), Some(PaneId::Spectrum));
        assert_eq!(l.shown_pane(G0, &visible), Some(PaneId::Hierarchy));
        // with nothing visible above, the lower panes show as the panel
        assert_eq!(l.shown_pane(G0, &[PaneId::Scope]), Some(PaneId::Scope));
        assert_eq!(l.shown_below(G0, &[PaneId::Scope]), None);
        assert_eq!(l.group_of(PaneId::Scope), Some(G0));
    }

    #[test]
    fn a_split_comes_apart_by_tearing_out_or_joining_the_tabs() {
        let mut l = drawn_layout();
        l.split_into(G3, G0);
        // tearing out the last lower pane ends the split
        l.press_tab(G0, PaneId::Scope, [100.0, 500.0]);
        l.drag_to([300.0, 520.0], VP);
        l.end_drag();
        let g = l.group(G0).unwrap();
        assert_eq!(g.split.as_ref().unwrap().panes, vec![PaneId::Spectrum]);
        l.press_tab(G0, PaneId::Spectrum, [100.0, 500.0]);
        l.drag_to([300.0, 520.0], VP);
        l.end_drag();
        assert!(l.group(G0).unwrap().split.is_none());
        // join puts the lower panes in the upper tabs
        let mut l = drawn_layout();
        l.split_into(G3, G0);
        l.unsplit(G0);
        let g = l.group(G0).unwrap();
        assert!(g.split.is_none());
        assert_eq!(
            g.panes,
            vec![PaneId::Hierarchy, PaneId::Scope, PaneId::Spectrum]
        );
        // emptying the upper section lifts the lower one into its place
        let mut l = drawn_layout();
        l.split_into(G3, G0);
        l.remove_pane(PaneId::Hierarchy);
        let g = l.group(G0).unwrap();
        assert_eq!(g.panes, vec![PaneId::Scope, PaneId::Spectrum]);
        assert!(g.split.is_none());
    }

    #[test]
    fn the_divider_shares_the_height_and_double_click_evens_it() {
        let mut l = drawn_layout();
        l.split_into(G3, G0);
        l.begin_divider(G0, [100.0, 300.0], 400.0);
        l.drag_to([100.0, 380.0], VP);
        let f = l.group(G0).unwrap().split.as_ref().unwrap().fraction;
        assert!((f - 0.7).abs() < 1e-5, "{f}");
        // it stops short of squeezing either section away
        l.drag_to([100.0, 2000.0], VP);
        let f = l.group(G0).unwrap().split.as_ref().unwrap().fraction;
        assert!((f - (1.0 - MIN_SECTION)).abs() < 1e-5, "{f}");
        l.end_drag();
        l.reset_divider(G0);
        let f = l.group(G0).unwrap().split.as_ref().unwrap().fraction;
        assert_eq!(f, SPLIT_FRACTION);
    }

    #[test]
    fn double_clicking_an_edge_gives_back_the_panels_own_size() {
        let mut l = drawn_layout();
        l.begin_resize(G2, ResizeEdges::BOTTOM_LEFT, [1084.0, 596.0]);
        l.drag_to([1000.0, 700.0], VP);
        l.end_drag();
        let g = l.group(G2).unwrap();
        assert!(g.width.is_some() && g.height.is_some());
        l.reset_size(G2, ResizeEdges::RIGHT);
        let g = l.group(G2).unwrap();
        assert_eq!(g.width, None);
        assert!(g.height.is_some(), "a side edge leaves the height");
        l.reset_size(G2, ResizeEdges::BOTTOM);
        assert_eq!(l.group(G2).unwrap().height, None);
        // a pinned panel keeps its size
        l.begin_resize(G2, ResizeEdges::RIGHT, [1408.0, 300.0]);
        l.drag_to([1300.0, 300.0], VP);
        l.end_drag();
        l.toggle_locked(G2);
        l.reset_size(G2, ResizeEdges::RIGHT);
        assert!(l.group(G2).unwrap().width.is_some());
    }

    #[test]
    fn a_split_survives_the_prefs_line_and_old_lines_still_read() {
        let mut l = PanelLayout::default();
        let scope = l.group_of(PaneId::Scope).unwrap();
        let hier = l.group_of(PaneId::Hierarchy).unwrap();
        l.split_into(scope, hier);
        if let Some(s) = l.group_mut(hier).and_then(|g| g.split.as_mut()) {
            s.fraction = 0.625;
        }
        let line = l.to_pref();
        let back = PanelLayout::from_pref(&line).expect("reads back");
        let g = back
            .group(back.group_of(PaneId::Hierarchy).unwrap())
            .unwrap();
        let split = g.split.as_ref().expect("split kept");
        assert_eq!(
            split.panes,
            vec![PaneId::Scope, PaneId::Spectrum, PaneId::Polar]
        );
        assert_eq!(split.fraction, 0.625);
        assert_eq!(back.to_pref(), line);
        // a line from before split panels: seven fields a group
        let old = "2|hierarchy,scene:L0:-:-:-:-: / scope,spectrum,polar:R0:-:-:-:-: / \
                   inspector:R1:-:-:-:-: / settings:F:-:-:-:-:";
        let old = old
            .replace("\\\n", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let l = PanelLayout::from_pref(&old).expect("an older line reads");
        assert!(l.groups.iter().all(|g| g.split.is_none()));
        // a pane held twice (here in a split and in another group) is
        // refused, as is a malformed split
        let twice = old.replacen("L0:-:-:-:-:", "L0:-:-:-:-::spectrum;-;0.5", 1);
        assert!(PanelLayout::from_pref(&twice).is_none());
        let malformed = old.replacen("L0:-:-:-:-:", "L0:-:-:-:-::spectrum", 1);
        assert!(PanelLayout::from_pref(&malformed).is_none());
    }

    #[test]
    fn opening_an_objects_properties_adds_a_panel_beside_the_inspector() {
        let mut l = PanelLayout::default();
        l.set_drawn(Vec::new(), VP, 1.0);
        let inspector = l.group_of(PaneId::Inspector).unwrap();
        l.open_inspector(7);
        l.open_inspector(9);
        // the selection's inspector stays where it was
        assert_eq!(l.group_of(PaneId::Inspector), Some(inspector));
        let a = l.group_of(PaneId::PinnedInspector(7)).unwrap();
        let b = l.group_of(PaneId::PinnedInspector(9)).unwrap();
        assert!(a != b && a != inspector && b != inspector);
        let (pa, pb) = (l.group(a).unwrap().moved, l.group(b).unwrap().moved);
        assert!(pa.is_some() && pa != pb, "each opens in its own place");
        // opening one again raises it rather than adding another
        let count = l.groups.len();
        l.open_inspector(7);
        assert_eq!(l.groups.len(), count);
        assert_eq!(l.order.last(), Some(&a));
        // and pins sync leaves them alone
        l.sync_pins(&[7, 9]);
        assert_eq!(l.groups.len(), count);
        l.sync_pins(&[9]);
        assert!(l.group_of(PaneId::PinnedInspector(7)).is_none());
    }
}
