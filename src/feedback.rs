//! Feedback: what tells the user how things stand while there is nothing
//! else to show. Loaders for work with no progress to report, skeletons
//! for content on its way, an empty state for a list with nothing in it,
//! and a badge for a status in a word.
//!
//! A loader moves for as long as it is drawn and costs a frame every
//! frame, so draw one only while the work is under way. When the system
//! asks for less motion the loaders stand still.
//!
//! Gaps, paddings and heights come from the theme's metrics, so they
//! follow the density and the interface scale. A size the app gives (a
//! loader's, a skeleton's) is in design points: it grows with the scale,
//! like the text beside it, and is the same at every density.
//!
//! ```no_run
//! use gpui_glass::feedback::{self, Tone};
//! use gpui_glass::theme;
//! use gpui_kit::*;
//!
//! fn status(running: bool, cx: &App) -> Div {
//!     div()
//!         .flex()
//!         .items_center()
//!         .gap(theme::sizes(cx).space_m)
//!         .children(running.then(|| feedback::spinner("run").size(14.0)))
//!         .child(feedback::badge(
//!             if running { "Running" } else { "Ready" },
//!             if running { Tone::Accent } else { Tone::Good },
//!             cx,
//!         ))
//! }
//! ```

mod console;
mod toast;
pub use console::{LogConsole, LogLevel};
pub use toast::{Toast, ToastId, ToastStack};

use std::f32::consts::TAU;
use std::time::Duration;

use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::corners::{Skin, Skinned};
use crate::motion::{self, child_id};
use crate::rich_text::RichText;
use crate::theme::{self, accent, fade, pal, pt};

/// How a [`Loader`] moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoaderKind {
    /// An arc that turns on a faint ring.
    Spinner,
    /// Three dots that swell one after the other.
    Dots,
    /// Four bars that rise and fall, like a level meter.
    Bars,
    /// A dot with a ring that spreads from it and fades: something is
    /// live.
    Pulse,
}

impl LoaderKind {
    /// Every kind, in the order above.
    pub const ALL: [LoaderKind; 4] = [
        LoaderKind::Spinner,
        LoaderKind::Dots,
        LoaderKind::Bars,
        LoaderKind::Pulse,
    ];

    /// The kind's name, for a caption or a menu.
    pub const fn label(self) -> &'static str {
        match self {
            LoaderKind::Spinner => "Spinner",
            LoaderKind::Dots => "Dots",
            LoaderKind::Bars => "Bars",
            LoaderKind::Pulse => "Pulse",
        }
    }

    /// How long one cycle takes.
    pub const fn period(self) -> Duration {
        Duration::from_millis(match self {
            LoaderKind::Spinner => 900,
            LoaderKind::Dots => 1200,
            LoaderKind::Bars => 1000,
            LoaderKind::Pulse => 1500,
        })
    }

    /// The loader's width for a height of `size` points.
    pub fn width(self, size: f32) -> f32 {
        match self {
            LoaderKind::Spinner | LoaderKind::Pulse => size,
            LoaderKind::Dots => {
                let dot = size * DOT_SHARE;
                DOTS as f32 * dot + (DOTS - 1) as f32 * dot * DOT_GAP
            }
            LoaderKind::Bars => (2 * BARS - 1) as f32 * size * BAR_SHARE,
        }
    }
}

/// The spinner's stroke, as a share of its size, and the least it is.
const STROKE_SHARE: f32 = 0.13;
const MIN_STROKE: f32 = 1.5;
/// The arc covers this share of the circle.
const SWEEP: f32 = 0.3;
const SEGMENTS: usize = 20;
/// The ring the arc runs on is drawn this faint.
const TRACK_ALPHA: f32 = 0.18;

const DOTS: usize = 3;
/// A dot's diameter as a share of the loader's height, and the gap
/// between two as a share of a dot.
const DOT_SHARE: f32 = 0.34;
const DOT_GAP: f32 = 0.6;
/// How far into the cycle each dot trails the one before it.
const DOT_LAG: f32 = 0.16;

const BARS: usize = 4;
/// A bar's width (and the gap between two) as a share of the height.
const BAR_SHARE: f32 = 0.16;
/// A bar is never shorter than this share of the height.
const BAR_FLOOR: f32 = 0.3;

