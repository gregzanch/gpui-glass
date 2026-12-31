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
//!
//! To keep the dragged sizes from one run to the next, hold a
//! [`LayoutSizes`] and hand it to the outermost layout
//! ([`Layout::sizes`]). It is one line of text to save
//! ([`LayoutSizes::to_pref`]) and read back
//! ([`LayoutSizes::from_pref`]), like a `PanelLayout`'s.

use std::collections::{BTreeMap, HashMap};

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::debug::{Mark, Marked};
use super::glass::frosted_glass;
use super::rich_text::RichText;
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
    title: Option<RichText>,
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
    pub fn title(mut self, title: impl Into<RichText>) -> Self {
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

/// The sizes the user dragged a window's layouts to, held by the app so
/// they can be saved and put back: what `imgui.ini` does for a tiled
/// window.
///
/// Keep one in an [`Entity`] and give it to the outermost [`Layout`]
/// ([`Layout::sizes`]); nested layouts use it too. [`revision`] changes
/// whenever a drag ends or a double click puts sizes back, which is when
/// to save [`to_pref`]:
///
/// ```no_run
/// use gpui_glass::app_layout::{Layout, LayoutSizes, Section};
/// # use gpui_kit::*;
/// # fn saved_line() -> Option<String> { None }
/// # fn save_line(_: String) {}
///
/// struct Root {
///     sizes: Entity<LayoutSizes>,
/// }
///
/// impl Root {
///     fn new(cx: &mut Context<Self>) -> Self {
///         // the line saved last time, if there is one
///         let sizes = saved_line()
///             .and_then(|line| LayoutSizes::from_pref(&line))
///             .unwrap_or_default();
///         let sizes = cx.new(|_| sizes);
///         let mut saved = sizes.read(cx).revision();
///         cx.observe(&sizes, move |_, sizes, cx| {
///             let sizes = sizes.read(cx);
///             if sizes.revision() != saved {
///                 saved = sizes.revision();
///                 save_line(sizes.to_pref());
///             }
///         })
///         .detach();
///         Root { sizes }
///     }
/// }
///
/// impl Render for Root {
///     fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
///         Layout::row("app")
///             .sizes(&self.sizes)
///             .child(Section::new("files").title("Files").size(260.0))
///             .child(Section::new("viewport").plain())
///     }
/// }
/// ```
///
/// Sizes are kept by the keys of the layout and of its children. A layout
/// whose children have changed since the line was saved (a section added
/// or renamed) starts from the sizes the app gives, and a saved size
/// outside a section's `min` and `max` is brought inside them.
///
/// [`revision`]: Self::revision
/// [`to_pref`]: Self::to_pref
#[derive(Clone, Debug, Default)]
pub struct LayoutSizes {
    /// Layout key, then child key, to the child's length in points.
    layouts: BTreeMap<SharedString, BTreeMap<SharedString, f32>>,
    /// Bumped on every change worth saving.
    revision: u64,
}

/// Version tag of the saved sizes line.
const SIZES_VERSION: &str = "1|";

/// A key as it is written in the saved line: letters, digits, `_`, `-`
/// and `.` as they are, any other byte as `%` and two hex digits.
fn escape_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for byte in key.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The key [`escape_key`] wrote, or `None` for a damaged one.
fn unescape_key(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let hex = [rest.next()?, rest.next()?];
            let hex = std::str::from_utf8(&hex).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok().filter(|key| !key.is_empty())
}

impl LayoutSizes {
    /// No dragged sizes: every layout starts from the sizes the app gives.
    pub fn new() -> Self {
        LayoutSizes::default()
    }

    /// Bumped on every change worth saving: a drag that ended, sizes put
    /// back, [`clear`](Self::clear).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// True when nothing has been dragged.
    pub fn is_empty(&self) -> bool {
        self.layouts.is_empty()
    }

    /// The length the child `child` of the layout `layout` was dragged
    /// to, in points.
    pub fn length(&self, layout: &str, child: &str) -> Option<f32> {
        self.layouts.get(layout)?.get(child).copied()
    }

    /// Keep `lengths` (child key and points) as the dragged sizes of the
    /// layout `layout`, replacing what it had. Lengths that are not
    /// finite or are negative are left out.
    pub fn set(
        &mut self,
        layout: impl Into<SharedString>,
        lengths: impl IntoIterator<Item = (SharedString, f32)>,
    ) {
        self.follow(layout.into(), lengths);
        self.revision += 1;
    }

    /// [`set`](Self::set) while a drag is under way: nothing to save yet.
    fn follow(
        &mut self,
        layout: SharedString,
        lengths: impl IntoIterator<Item = (SharedString, f32)>,
    ) {
        let lengths: BTreeMap<SharedString, f32> = lengths
            .into_iter()
            .filter(|(_, v)| v.is_finite() && *v >= 0.0)
            .collect();
        if lengths.is_empty() {
            self.layouts.remove(&layout);
        } else {
            self.layouts.insert(layout, lengths);
        }
    }

    /// Forget the dragged sizes of the layout `layout`: it goes back to
    /// the sizes the app gives.
    pub fn reset(&mut self, layout: &str) {
        if self.layouts.remove(layout).is_some() {
            self.revision += 1;
        }
    }

    /// Forget every dragged size, for a "reset layout" command.
    pub fn clear(&mut self) {
        if !self.layouts.is_empty() {
            self.layouts.clear();
            self.revision += 1;
        }
    }

    /// The sizes as one line of text: a version tag (`1|`), then layouts
    /// separated by ` / `, each `layout:child=points,child=points`. Keys
    /// are written with anything but letters, digits, `_`, `-` and `.` as
    /// `%` and two hex digits.
    pub fn to_pref(&self) -> String {
        let layouts = self
            .layouts
            .iter()
            .map(|(layout, lengths)| {
                let lengths = lengths
                    .iter()
                    .map(|(child, v)| {
                        format!("{}={}", escape_key(child), (v * 100.0).round() / 100.0)
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                format!("{}:{lengths}", escape_key(layout))
            })
            .collect::<Vec<_>>()
            .join(" / ");
        format!("{SIZES_VERSION}{layouts}")
    }

    /// Read sizes written by [`to_pref`](Self::to_pref). `None` for a line
    /// without the version tag; a damaged layout in an otherwise good line
    /// is left out, and the rest is kept.
    pub fn from_pref(text: &str) -> Option<LayoutSizes> {
        let text = text.trim().strip_prefix(SIZES_VERSION)?;
        let mut sizes = LayoutSizes::default();
        for part in text.split('/').map(str::trim).filter(|p| !p.is_empty()) {
            let layout = (|| {
                let (layout, lengths) = part.split_once(':')?;
                let layout = unescape_key(layout.trim())?;
                let lengths = lengths
                    .split(',')
                    .map(|entry| {
                        let (child, v) = entry.split_once('=')?;
                        let v = v.trim().parse::<f32>().ok()?;
                        (v.is_finite() && v >= 0.0)
                            .then_some((unescape_key(child.trim())?.into(), v))
                    })
                    .collect::<Option<BTreeMap<SharedString, f32>>>()?;
                Some((layout, lengths))
            })();
            if let Some((layout, lengths)) = layout {
                sizes.layouts.insert(layout.into(), lengths);
            }
        }
        Some(sizes)
    }
}

/// The sizes the user dragged the children of one layout to, and the drag
/// under way. Kept per layout across frames.
#[derive(Default)]
struct Kept {
    /// Length by child key, after the last drag. Unused when the app
    /// holds the sizes in a [`LayoutSizes`].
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
    below_menu_bar: bool,
    sizes: Option<Entity<LayoutSizes>>,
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
            below_menu_bar: false,
            sizes: None,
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

    /// Leave the room a [`MenuBar`](crate::menu_bar::MenuBar) drawn before
    /// the layout takes at the top of the window: nothing on macOS, where
    /// the system draws the menus. For the outermost layout; one given a
    /// [`frame`](Self::frame) keeps that size.
    pub fn below_menu_bar(mut self) -> Self {
        self.below_menu_bar = true;
        self
    }

    /// Keep the sizes the user drags in `sizes`, which the app holds and
    /// saves, rather than only for as long as the layout is drawn. Set it
    /// on the outermost layout; the layouts nested in it use it too.
    pub fn sizes(mut self, sizes: &Entity<LayoutSizes>) -> Self {
        self.sizes = Some(sizes.clone());
        self
    }

    /// The children's lengths along the axis within `length` points,
    /// given the size `kept` says the user dragged each to.
    fn lengths(&self, kept: impl Fn(&SharedString) -> Option<f32>, length: f32) -> Vec<f32> {
        let tracks: Vec<Track> = self.tiles.iter().map(Tile::track).collect();
        let dragged: Option<Vec<f32>> = self.tiles.iter().map(|t| kept(&t.key())).collect();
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
        let lengths = self.lengths(|_| None, self.along(within));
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
    /// `store` is the app's [`LayoutSizes`], if it holds one.
    fn place(
        self,
        within: Rect,
        store: Option<&Entity<LayoutSizes>>,
        window: &mut Window,
        cx: &mut App,
        out: &mut Vec<AnyElement>,
    ) {
        let id = ElementId::Name(format!("layout:{}", self.key).into());
        let state = window.use_keyed_state(id.clone(), cx, |_, _| Kept::default());
        let lengths = match store {
            Some(store) => {
                let sizes = store.read(cx);
                self.lengths(|child| sizes.length(&self.key, child), self.along(within))
            }
            None => {
                let kept = &state.read(cx).lengths;
                self.lengths(|child| kept.get(child).copied(), self.along(within))
            }
        };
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
                store.map(|store| (store.clone(), self.key.clone())),
                cx,
            ));
        }
        out.push(drag_layer(
            axis,
            tracks,
            keys,
            state,
            store.map(|store| (store.clone(), self.key.clone())),
        ));

        for (tile, rect) in self.tiles.into_iter().zip(rects) {
            match tile {
                Tile::Section(section) => out.push(section_card(section, rect, cx)),
                Tile::Layout(layout) => layout.place(rect, store, window, cx, out),
            }
        }
    }
}

impl RenderOnce for Layout {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let layout = self;
        let [width, height] = layout.frame.unwrap_or_else(|| {
            let viewport = crate::window_frame::content(window, cx).size;
            let bar = if layout.below_menu_bar {
                crate::menu_bar::height(cx)
            } else {
                0.0
            };
            [
                f32::from(viewport.width),
                (f32::from(viewport.height) - bar).max(0.0),
            ]
        });
        let m = layout.margin;
        let within = [
            m,
            m,
            (width - 2.0 * m).max(0.0),
            (height - 2.0 * m).max(0.0),
        ];
        let mut tiles = Vec::new();
        let store = layout.sizes.clone();
        layout.place(within, store.as_ref(), window, cx, &mut tiles);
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

/// The app's [`LayoutSizes`] and the key of the layout whose sizes a
/// divider changes there.
type Store = (Entity<LayoutSizes>, SharedString);

/// The grip in a gap: a resize cursor, a line while the pointer is on it,
/// a press starts a drag and a double click forgets the dragged sizes.
fn divider(d: Divider, state: Entity<Kept>, store: Option<Store>, cx: &App) -> AnyElement {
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
            if let (true, Some((store, layout))) = (e.click_count >= 2, &store) {
                store.update(cx, |sizes, cx| {
                    sizes.reset(layout);
                    cx.notify();
                });
            }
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
    store: Option<Store>,
) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let moving = state.clone();
            let following = store.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble || moving.read(cx).drag.is_none() {
                    return;
                }
                let at = f32::from(match axis {
                    Axis::Horizontal => e.position.x,
                    Axis::Vertical => e.position.y,
                });
                let dragged = moving.update(cx, |s, cx| {
                    let mut dragged = None;
                    if !e.dragging() {
                        // the button came up where we did not see it
                        s.drag = None;
                    } else if let Some(d) = &s.drag {
                        let lengths = drag(&tracks, &d.lengths, d.divider, at - d.from);
                        let lengths: Vec<(SharedString, f32)> =
                            keys.iter().cloned().zip(lengths).collect();
                        if following.is_some() {
                            dragged = Some(lengths);
                        } else {
                            s.lengths = lengths.into_iter().collect();
                        }
                    }
                    cx.notify();
                    dragged
                });
                // the app's copy follows the drag; it is saved at its end
                if let (Some(lengths), Some((store, layout))) = (dragged, &following) {
                    store.update(cx, |sizes, cx| {
                        sizes.follow(layout.clone(), lengths);
                        cx.notify();
                    });
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && state.read(cx).drag.is_some() {
                    state.update(cx, |s, cx| {
                        s.drag = None;
                        cx.notify();
                    });
                    if let Some((store, _)) = &store {
                        store.update(cx, |sizes, cx| {
                            sizes.revision += 1;
                            cx.notify();
                        });
                    }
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
    // named by its title, or by its id when it has none
    let mark = Mark::group(
        section
            .title
            .as_ref()
            .map(RichText::plain_text)
            .unwrap_or_else(|| id.to_string().into()),
    );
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
        .mark(mark)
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
    fn dragged_sizes_round_trip_through_one_line() {
        let mut sizes = LayoutSizes::new();
        assert!(sizes.is_empty());
        assert_eq!(sizes.to_pref(), "1|");
        sizes.set(
            "app",
            [
                ("files".into(), 312.0),
                ("middle".into(), 587.333),
                ("inspector".into(), 300.0),
            ],
        );
        sizes.set(
            "middle",
            [("viewport".into(), 480.5), ("timeline".into(), 209.5)],
        );
        assert_eq!(sizes.revision(), 2);
        let line = sizes.to_pref();
        assert_eq!(
            line,
            "1|app:files=312,inspector=300,middle=587.33 / middle:timeline=209.5,viewport=480.5"
        );
        let back = LayoutSizes::from_pref(&line).expect("reads back");
        assert_eq!(back.to_pref(), line);
        assert_eq!(back.length("app", "files"), Some(312.0));
        assert_eq!(back.length("middle", "viewport"), Some(480.5));
        assert_eq!(back.length("app", "nope"), None);
        assert_eq!(back.length("nope", "files"), None);
        assert_eq!(back.revision(), 0, "nothing to save after a read");
    }

    #[test]
    fn any_key_survives_the_line() {
        let mut sizes = LayoutSizes::new();
        let odd = "left / right: 50%, a=b|c é";
        sizes.set(odd, [(odd.into(), 120.0), ("plain_key-1.5".into(), 80.0)]);
        let line = sizes.to_pref();
        assert!(!line.contains('\n'));
        let back = LayoutSizes::from_pref(&line).expect("reads back");
        assert_eq!(back.length(odd, odd), Some(120.0));
        assert_eq!(back.length(odd, "plain_key-1.5"), Some(80.0));
        assert_eq!(back.to_pref(), line);
    }

    #[test]
    fn a_damaged_sizes_line_keeps_what_it_can() {
        // no version tag: not ours
        assert!(LayoutSizes::from_pref("").is_none());
        assert!(LayoutSizes::from_pref("app:files=312").is_none());
        // one good layout among damaged ones
        let line = "1|app:files=312,inspector=300 / broken / half:a=1,b / nan:a=NaN / \
                    neg:a=-4 / %zz:a=1 / :a=1 / ok:only=42";
        let sizes = LayoutSizes::from_pref(line).expect("the tag is there");
        assert_eq!(
            sizes.to_pref(),
            "1|app:files=312,inspector=300 / ok:only=42"
        );
        // nonsense set by hand is left out too
        let mut sizes = LayoutSizes::new();
        sizes.set("app", [("a".into(), f32::NAN), ("b".into(), -1.0)]);
        assert!(sizes.is_empty());
    }

    #[test]
    fn sizes_reset_one_layout_or_all_and_count_what_is_worth_saving() {
        let mut sizes = LayoutSizes::new();
        sizes.set("app", [("a".into(), 100.0)]);
        sizes.set("inner", [("b".into(), 50.0)]);
        let before = sizes.revision();
        // following a drag is not yet worth saving
        sizes.follow("app".into(), [("a".into(), 140.0)]);
        assert_eq!(sizes.revision(), before);
        assert_eq!(sizes.length("app", "a"), Some(140.0));
        sizes.reset("app");
        assert_eq!(sizes.length("app", "a"), None);
        assert_eq!(sizes.length("inner", "b"), Some(50.0));
        assert_eq!(sizes.revision(), before + 1);
        // nothing to forget, nothing to save
        sizes.reset("app");
        assert_eq!(sizes.revision(), before + 1);
        sizes.clear();
        assert!(sizes.is_empty());
        assert_eq!(sizes.revision(), before + 2);
        sizes.clear();
        assert_eq!(sizes.revision(), before + 2);
    }

    #[test]
    fn saved_sizes_place_the_sections_and_stale_ones_are_ignored() {
        let layout = || {
            Layout::row("app")
                .margin(0.0)
                .gap(0.0)
                .child(Section::new("left").size(200.0).max(400.0))
                .child(Section::new("middle"))
                .child(Section::new("right").size(300.0))
        };
        let lengths =
            |sizes: &LayoutSizes| layout().lengths(|child| sizes.length("app", child), 1000.0);
        let mut sizes = LayoutSizes::new();
        assert_eq!(lengths(&sizes), [200.0, 500.0, 300.0]);
        sizes.set(
            "app",
            [
                ("left".into(), 260.0),
                ("middle".into(), 440.0),
                ("right".into(), 300.0),
            ],
        );
        assert_eq!(lengths(&sizes), [260.0, 440.0, 300.0]);
        // a saved size past the section's maximum is brought inside it
        sizes.set(
            "app",
            [
                ("left".into(), 900.0),
                ("middle".into(), 100.0),
                ("right".into(), 300.0),
            ],
        );
        assert_eq!(lengths(&sizes), [400.0, 300.0, 300.0]);
        // sizes saved for other children (a section renamed since) are
        // ignored as a whole
        sizes.set("app", [("left".into(), 260.0), ("center".into(), 440.0)]);
        assert_eq!(lengths(&sizes), [200.0, 500.0, 300.0]);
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
