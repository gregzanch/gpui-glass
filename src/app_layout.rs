//! The window's layout: sections side by side or stacked, nested as
//! needed, with dividers that drag.
//!
//! Where [`PanelLayout`](crate::layout::PanelLayout) floats panels the
//! user arranges, [`Layout`] tiles the window the way the app says: a row
//! or a column of [`Section`]s and further layouts. A section is a glass
//! card with an optional title, or [`plain`](Section::plain) for the part
//! that shows the scene. Each child is a fixed size
//! ([`size`](Section::size)) or shares what is left
//! ([`flex`](Section::flex)); the gap between two children is a divider
//! the user drags to resize them (a double click puts the sizes back).
//!
//! A left panel, a middle split into top and bottom, and a right panel:
//!
//! ```no_run
//! use gpui_glass::app_layout::{Layout, Section};
//! # use gpui_kit::*;
//! # fn files() -> Div { div() }
//! # fn viewport() -> Div { div() }
//! # fn timeline() -> Div { div() }
//! # fn inspector() -> Div { div() }
//!
//! let layout = Layout::row("app")
//!     .child(Section::new("files").title("Files").size(260.0).content(files()))
//!     .child(
//!         Layout::column("middle")
//!             .child(Section::new("viewport").plain().content(viewport()))
//!             .child(Section::new("timeline").title("Timeline").size(200.0).content(timeline())),
//!     )
//!     .child(Section::new("inspector").title("Inspector").size(300.0).content(inspector()));
//! # let _ = layout;
//! ```
//!
//! Add it to the root view; it fills the window unless given a
//! [`size`](Layout::frame). The sizes the user dragged are kept per layout
//! for as long as it is drawn; the arithmetic behind them ([`solve`],
//! [`drag`], [`Layout::rects`]) is plain functions.

use std::collections::HashMap;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::glass::frosted_glass;
use super::theme::{self, pal, pt};

/// How long a child of a [`Layout`] is along the layout's axis, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    /// `size` points, which a drag may change within `min..=max`.
    Fixed { size: f32, min: f32, max: f32 },
    /// A share of what the fixed children leave, in proportion to
    /// `weight`, never under `min`.
    Flex { weight: f32, min: f32 },
}

/// The least a section may be dragged down to, unless it says otherwise.
pub const MIN_SIZE: f32 = 80.0;

impl Track {
    /// A fixed track of `size` points that can be dragged from
    /// [`MIN_SIZE`] up.
    pub fn fixed(size: f32) -> Track {
        let size = finite_or(size, MIN_SIZE).max(0.0);
        Track::Fixed {
            size,
            min: MIN_SIZE.min(size),
            max: f32::INFINITY,
        }
    }

    /// A flexible track of `weight` (1 for an even share).
    pub fn flex(weight: f32) -> Track {
        Track::Flex {
            weight: finite_or(weight, 1.0).max(0.0),
            min: MIN_SIZE,
        }
    }

    /// The same track, never shorter than `min`.
    pub fn with_min(self, min: f32) -> Track {
        let min = finite_or(min, 0.0).max(0.0);
        match self {
            Track::Fixed { size, max, .. } => Track::Fixed { size, min, max },
            Track::Flex { weight, .. } => Track::Flex { weight, min },
        }
    }

    /// The same track, never longer than `max` (fixed tracks only: a
    /// flexible one takes what is left).
    pub fn with_max(self, max: f32) -> Track {
        match self {
            Track::Fixed { size, min, .. } if !max.is_nan() => Track::Fixed {
                size,
                min,
                max: max.max(0.0),
            },
            other => other,
        }
    }

    /// The shortest and longest the track may be.
    fn bounds(self) -> (f32, f32) {
        match self {
            // a maximum under the minimum loses to it
            Track::Fixed { min, max, .. } => (min, max.max(min)),
            Track::Flex { min, .. } => (min, f32::INFINITY),
        }
    }
}

fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