/// The pulse's steady dot, as a share of its size.
const PULSE_DOT: f32 = 0.36;

/// A loader's size unless told, in design points.
const DEFAULT_SIZE: f32 = 16.0;

/// How strongly dot `index` shows at `phase` of the cycle, 0..1: each
/// swells in turn and rests for the other half of the cycle.
pub fn dot_level(phase: f32, index: usize) -> f32 {
    (TAU * (phase - index as f32 * DOT_LAG)).sin().max(0.0)
}

/// The height of bar `index` at `phase` of the cycle, as a share of the
/// loader's height: between 0.3 and 1, each bar out of step
/// with its neighbors.
pub fn bar_level(phase: f32, index: usize) -> f32 {
    // steps of a little under a third of a turn keep neighbors apart
    let wave = 0.5 + 0.5 * (TAU * (phase + index as f32 * 0.29)).sin();
    BAR_FLOOR + (1.0 - BAR_FLOOR) * wave
}

/// An animation that says work is under way and has no progress to
/// report. Made by [`spinner`], [`dots`], [`bars`] and [`pulse`], or
/// [`Loader::new`] with a [`LoaderKind`]. It moves for as long as it is
/// drawn.
#[derive(IntoElement)]
pub struct Loader {
    id: ElementId,
    kind: LoaderKind,
    size: f32,
    color: Option<Rgba>,
}

impl Loader {
    /// A loader of `kind` under `id`, unique among its siblings.
    pub fn new(id: impl Into<ElementId>, kind: LoaderKind) -> Self {
        Loader {
            id: id.into(),
            kind,
            size: DEFAULT_SIZE,
            color: None,
        }
    }

    /// The loader's height in design points, which grow with the
    /// interface scale (a spinner and a pulse are as wide;
    /// dots and bars are a little wider). 16 unless told; at least 4.
    pub fn size(mut self, size: f32) -> Self {
        if size.is_finite() {
            self.size = size.max(4.0);
        }
        self
    }

    /// The loader's color. The accent unless told.
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }
}

/// An arc that turns: the plain "working on it".
pub fn spinner(id: impl Into<ElementId>) -> Loader {
    Loader::new(id, LoaderKind::Spinner)
}

/// Three dots that swell in turn: waiting on an answer.
pub fn dots(id: impl Into<ElementId>) -> Loader {
    Loader::new(id, LoaderKind::Dots)
}

/// Bars that rise and fall: something is playing or streaming.
pub fn bars(id: impl Into<ElementId>) -> Loader {
    Loader::new(id, LoaderKind::Bars)
}

/// A dot with a spreading ring: something is live.
pub fn pulse(id: impl Into<ElementId>) -> Loader {
    Loader::new(id, LoaderKind::Pulse)
}

/// A point of the circle of `radius` about `center`, `turns` around from
/// the top.
fn on_circle(center: Point<Pixels>, radius: f32, turns: f32) -> Point<Pixels> {
    let angle = TAU * (turns - 0.25);
    point(
        center.x + px(radius * angle.cos()),
        center.y + px(radius * angle.sin()),
    )
}