/// The length of each track in `total` points with `gap` points between
/// neighbors.
///
/// Fixed tracks take their size; flexible ones share the rest by weight,
/// none under its minimum. When the fixed tracks alone do not fit, they
/// give up length in proportion to what each has above its minimum. If
/// even the minimums do not fit, the tracks keep them and run past
/// `total`. Without a flexible track, length may be left over at the end.
///
/// `kept` is the lengths after the user's last drag (see [`drag`]), one
/// per track: a fixed track takes its kept length, and the flexible ones
/// use theirs as weights, so they keep their proportions when `total`
/// changes. It is ignored unless it has one finite length per track.
pub fn solve(tracks: &[Track], kept: Option<&[f32]>, total: f32, gap: f32) -> Vec<f32> {
    let n = tracks.len();
    if n == 0 {
        return Vec::new();
    }
    let kept = kept.filter(|k| k.len() == n && k.iter().all(|v| v.is_finite() && *v >= 0.0));
    let gaps = finite_or(gap, 0.0).max(0.0) * (n - 1) as f32;
    let available = (finite_or(total, 0.0) - gaps).max(0.0);

    let mut lengths = vec![0.0f32; n];
    // flexible tracks still to be given a length, with their weights
    let mut flexible: Vec<(usize, f32)> = Vec::new();
    for (i, track) in tracks.iter().enumerate() {
        let (min, max) = track.bounds();
        match *track {
            Track::Fixed { size, .. } => {
                lengths[i] = kept.map_or(size, |k| k[i]).clamp(min, max);
            }
            Track::Flex { weight, .. } => flexible.push((i, kept.map_or(weight, |k| k[i]))),
        }
    }
    let fixed_total: f32 = lengths.iter().sum();
    let mut rest = (available - fixed_total).max(0.0);

    // share the rest by weight; a track that would fall under its minimum
    // takes the minimum and leaves the others to share again
    loop {
        let weights: f32 = flexible.iter().map(|&(_, w)| w).sum();
        let share = |w: f32| {
            if weights > 0.0 {
                rest * w / weights
            } else {
                rest / flexible.len() as f32
            }
        };
        let starved = flexible
            .iter()
            .position(|&(i, w)| share(w) < tracks[i].bounds().0);
        match starved {
            Some(at) => {
                let (i, _) = flexible.remove(at);
                lengths[i] = tracks[i].bounds().0;
                rest = (rest - lengths[i]).max(0.0);
            }
            None => {
                for &(i, w) in &flexible {
                    lengths[i] = share(w);
                }
                break;
            }
        }
    }

    // too long: the fixed tracks shrink toward their minimums
    let over = lengths.iter().sum::<f32>() - available;
    if over > 0.0 {
        let spare: Vec<f32> = (0..n)
            .map(|i| match tracks[i] {
                Track::Fixed { .. } => (lengths[i] - tracks[i].bounds().0).max(0.0),
                Track::Flex { .. } => 0.0,
            })
            .collect();
        let spare_total: f32 = spare.iter().sum();
        if spare_total > 0.0 {
            let cut = over.min(spare_total) / spare_total;
            for (length, spare) in lengths.iter_mut().zip(&spare) {
                *length -= spare * cut;
            }
        }
    }
    lengths
}

/// The lengths after the divider following track `divider` is dragged by
/// `delta` points (positive toward the end): the track before it grows by
/// what the one after it gives up, and neither leaves its bounds.
/// `lengths` is the current length of every track, as [`solve`] gave
/// them. A divider that does not exist changes nothing.
pub fn drag(tracks: &[Track], lengths: &[f32], divider: usize, delta: f32) -> Vec<f32> {
    let mut out = lengths.to_vec();
    if tracks.len() != lengths.len() || divider + 1 >= lengths.len() || !delta.is_finite() {
        return out;
    }
    let (before, after) = (lengths[divider], lengths[divider + 1]);
    let (min_a, max_a) = tracks[divider].bounds();
    let (min_b, max_b) = tracks[divider + 1].bounds();
    // how far the divider can go either way before a neighbor hits a bound
    let lowest = (min_a - before).max(after - max_b);
    let highest = (max_a - before).min(after - min_b);
    if lowest > highest {
        return out;
    }
    let delta = delta.clamp(lowest, highest);
    out[divider] = before + delta;
    out[divider + 1] = after - delta;
    out
}

/// A rectangle in points: `[x, y, width, height]`.
pub type Rect = [f32; 4];

/// Thickness of a divider's grip when the gap is thinner than this.
const GRIP: f32 = 6.0;

/// What a section's card looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    /// A frosted glass card with padding.
    Glass,
    /// Nothing: the content alone, edge to edge.
    Plain,
}

/// One tile of a [`Layout`]: a glass card holding the app's content.
pub struct Section {
    key: SharedString,
    track: Track,
    title: Option<SharedString>,
    actions: Option<AnyElement>,
    content: Option<AnyElement>,
    look: Look,
    scroll: bool,
}

impl Section {
    /// A section named `key`, which must differ from its siblings': it
    /// names the section's kept size and its element. It shares the space
    /// its fixed neighbors leave until [`size`](Self::size) says otherwise.
    pub fn new(key: impl Into<SharedString>) -> Self {
        Section {
            key: key.into(),
            track: Track::flex(1.0),
            title: None,
            actions: None,
            content: None,
            look: Look::Glass,
            scroll: true,
        }
    }

    /// Make the section `points` long (wide in a row, tall in a column).
    /// The user can still drag it, from [`MIN_SIZE`] up.
    pub fn size(mut self, points: f32) -> Self {
        self.track = Track::fixed(points);
        self
    }

    /// Share the space the fixed sections leave, in proportion to
    /// `weight` (the default, at 1).
    pub fn flex(mut self, weight: f32) -> Self {
        self.track = Track::flex(weight);
        self
    }

    /// The shortest the section gets, in points.
    pub fn min(mut self, points: f32) -> Self {
        self.track = self.track.with_min(points);
        self
    }

    /// The longest a fixed section gets, in points.
    pub fn max(mut self, points: f32) -> Self {
        self.track = self.track.with_max(points);
        self
    }

    /// A title in the card's header.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Buttons at the right of the header, beside the title.
    pub fn actions(mut self, actions: impl IntoElement) -> Self {
        self.actions = Some(actions.into_any_element());
        self
    }

    /// What the section shows.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// No card: the content alone fills the section, edge to edge. For
    /// the part of the window that shows the scene.
    pub fn plain(mut self) -> Self {
        self.look = Look::Plain;
        self.scroll = false;
        self
    }

    /// Content taller than the card is clipped and does not scroll: for
    /// content that sizes itself to the section (a plot, a list with its
    /// own scrolling).
    pub fn no_scroll(mut self) -> Self {
        self.scroll = false;
        self
    }

    /// The debug selector of the section named `key`, for tests.
    pub fn selector(key: &str) -> String {
        format!("section:{key}")
    }
}

impl FluentBuilder for Section {}

/// A child of a [`Layout`]: a [`Section`] or a nested layout.
pub enum Tile {
    Section(Section),
    Layout(Layout),
}

impl From<Section> for Tile {
    fn from(section: Section) -> Tile {
        Tile::Section(section)
    }
}

impl From<Layout> for Tile {
    fn from(layout: Layout) -> Tile {
        Tile::Layout(layout)
    }
}

impl Tile {
    fn track(&self) -> Track {
        match self {
            Tile::Section(s) => s.track,
            Tile::Layout(l) => l.track,
        }
    }

    fn key(&self) -> SharedString {
        match self {
            Tile::Section(s) => s.key.clone(),
            Tile::Layout(l) => l.key.clone(),
        }
    }
}

/// The sizes the user dragged the children of one layout to, and the drag
/// under way. Kept per layout across frames.
#[derive(Default)]
struct Kept {
    /// Length by child key, after the last drag.
    lengths: HashMap<SharedString, f32>,
    drag: Option<DividerDrag>,
}

/// A divider being dragged.
struct DividerDrag {
    divider: usize,
    /// The pointer along the layout's axis when the drag began.
    from: f32,
    /// The children's lengths when the drag began.
    lengths: Vec<f32>,
}

/// A row or a column of [`Section`]s and nested layouts that tiles the
/// window. See the [module](self) for an example.
#[derive(IntoElement)]
pub struct Layout {
    key: SharedString,
    axis: Axis,
    tiles: Vec<Tile>,
    track: Track,
    gap: f32,
    margin: f32,
    frame: Option<[f32; 2]>,
}

impl Layout {
    fn new(key: SharedString, axis: Axis) -> Self {
        Layout {
            key,
            axis,
            tiles: Vec::new(),
            track: Track::flex(1.0),
            gap: theme::GAP,
            margin: theme::EDGE,
            frame: None,
        }
    }

    /// Children side by side, left to right. `key` names the layout's
    /// kept sizes: every layout in a window needs its own.
    pub fn row(key: impl Into<SharedString>) -> Self {
        Layout::new(key.into(), Axis::Horizontal)
    }