/// Stroke `sweep` turns of a circle, starting `from` turns from the top.
fn paint_arc(
    center: Point<Pixels>,
    radius: f32,
    stroke: f32,
    (from, sweep): (f32, f32),
    color: Rgba,
    window: &mut Window,
) {
    let mut builder = PathBuilder::stroke(px(stroke));
    builder.move_to(on_circle(center, radius, from));
    for step in 1..=SEGMENTS {
        let turns = from + sweep * step as f32 / SEGMENTS as f32;
        builder.line_to(on_circle(center, radius, turns));
    }
    // a path too small to build is simply not drawn
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

/// A filled circle of `radius` about `center`.
fn paint_dot(center: Point<Pixels>, radius: f32, color: Rgba, window: &mut Window) {
    let place = Bounds::new(
        point(center.x - px(radius), center.y - px(radius)),
        size(px(2.0 * radius), px(2.0 * radius)),
    );
    window.paint_quad(fill(place, color).corner_radii(px(radius)));
}

fn paint_loader(
    kind: LoaderKind,
    phase: f32,
    bounds: Bounds<Pixels>,
    color: Rgba,
    window: &mut Window,
) {
    let height = f32::from(bounds.size.height);
    let center = bounds.center();
    match kind {
        LoaderKind::Spinner => {
            let stroke = (height * STROKE_SHARE).max(MIN_STROKE);
            let radius = ((height - stroke) / 2.0).max(1.0);
            let track = fade(color, TRACK_ALPHA);
            paint_arc(center, radius, stroke, (0.0, 1.0), track, window);
            paint_arc(center, radius, stroke, (phase, SWEEP), color, window);
        }
        LoaderKind::Dots => {
            let dot = height * DOT_SHARE;
            let pitch = dot * (1.0 + DOT_GAP);
            for index in 0..DOTS {
                let level = dot_level(phase, index);
                let x = bounds.left() + px(dot / 2.0 + index as f32 * pitch);
                let radius = dot / 2.0 * (0.7 + 0.3 * level);
                let ink = fade(color, 0.35 + 0.65 * level);
                paint_dot(point(x, center.y), radius, ink, window);
            }
        }
        LoaderKind::Bars => {
            let width = height * BAR_SHARE;
            for index in 0..BARS {
                let tall = height * bar_level(phase, index);
                let place = Bounds::new(
                    point(
                        bounds.left() + px(index as f32 * 2.0 * width),
                        center.y - px(tall / 2.0),
                    ),
                    size(px(width), px(tall)),
                );
                window.paint_quad(fill(place, color).corner_radii(px(width / 2.0)));
            }
        }
        LoaderKind::Pulse => {
            let dot = height * PULSE_DOT / 2.0;
            // the ring spreads from the dot to the edge, fading as it goes
            let spread = motion::ease(phase);
            let ring = dot + (height / 2.0 - dot) * spread;
            paint_dot(center, ring, fade(color, 0.45 * (1.0 - spread)), window);
            paint_dot(center, dot, color, window);
        }
    }
}

impl RenderOnce for Loader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kind = self.kind;
        let color = self.color.unwrap_or_else(|| accent(cx));
        let phase = motion::phase(self.id.clone(), kind.period(), window, cx);
        let height = theme::scaled(self.size, cx);
        div()
            .id(self.id)
            .w(px(kind.width(f32::from(height))))
            .h(height)
            .flex_none()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, _| paint_loader(kind, phase, bounds, color, window),
                )
                .size_full(),
            )
    }
}

/// A spinner and a line of text, for a row that waits: "Loading files".
pub fn loading_row(id: impl Into<ElementId>, label: impl Into<RichText>, cx: &App) -> Div {
    let s = theme::sizes(cx);
    div()
        .flex()
        .items_center()
        .gap(s.space_m)
        .h(s.row_h)
        .text_size(pt(theme::TEXT_BODY, cx))
        .text_color(pal(cx).muted)
        .child(spinner(id).size(14.0))
        .child(div().min_w_0().truncate().child(label.into()))
}

/// One breath of a skeleton, in and out.
const BREATH: Duration = Duration::from_millis(1600);
/// A skeleton's fill at the bottom of a breath, as a share of its fill at
/// the top.
const BREATH_LOW: f32 = 0.45;

/// How strongly a skeleton shows at `phase` of its breath:
/// 0.45 to 1 and back.
pub fn breath(phase: f32) -> f32 {
    let wave = 0.5 + 0.5 * (TAU * phase).cos();
    BREATH_LOW + (1.0 - BREATH_LOW) * wave
}

/// A quiet block in the place of content that is on its way, which
/// breathes while it waits. Give it the size of what will replace it, so
/// nothing moves when that arrives.
#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    width: Option<f32>,
    height: f32,
    radius: f32,
}

/// A skeleton as wide as its container and a line of text tall.
pub fn skeleton(id: impl Into<ElementId>) -> Skeleton {
    Skeleton {
        id: id.into(),
        width: None,
        height: 12.0,
        radius: 4.0,
    }
}

impl Skeleton {
    /// A width in design points, in place of the container's. It grows
    /// with the interface scale, as the height and the radius do.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(0.0));
        self
    }

    /// A height in design points. 12 unless told.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(1.0);
        self
    }

    /// The corner radius, in design points. 4 unless told.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.0);
        self
    }

    /// A circle `diameter` design points across: a picture or an icon to come.
    pub fn round(mut self, diameter: f32) -> Self {
        let diameter = diameter.max(1.0);
        self.width = Some(diameter);
        self.height = diameter;
        self.radius = diameter / 2.0;
        self
    }
}