    /// Children stacked, top to bottom. `key` names the layout's kept
    /// sizes: every layout in a window needs its own.
    pub fn column(key: impl Into<SharedString>) -> Self {
        Layout::new(key.into(), Axis::Vertical)
    }

    /// Add a [`Section`] or a nested layout after the ones already there.
    pub fn child(mut self, tile: impl Into<Tile>) -> Self {
        self.tiles.push(tile.into());
        self
    }

    /// Add several children.
    pub fn children<T: Into<Tile>>(mut self, tiles: impl IntoIterator<Item = T>) -> Self {
        self.tiles.extend(tiles.into_iter().map(Into::into));
        self
    }

    /// As a child of another layout: `points` long there.
    pub fn size(mut self, points: f32) -> Self {
        self.track = Track::fixed(points);
        self
    }

    /// As a child of another layout: a share of what is left, in
    /// proportion to `weight` (the default, at 1).
    pub fn flex(mut self, weight: f32) -> Self {
        self.track = Track::flex(weight);
        self
    }

    /// As a child of another layout: never shorter than `points`.
    pub fn min(mut self, points: f32) -> Self {
        self.track = self.track.with_min(points);
        self
    }

    /// Points between neighboring children ([`theme::GAP`] by default).
    /// The gap is the divider the user drags. Nested layouts keep their
    /// own.
    pub fn gap(mut self, points: f32) -> Self {
        self.gap = finite_or(points, theme::GAP).max(0.0);
        self
    }

    /// Points between the outermost layout and the edge of its frame
    /// ([`theme::EDGE`] by default). Has no effect on a nested layout.
    pub fn margin(mut self, points: f32) -> Self {
        self.margin = finite_or(points, theme::EDGE).max(0.0);
        self
    }

    /// The size of the outermost layout, in points, when it does not fill
    /// the window (under a bar of the app's own, say).
    pub fn frame(mut self, width: f32, height: f32) -> Self {
        self.frame = Some([width, height]);
        self
    }

    /// The children's lengths along the axis within `length` points,
    /// given the sizes the user dragged them to.
    fn lengths(&self, kept: &HashMap<SharedString, f32>, length: f32) -> Vec<f32> {
        let tracks: Vec<Track> = self.tiles.iter().map(Tile::track).collect();
        let dragged: Option<Vec<f32>> = self
            .tiles
            .iter()
            .map(|t| kept.get(&t.key()).copied())
            .collect();
        solve(&tracks, dragged.as_deref(), length, self.gap)
    }

    /// The rectangle of each child within `within`, in order.
    fn tile_rects(&self, lengths: &[f32], [x, y, w, h]: Rect) -> Vec<Rect> {
        let mut at = match self.axis {
            Axis::Horizontal => x,
            Axis::Vertical => y,
        };
        lengths
            .iter()
            .map(|&length| {
                let rect = match self.axis {
                    Axis::Horizontal => [at, y, length, h],
                    Axis::Vertical => [x, at, w, length],
                };
                at += length + self.gap;
                rect
            })
            .collect()
    }

    /// Where every section lands when the layout is drawn `width` by
    /// `height` points and nothing has been dragged: each section's key
    /// and its rectangle, in the order they were added, nested layouts
    /// included.
    pub fn rects(&self, width: f32, height: f32) -> Vec<(SharedString, Rect)> {
        let m = self.margin;
        let within = [
            m,
            m,
            (width - 2.0 * m).max(0.0),
            (height - 2.0 * m).max(0.0),
        ];
        let mut out = Vec::new();
        self.collect_rects(within, &mut out);
        out
    }

    fn collect_rects(&self, within: Rect, out: &mut Vec<(SharedString, Rect)>) {
        let lengths = self.lengths(&HashMap::new(), self.along(within));
        for (tile, rect) in self.tiles.iter().zip(self.tile_rects(&lengths, within)) {
            match tile {
                Tile::Section(s) => out.push((s.key.clone(), rect)),
                Tile::Layout(l) => l.collect_rects(rect, out),
            }
        }
    }

    /// The length of `rect` along the layout's axis.
    fn along(&self, [_, _, w, h]: Rect) -> f32 {
        match self.axis {
            Axis::Horizontal => w,
            Axis::Vertical => h,
        }
    }