impl RenderOnce for Skeleton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let phase = motion::phase(self.id.clone(), BREATH, window, cx);
        let height = theme::scaled(self.height, cx);
        // the height is rounded to a whole point: a round end stays round
        let radius = if self.radius * 2.0 >= self.height {
            height * 0.5
        } else {
            pt(self.radius, cx)
        };
        div()
            .id(self.id)
            .flex_none()
            .h(height)
            .skin(
                Skin::new(radius).fill(fade(pal(cx).chip_hover, breath(phase))),
                cx,
            )
            .map(|d| match self.width {
                Some(width) => d.w(theme::scaled(width, cx)),
                None => d.w_full(),
            })
    }
}

/// The widths of the lines of [`skeleton_lines`], as shares of the
/// container: uneven, like a paragraph.
const LINE_WIDTHS: [f32; 4] = [1.0, 0.92, 0.78, 0.6];

/// `lines` skeleton lines of uneven widths, in the place of a paragraph
/// or a list that is loading.
pub fn skeleton_lines(id: impl Into<ElementId>, lines: usize) -> SkeletonLines {
    SkeletonLines {
        id: id.into(),
        lines,
    }
}

/// Lines of skeleton, as wide as their container. Made by
/// [`skeleton_lines`].
#[derive(IntoElement)]
pub struct SkeletonLines {
    id: ElementId,
    lines: usize,
}

impl RenderOnce for SkeletonLines {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = std::sync::Arc::new(self.id);
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_m)
            .w_full()
            .children((0..self.lines).map(|line| {
                let share = LINE_WIDTHS[line % LINE_WIDTHS.len()];
                div()
                    .w(relative(share))
                    .child(skeleton(ElementId::NamedChild(
                        id.clone(),
                        format!("line-{line}").into(),
                    )))
            }))
    }
}

/// What a list or a panel says when it has nothing to show: a title, a
/// line on what would fill it, and optionally an icon above and a button
/// below.
#[derive(IntoElement)]
pub struct EmptyState {
    title: RichText,
    detail: Option<RichText>,
    icon: Option<Icon>,
    action: Option<AnyElement>,
}

/// An empty state that says `title`.
pub fn empty_state(title: impl Into<RichText>) -> EmptyState {
    EmptyState {
        title: title.into(),
        detail: None,
        icon: None,
        action: None,
    }
}

impl EmptyState {
    /// A quieter line under the title: how to put something here.
    pub fn detail(mut self, text: impl Into<RichText>) -> Self {
        self.detail = Some(text.into());
        self
    }

    /// An icon above the title.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// An element under the text, usually the button that adds the first
    /// item.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        let s = theme::sizes(cx);
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(s.space_s)
            .px(s.space_xl)
            .py(s.space_xl * 1.5)
            .skin(Skin::new(px(theme::R_CARD)).edge(px(1.0), p.hairline), cx)
            .text_center()
            .when_some(self.icon, |d, icon| {
                d.child(
                    div()
                        .size(s.control_h + s.space_xxs)
                        .mb(s.space_xxs)
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(p.chip)
                        .child(icon.with_size(theme::scaled(16.0, cx)).text_color(p.muted)),
                )
            })
            .child(
                div()
                    .text_size(pt(theme::TEXT_BODY, cx))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .child(self.title),
            )
            .when_some(self.detail, |d, detail| {
                d.child(
                    div()
                        .text_size(pt(theme::TEXT_SMALL, cx))
                        .text_color(p.muted)
                        .child(detail),
                )
            })
            .when_some(self.action, |d, action| {
                d.child(div().mt(s.space_s).child(action))
            })
    }
}

/// What a [`badge`] says by its color.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// No judgment: a count, a kind.
    Neutral,
    /// In the accent: under way, chosen.
    Accent,
    /// Fine, done, live.
    Good,
    /// Worth a look.
    Warn,
    /// Failed, or about to destroy something.
    Danger,
}