    /// Draw the children into `within`, adding their elements to `out`.
    fn place(self, within: Rect, window: &mut Window, cx: &mut App, out: &mut Vec<AnyElement>) {
        let id = ElementId::Name(format!("layout:{}", self.key).into());
        let state = window.use_keyed_state(id.clone(), cx, |_, _| Kept::default());
        let lengths = self.lengths(&state.read(cx).lengths, self.along(within));
        let rects = self.tile_rects(&lengths, within);
        let tracks: Vec<Track> = self.tiles.iter().map(Tile::track).collect();
        let keys: Vec<SharedString> = self.tiles.iter().map(Tile::key).collect();
        let (axis, gap) = (self.axis, self.gap);

        // the dividers, in the gaps between neighbors
        let dragged = state.read(cx).drag.as_ref().map(|d| d.divider);
        for (i, pair) in rects.windows(2).enumerate() {
            out.push(divider(
                Divider {
                    id: ElementId::NamedChild(
                        std::sync::Arc::new(id.clone()),
                        i.to_string().into(),
                    ),
                    index: i,
                    axis,
                    rect: gap_rect(axis, pair[0], gap),
                    lengths: lengths.clone(),
                    active: dragged == Some(i),
                },
                state.clone(),
                cx,
            ));
        }
        out.push(drag_layer(axis, tracks, keys, state));

        for (tile, rect) in self.tiles.into_iter().zip(rects) {
            match tile {
                Tile::Section(section) => out.push(section_card(section, rect, cx)),
                Tile::Layout(layout) => layout.place(rect, window, cx, out),
            }
        }
    }
}

impl RenderOnce for Layout {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let layout = self;
        let [width, height] = layout.frame.unwrap_or_else(|| {
            let viewport = window.viewport_size();
            [f32::from(viewport.width), f32::from(viewport.height)]
        });
        let m = layout.margin;
        let within = [
            m,
            m,
            (width - 2.0 * m).max(0.0),
            (height - 2.0 * m).max(0.0),
        ];
        let mut tiles = Vec::new();
        layout.place(within, window, cx, &mut tiles);
        div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .overflow_hidden()
            .font_family(theme::FONT)
            .text_color(pal(cx).ink)
            .children(tiles)
    }
}

/// The grip between the child at `before` and the next one: the gap, or a
/// strip [`GRIP`] thick centered on it when the gap is thinner.
fn gap_rect(axis: Axis, [x, y, w, h]: Rect, gap: f32) -> Rect {
    let thick = gap.max(GRIP);
    let inset = (gap - thick) / 2.0;
    match axis {
        Axis::Horizontal => [x + w + inset, y, thick, h],
        Axis::Vertical => [x, y + h + inset, w, thick],
    }
}

/// `element` placed at `rect` inside the layout.
fn placed([x, y, w, h]: Rect, element: Div) -> Div {
    element
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w.max(0.0)))
        .h(px(h.max(0.0)))
}

struct Divider {
    id: ElementId,
    index: usize,
    axis: Axis,
    rect: Rect,
    /// The children's lengths this frame, which a drag starts from.
    lengths: Vec<f32>,
    /// This divider is being dragged.
    active: bool,
}

/// The grip in a gap: a resize cursor, a line while the pointer is on it,
/// a press starts a drag and a double click forgets the dragged sizes.
fn divider(d: Divider, state: Entity<Kept>, cx: &App) -> AnyElement {
    let p = pal(cx);
    let line = div().rounded_full().bg(p.tick);
    let (axis, index, lengths) = (d.axis, d.index, d.lengths);
    placed(d.rect, div())
        .id(d.id)
        .flex()
        .items_center()
        .justify_center()
        .map(|grip| match axis {
            Axis::Horizontal => grip
                .cursor(CursorStyle::ResizeLeftRight)
                .child(line.w(px(2.0)).h(px(36.0))),
            Axis::Vertical => grip
                .cursor(CursorStyle::ResizeUpDown)
                .child(line.h(px(2.0)).w(px(36.0))),
        })
        // the line shows on hover and for as long as the drag lasts
        .opacity(if d.active { 1.0 } else { 0.0 })
        .hover(|s| s.opacity(1.0))
        .on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            let from = f32::from(match axis {
                Axis::Horizontal => e.position.x,
                Axis::Vertical => e.position.y,
            });
            state.update(cx, |s, cx| {
                if e.click_count >= 2 {
                    // back to the sizes the app gave
                    s.lengths.clear();
                    s.drag = None;
                } else {
                    s.drag = Some(DividerDrag {
                        divider: index,
                        from,
                        lengths: lengths.clone(),
                    });
                }
                cx.notify();
            })
        })
        .into_any_element()
}