impl Tone {
    /// The badge's fill and its text color.
    pub fn colors(self, cx: &App) -> (Rgba, Rgba) {
        let p = pal(cx);
        match self {
            Tone::Neutral => (p.quiet, p.ink_2),
            Tone::Accent => (fade(accent(cx), 0.18), accent(cx)),
            Tone::Good => (p.live_soft, p.live),
            Tone::Warn => (fade(p.warn, 0.16), p.warn),
            Tone::Danger => (p.danger_soft, p.danger_ink),
        }
    }
}

/// A small pill that states a status in a word or two: "Live", "3 new",
/// "Failed".
pub fn badge(text: impl Into<RichText>, tone: Tone, cx: &App) -> Div {
    let (fill, ink) = tone.colors(cx);
    let s = theme::sizes(cx);
    // a line of label with the smallest step around it
    let height = s.label_h + s.space_xxs;
    div()
        .flex_none()
        .h(height)
        .px(s.field_pad)
        .flex()
        .items_center()
        .rounded(height * 0.5)
        .bg(fill)
        .text_size(pt(theme::TEXT_CAPTION, cx))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .whitespace_nowrap()
        .child(text.into())
}

/// A [`badge`] with a [`pulse`] before its text, for something that is
/// live right now: a recording, a stream, a connection.
pub fn live_badge(
    id: impl Into<ElementId>,
    text: impl Into<RichText>,
    tone: Tone,
    cx: &App,
) -> Div {
    let id = id.into();
    let (_, ink) = tone.colors(cx);
    badge(text, tone, cx)
        .gap(theme::scaled(5.0, cx))
        .pl(theme::sizes(cx).space_s)
        .child(pulse(child_id(&id, "pulse")).size(10.0).color(ink))
        // the pulse leads the text
        .flex_row_reverse()
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    #[test]
    fn the_dots_swell_one_after_the_other() {
        // each dot is at its fullest a lag after the one before it
        for index in 0..DOTS {
            let peak = 0.25 + index as f32 * DOT_LAG;
            assert!((dot_level(peak, index) - 1.0).abs() < 1e-5);
        }
        // and rests for half the cycle
        assert_eq!(dot_level(0.75, 0), 0.0);
        for step in 0..100 {
            let level = dot_level(step as f32 / 100.0, 1);
            assert!((0.0..=1.0).contains(&level));
        }
    }

    #[test]
    fn the_bars_stay_between_their_floor_and_the_full_height() {
        for index in 0..BARS {
            for step in 0..100 {
                let level = bar_level(step as f32 / 100.0, index);
                assert!((BAR_FLOOR - 1e-6..=1.0 + 1e-6).contains(&level), "{level}");
            }
        }
        // neighbors are out of step
        assert!((bar_level(0.0, 0) - bar_level(0.0, 1)).abs() > 0.1);
    }

    #[test]
    fn a_breath_goes_down_and_comes_back() {
        assert!((breath(0.0) - 1.0).abs() < 1e-6);
        assert!((breath(0.5) - BREATH_LOW).abs() < 1e-6);
        assert!((breath(1.0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn each_kind_knows_its_width() {
        assert_eq!(LoaderKind::Spinner.width(16.0), 16.0);
        assert_eq!(LoaderKind::Pulse.width(20.0), 20.0);
        // three dots and two gaps
        let dot = 20.0 * DOT_SHARE;
        assert!((LoaderKind::Dots.width(20.0) - (3.0 * dot + 2.0 * dot * DOT_GAP)).abs() < 1e-5);
        // four bars and three gaps of the same width
        assert!((LoaderKind::Bars.width(20.0) - 7.0 * 20.0 * BAR_SHARE).abs() < 1e-5);
        assert_eq!(LoaderKind::ALL.len(), 4);
    }

    #[test]
    fn a_loader_keeps_a_size_it_can_draw() {
        assert_eq!(spinner("a").size(1.0).size, 4.0);
        assert_eq!(spinner("a").size(f32::NAN).size, DEFAULT_SIZE);
        assert_eq!(dots("a").kind, LoaderKind::Dots);
        assert_eq!(bars("a").kind, LoaderKind::Bars);
        assert_eq!(pulse("a").kind, LoaderKind::Pulse);
        let round = skeleton("s").round(24.0);
        assert_eq!(
            (round.width, round.height, round.radius),
            (Some(24.0), 24.0, 12.0)
        );
    }
}