/// Follows a divider drag wherever the pointer goes in the window, and
/// ends it on release.
fn drag_layer(
    axis: Axis,
    tracks: Vec<Track>,
    keys: Vec<SharedString>,
    state: Entity<Kept>,
) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let moving = state.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble || moving.read(cx).drag.is_none() {
                    return;
                }
                let at = f32::from(match axis {
                    Axis::Horizontal => e.position.x,
                    Axis::Vertical => e.position.y,
                });
                moving.update(cx, |s, cx| {
                    if !e.dragging() {
                        // the button came up where we did not see it
                        s.drag = None;
                    } else if let Some(d) = &s.drag {
                        let lengths = drag(&tracks, &d.lengths, d.divider, at - d.from);
                        s.lengths = keys.iter().cloned().zip(lengths).collect();
                    }
                    cx.notify();
                });
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && state.read(cx).drag.is_some() {
                    state.update(cx, |s, cx| {
                        s.drag = None;
                        cx.notify();
                    });
                }
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

/// A section's card at `rect`.
fn section_card(section: Section, rect: Rect, cx: &mut App) -> AnyElement {
    let p = pal(cx);
    let key = section.key.clone();
    let selector = Section::selector(&key);
    let id = ElementId::Name(format!("section:{key}").into());
    let content = div()
        .id("content")
        .flex_1()
        .min_h_0()
        .w_full()
        .map(|d| {
            if section.scroll {
                d.overflow_y_scroll()
            } else {
                d.overflow_hidden()
            }
        })
        .children(section.content);
    let card = match section.look {
        Look::Plain => div().overflow_hidden(),
        Look::Glass => frosted_glass(theme::R_PANEL, cx)
            // presses on the card do not reach the scene under it
            .occlude()
            .p(theme::sizes(cx).panel_pad)
            .gap(theme::sizes(cx).space_xl),
    };
    let header = (section.title.is_some() || section.actions.is_some()).then(|| {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(theme::sizes(cx).space_m)
            .child(
                div()
                    .truncate()
                    .text_size(pt(theme::TEXT_TITLE, cx))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .children(section.title),
            )
            .children(section.actions)
    });
    placed(rect, card)
        .id(id)
        .debug_selector(move || selector)
        .flex()
        .flex_col()
        .children(header)
        .child(content)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob import brings its own `test` macro; use the built-in one
    use core::prelude::v1::test;

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
    }

    #[test]
    fn fixed_tracks_take_their_size_and_flexible_ones_share_the_rest() {
        let tracks = [Track::fixed(260.0), Track::flex(1.0), Track::fixed(300.0)];
        // 1000 points, two 10-point gaps: 420 left for the middle
        assert_eq!(solve(&tracks, None, 1000.0, 10.0), [260.0, 420.0, 300.0]);
        let weighted = [Track::flex(1.0), Track::flex(3.0)];
        assert_eq!(solve(&weighted, None, 410.0, 10.0), [100.0, 300.0]);
        // weights of zero share evenly
        let even = [Track::flex(0.0), Track::flex(0.0)];
        assert_eq!(solve(&even, None, 400.0, 0.0), [200.0, 200.0]);
        assert_eq!(solve(&[], None, 400.0, 10.0), Vec::<f32>::new());
    }

    #[test]
    fn a_flexible_track_keeps_its_minimum_and_the_others_share_again() {
        let tracks = [
            Track::flex(1.0).with_min(150.0),
            Track::flex(9.0),
            Track::flex(9.0),
        ];
        // by weight the first would get 20 of 380; it takes 150 instead
        assert!(close(
            &solve(&tracks, None, 400.0, 10.0),
            &[150.0, 115.0, 115.0]
        ));
    }

    #[test]
    fn fixed_tracks_shrink_toward_their_minimums_when_they_do_not_fit() {
        let tracks = [
            Track::fixed(300.0).with_min(100.0),
            Track::flex(1.0).with_min(100.0),
            Track::fixed(200.0).with_min(100.0),
        ];
        // 400 for 300 + 100 + 200: 200 too many, taken 2:1 from the fixed
        let lengths = solve(&tracks, None, 400.0, 0.0);
        assert!(close(&lengths, &[166.667, 100.0, 133.333]), "{lengths:?}");
        // under every minimum the tracks keep them and run over
        assert_eq!(solve(&tracks, None, 120.0, 0.0), [100.0, 100.0, 100.0]);
        // nonsense totals and gaps are no room and no gap
        assert_eq!(solve(&tracks, None, f32::NAN, f32::NAN), [100.0; 3]);
    }

    #[test]
    fn a_drag_moves_length_between_neighbors_within_their_bounds() {
        let tracks = [
            Track::fixed(260.0).with_max(400.0),
            Track::flex(1.0),
            Track::fixed(300.0),
        ];
        let lengths = solve(&tracks, None, 1000.0, 10.0);
        assert_eq!(drag(&tracks, &lengths, 0, 40.0), [300.0, 380.0, 300.0]);
        // the left one stops at its maximum, the middle at its minimum
        assert_eq!(drag(&tracks, &lengths, 0, 900.0), [400.0, 280.0, 300.0]);
        assert_eq!(drag(&tracks, &lengths, 1, -900.0), [260.0, 80.0, 640.0]);
        // and the left one at its own minimum
        assert_eq!(drag(&tracks, &lengths, 0, -900.0), [80.0, 600.0, 300.0]);
        // no such divider, or not a number: nothing moves
        assert_eq!(drag(&tracks, &lengths, 2, 40.0), lengths);
        assert_eq!(drag(&tracks, &lengths, 0, f32::NAN), lengths);
    }

    #[test]
    fn dragged_sizes_hold_when_the_window_changes() {
        let tracks = [Track::fixed(200.0), Track::flex(1.0), Track::flex(1.0)];
        let lengths = solve(&tracks, None, 800.0, 0.0);
        assert_eq!(lengths, [200.0, 300.0, 300.0]);
        let dragged = drag(&tracks, &lengths, 1, 100.0);
        assert_eq!(dragged, [200.0, 400.0, 200.0]);
        // a wider window: the fixed one stays, the others keep 2:1
        assert_eq!(
            solve(&tracks, Some(&dragged), 1100.0, 0.0),
            [200.0, 600.0, 300.0]
        );
        // kept lengths for another set of children are ignored
        assert_eq!(solve(&tracks, Some(&[1.0, 2.0]), 800.0, 0.0), lengths);
        assert_eq!(
            solve(&tracks, Some(&[f32::NAN, 1.0, 1.0]), 800.0, 0.0),
            lengths
        );
    }

    #[test]
    fn left_middle_split_and_right_tile_the_window() {
        let layout = Layout::row("app")
            .child(Section::new("left").size(260.0))
            .child(
                Layout::column("middle")
                    .child(Section::new("top"))
                    .child(Section::new("bottom").size(200.0)),
            )
            .child(Section::new("right").size(300.0));
        // 1228 x 728 with the 14-point margin: 1200 x 700 inside
        let rects = layout.rects(1228.0, 728.0);
        let keys: Vec<&str> = rects.iter().map(|(k, _)| k.as_ref()).collect();
        assert_eq!(keys, ["left", "top", "bottom", "right"]);
        let rect = |key: &str| rects.iter().find(|(k, _)| k == key).expect(key).1;
        assert_eq!(rect("left"), [14.0, 14.0, 260.0, 700.0]);
        assert_eq!(rect("top"), [284.0, 14.0, 620.0, 490.0]);
        assert_eq!(rect("bottom"), [284.0, 514.0, 620.0, 200.0]);
        assert_eq!(rect("right"), [914.0, 14.0, 300.0, 700.0]);
    }

    #[test]
    fn margins_and_gaps_can_be_taken_away() {
        let layout = Layout::column("stack")
            .margin(0.0)
            .gap(0.0)
            .child(Section::new("a").flex(1.0).min(0.0))
            .child(Section::new("b").flex(3.0).min(0.0));
        assert_eq!(
            layout.rects(100.0, 400.0),
            [
                ("a".into(), [0.0, 0.0, 100.0, 100.0]),
                ("b".into(), [0.0, 100.0, 100.0, 300.0])
            ]
        );
        // a thin gap still has a grip to press, centered on it
        assert_eq!(
            gap_rect(Axis::Horizontal, [0.0, 0.0, 100.0, 50.0], 0.0),
            [97.0, 0.0, 6.0, 50.0]
        );
        assert_eq!(
            gap_rect(Axis::Vertical, [0.0, 0.0, 100.0, 50.0], 10.0),
            [0.0, 50.0, 100.0, 10.0]
        );
    }
}
