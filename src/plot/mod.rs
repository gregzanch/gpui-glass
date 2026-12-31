//! [`Plot`]: a plot for measured and simulated data, in the look of the
//! panels.
//!
//! gpui-component's charts place their points on a category axis, one
//! series each, which suits a dashboard. An engineering plot needs numbers
//! on both axes, several traces over each other, a log axis, and ways to
//! look closer and to mark what was found, so this one is drawn here, with
//! the palette's plot tokens.
//!
//! ```no_run
//! # use gpui_kit::*;
//! use gpui_glass::plot::{Plot, Series};
//!
//! # fn response(freq: &[f64], measured: &[f64], model: &[f64]) -> impl IntoElement {
//! Plot::new("response")
//!     .series(Series::xy("Measured", freq, measured))
//!     .series(Series::xy("Model", freq, model).dashed())
//!     .x_label("Frequency (Hz)")
//!     .y_label("Level (dB)")
//!     .log_x()
//!     .marker_x(1000.0, "f0")
//!     .height(220.0)
//! # }
//! ```
//!
//! # What it draws
//!
//! - Any number of [`Series`], each a line, steps or points, solid, dashed
//!   or dotted, over linear or log axes with ticks at round values.
//! - [`Series::markers`], [`Series::stems`], [`Series::bars`] and
//!   [`Series::histogram`] for individual samples and distributions.
//! - A [`Heatmap`], [`Band`] or [`Span`] behind the traces. A [`ColorScale`]
//!   draws the key for the same values.
//! - [`PolarPlot`] draws bearings and radii on a circle or semicircle.
//! - A long recording as a [`Signal`]: every pixel column from its lowest
//!   to its highest sample, so nothing is lost or invented when thousands
//!   of samples share a pixel, and a frame costs the same for a second of
//!   sound as for an hour. [`Waveform`] is a plot set up for one, which a
//!   right click colors by frequency or turns into its spectrogram.
//! - Marker lines and callouts ([`Annotation`]): the app's, and the ones
//!   the user adds.
//!
//! # What the user can do
//!
//! | Where | Wheel | Shift + wheel | Cmd/Ctrl + wheel | Drag | Double click |
//! | --- | --- | --- | --- | --- | --- |
//! | The plot | zoom both axes about the pointer | pan along x | zoom both axes | pan | fit the data again |
//! | An axis | zoom that axis | pan that axis | zoom that axis | pan that axis | fit that axis |
//!
//! - Hover to reveal the top-right lock. It stops zoom, pan and fit on
//!   the plot and both axes, and stays visible until unlocked.
//! - The pointer shows a crosshair and reads the nearest sample of every
//!   trace.
//! - A legend entry hides and shows its trace.
//! - A right click on a trace (or its legend entry) edits its style:
//!   color, line width, solid, dashed or dotted, line, steps or points.
//! - A right click on an axis switches it between linear and log.
//! - A right click on the plot adds a callout (a text box with an arrow,
//!   which snaps to the nearest trace and takes its color) or a vertical
//!   or horizontal line, and opens the plot's own style: text size, how
//!   many ticks, the steps between them, the grid and the colors.
//! - Annotations are dragged where they belong; a double click or a right
//!   click edits or deletes them.
//!
//! # Where that is kept
//!
//! Like the rows in [`widgets`](crate::widgets), the plot is given its
//! data every frame and keeps none of it. What the user did to it is a
//! [`PlotState`]: kept per `id` by the plot itself, or owned by the app
//! ([`Plot::state`]), which can then save it as one line of text
//! ([`PlotState::to_pref`]) and watch or change it.

mod axis;
mod bands;
mod editor;
mod heatmap;
mod interact;
mod layers;
mod measurement;
pub(crate) mod paint;
mod polar;
mod series;
mod spectrogram;
mod state;
mod waveform;

use std::rc::Rc;

use gpui_kit::component::menu::{ContextMenuExt, PopupMenu};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub use axis::{nice_step, nice_ticks, tick_text, ticks, AxisScale, Tick};
pub use editor::PLOT_EDITOR;
pub use heatmap::{ColorScale, Heatmap};
pub use layers::{Band, Span};
pub use measurement::{Measurement, MeasurementCursors, PlotNavigator};
pub use paint::PlotMap;
pub use polar::PolarPlot;
pub use series::{
    series_color, LineType, MarkerShape, Peak, Series, SeriesKind, Signal, TraceStyle, LINE_WIDTHS,
};
pub use state::{
    Annotation, AxisState, Callout, LineStyle, MarkerLine, PlotEditor, PlotState, PlotStyle,
    PlotZoom, MAX_STEPS, MAX_TICKS, TEXT_SIZES,
};
pub use waveform::{time_text, time_text_to, Waveform};

use axis::{extent, padded};
use editor::{part, Base};
use paint::{Frame, Trace};
use series::color_of;

use crate::debug::{Mark, Marked};
use crate::focus::Pressable;
use crate::icons::Glyph;
use crate::theme::{self, fade, pal, pt};

/// Writes a value of an axis, given the value and how fine it should read:
/// the distance between ticks, or the readout's resolution.
pub(crate) type ValueFormat = Rc<dyn Fn(f64, f64) -> String>;
pub(crate) type ZoomHandler = Rc<dyn Fn(PlotZoom, &mut Window, &mut App)>;
/// Puts items of a view built on a plot at the top of its menu.
pub(crate) type MenuItems = Rc<dyn Fn(PopupMenu, &mut App) -> PopupMenu>;
pub(crate) type LayoutHandler = Rc<dyn Fn(&PlotMap, &mut Window, &mut App)>;

/// The span of an x axis shared by several plots: give the same link to
/// each ([`Plot::link_x`]) and a zoom or pan of one moves them all. The
/// span is in the data's units; `None` fits the data.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AxisLink {
    pub span: Option<[f64; 2]>,
}

#[derive(Clone, Default)]
struct AxisSpec {
    label: Option<SharedString>,
    scale: AxisScale,
    range: Option<[f64; 2]>,
    format: Option<ValueFormat>,
}

/// The debug selector of a plot's drawing area, for tests.
pub const PLOT_AREA: &str = "plot-area";
/// The debug selector of the zoom and pan lock, also used by the player.
pub const PLOT_LOCK: &str = "plot-lock";
pub(crate) const LOCK_SIZE: f32 = 22.;
const LOCK_INSET: f32 = 3.;
/// The start of the debug selector of a legend entry, for tests: the
/// first is `plot-legend-0`.
pub const PLOT_LEGEND: &str = "plot-legend";

/// A plot of engineering data that the user pans, zooms, restyles and
/// annotates. See the [module](self) for what it does.
#[derive(IntoElement)]
pub struct Plot {
    id: ElementId,
    series: Vec<Series>,
    layers: layers::Layers,
    cursors: Option<MeasurementCursors>,
    x: AxisSpec,
    y: AxisSpec,
    fixed: Vec<Annotation>,
    height: Option<f32>,
    legend: Option<bool>,
    interactive: bool,
    locked: [bool; 2],
    style: PlotStyle,
    state: Option<Entity<PlotState>>,
    link_x: Option<Entity<AxisLink>>,
    on_zoom: Option<ZoomHandler>,
    on_layout: Option<LayoutHandler>,
    menu_items: Option<MenuItems>,
    key: Vec<(Rgba, SharedString)>,
}

impl Plot {
    /// An empty plot. `id` keeps what the user did to it across frames, so
    /// it must be unique among the plots drawn beside it.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Plot {
            id: id.into(),
            series: Vec::new(),
            layers: layers::Layers::default(),
            cursors: None,
            x: AxisSpec::default(),
            y: AxisSpec::default(),
            fixed: Vec::new(),
            height: Some(200.0),
            legend: None,
            interactive: true,
            locked: [false, false],
            style: PlotStyle::default(),
            state: None,
            link_x: None,
            on_zoom: None,
            on_layout: None,
            menu_items: None,
            key: Vec::new(),
        }
    }

    /// Add a series. They draw in the order given, the last on top. The
    /// name is what the user's style for it and its hidden state are kept
    /// by, so two series of one plot should not share one.
    pub fn series(mut self, series: Series) -> Self {
        self.series.push(series);
        self
    }

    /// Overlay sample-snapped A/B cursors and show their measurements below the axes.
    pub fn cursors(mut self, cursors: MeasurementCursors) -> Self {
        self.cursors = Some(cursors);
        self
    }

    /// Shade the region between two curves behind the traces. Included in the fit.
    pub fn band(mut self, band: Band) -> Self {
        self.layers.bands.push(band);
        self
    }

    /// Highlight an interval of either axis. Spans never change the fit.
    pub fn span(mut self, span: Span) -> Self {
        self.layers.spans.push(span);
        self
    }

    /// Set the scalar field behind the traces. The name labels the pointer readout.
    pub fn heatmap(mut self, name: impl Into<SharedString>, field: &Heatmap) -> Self {
        self.layers.field = Some((name.into(), field.clone()));
        self
    }

    /// Add a line through `points`: `series(Series::new(name, points))`.
    pub fn line(
        self,
        name: impl Into<SharedString>,
        points: impl IntoIterator<Item = [f64; 2]>,
    ) -> Self {
        self.series(Series::new(name, points))
    }

    /// The x axis' name with its unit, under the plot: "Time (ms)".
    pub fn x_label(mut self, label: impl Into<SharedString>) -> Self {
        self.x.label = Some(label.into());
        self
    }

    /// The y axis' name with its unit, above the plot: "Level (dB)".
    pub fn y_label(mut self, label: impl Into<SharedString>) -> Self {
        self.y.label = Some(label.into());
        self
    }

    /// A logarithmic x axis (the user can switch it back).
    pub fn log_x(mut self) -> Self {
        self.x.scale = AxisScale::Log;
        self
    }

    /// A logarithmic y axis (the user can switch it back).
    pub fn log_y(mut self) -> Self {
        self.y.scale = AxisScale::Log;
        self
    }

    /// Show x from `lo` to `hi` instead of fitting the data. The user can
    /// still zoom; a double click comes back here.
    pub fn x_range(mut self, lo: f64, hi: f64) -> Self {
        self.x.range = Some([lo, hi]);
        self
    }

    /// Show y from `lo` to `hi` instead of fitting the data.
    pub fn y_range(mut self, lo: f64, hi: f64) -> Self {
        self.y.range = Some([lo, hi]);
        self
    }

    /// How x values read on the ticks and in the pointer's readout.
    pub fn x_format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.x.format = Some(Rc::new(move |value, _| format(value)));
        self
    }

    /// How y values read on the ticks and in the pointer's readout.
    pub fn y_format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.y.format = Some(Rc::new(move |value, _| format(value)));
        self
    }

    /// Like [`x_format`](Self::x_format), for a format that follows the
    /// zoom: it is also given how fine the value should read (the distance
    /// between two ticks, or the readout's resolution; 0 when the ticks are
    /// not evenly spaced), to choose its digits by, as
    /// [`time_text_to`] does.
    pub fn x_format_to(mut self, format: impl Fn(f64, f64) -> String + 'static) -> Self {
        self.x.format = Some(Rc::new(format));
        self
    }

    /// Like [`y_format`](Self::y_format), for a format that follows the
    /// zoom.
    pub fn y_format_to(mut self, format: impl Fn(f64, f64) -> String + 'static) -> Self {
        self.y.format = Some(Rc::new(format));
        self
    }

    /// An annotation of the app's: drawn like the user's, but not theirs
    /// to move or delete. (The user's are in [`PlotState::annotations`].)
    pub fn annotation(mut self, annotation: Annotation) -> Self {
        self.fixed.push(annotation);
        self
    }

    /// A vertical line at `x` with a word at its top: a cursor, a
    /// resonance, the playhead. `annotation(Annotation::vertical(x, label))`.
    pub fn marker_x(self, x: f64, label: impl Into<String>) -> Self {
        self.annotation(Annotation::vertical(x, label))
    }

    /// A horizontal line at `y` with a word at its right end: a limit, a
    /// target.
    pub fn marker_y(self, y: f64, label: impl Into<String>) -> Self {
        self.annotation(Annotation::horizontal(y, label))
    }

    /// The height of the whole plot in points, labels included (200 by
    /// default).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height.max(60.0));
        self
    }

    /// Take the height of the container instead of a fixed one: for a plot
    /// that is the whole content of a section or a panel body.
    pub fn fill(mut self) -> Self {
        self.height = None;
        self
    }

    /// Show the legend or not. Without this it shows when there is more
    /// than one series.
    pub fn legend(mut self, show: bool) -> Self {
        self.legend = Some(show);
        self
    }

    /// Whether the pointer reads values, zooms, pans and edits (it does by
    /// default). Turn it off for a plot that only shows.
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Leave the x axis alone when the user zooms or drags over the plot
    /// itself. The axis under the plot still zooms and pans it.
    pub fn lock_x(mut self) -> Self {
        self.locked[0] = true;
        self
    }

    /// Leave the y axis alone when the user zooms or drags over the plot
    /// itself: for a recording, where looking closer means a shorter time
    /// and not a smaller level. The axis beside the plot still zooms and
    /// pans it.
    pub fn lock_y(mut self) -> Self {
        self.locked[1] = true;
        self
    }

    /// How the plot itself is drawn: text size, ticks, grid, colors. The
    /// user's own choices, once made, are kept in [`PlotState::style`] and
    /// come first.
    pub fn style(mut self, style: PlotStyle) -> Self {
        self.style = style.normalized();
        self
    }

    /// Keep what the user does to the plot in `state` instead of in the
    /// plot's own, so the app can save it ([`PlotState::to_pref`]), watch
    /// it or change it.
    pub fn state(mut self, state: &Entity<PlotState>) -> Self {
        self.state = Some(state.clone());
        self
    }

    /// Share the x axis' span with every other plot given the same link.
    pub fn link_x(mut self, link: &Entity<AxisLink>) -> Self {
        self.link_x = Some(link.clone());
        self
    }

    /// Hear what the user zoomed to, each time it changes: to load more
    /// detail for it, say.
    pub fn on_zoom(mut self, f: impl Fn(PlotZoom, &mut Window, &mut App) + 'static) -> Self {
        self.on_zoom = Some(Rc::new(f));
        self
    }

    /// Hear where the plot put things, every frame it draws: its drawing
    /// area in the window and what its axes show. For drawing something of
    /// the app's own over the data.
    pub fn on_layout(mut self, f: impl Fn(&PlotMap, &mut Window, &mut App) + 'static) -> Self {
        self.on_layout = Some(Rc::new(f));
        self
    }

    /// What colors mean, where a legend goes: to read, not to press.
    pub(crate) fn key(mut self, key: Vec<(Rgba, SharedString)>) -> Self {
        self.key = key;
        self
    }

    /// Items above the plot's own in the menu over the data.
    pub(crate) fn menu_items(mut self, items: MenuItems) -> Self {
        self.menu_items = Some(items);
        self
    }
}

/// Redraws the view that holds a plot when state the app owns changes.
struct Watch {
    _state: Option<Subscription>,
    _link: Option<Subscription>,
}

/// A small glyph on a larger target. Keep its presses off the underlying
/// canvas, which otherwise starts a pan or seeks in the player.
pub(crate) fn lock_button(
    id: &ElementId,
    locked: bool,
    toggle: impl Fn(&mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let p = pal(cx);
    let (glyph, label) = if locked {
        (Glyph::Lock, "Unlock zoom and pan")
    } else {
        (Glyph::Unlock, "Lock zoom and pan")
    };
    div()
        .id(part(id, "navigation-lock"))
        .debug_selector(|| PLOT_LOCK.into())
        .mark(Mark::button(label).checked(locked))
        .absolute()
        .size(pt(LOCK_SIZE, cx))
        .flex()
        .items_center()
        .justify_center()
        .rounded(pt(5., cx))
        .bg(fade(p.ground, 0.7))
        .text_color(if locked { p.ink_2 } else { p.muted })
        .hover(|s| s.bg(p.ground).text_color(p.ink))
        .cursor_pointer()
        .child(Icon::new(glyph).with_size(pt(14., cx)))
        .key_stop(cx)
        .tooltip(move |w, cx| Tooltip::new(label).build(w, cx))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            toggle(cx);
        })
}

impl RenderOnce for Plot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        let id = self.id.clone();
        let state = match &self.state {
            Some(state) => state.clone(),
            None => window.use_keyed_state(id.clone(), cx, |_, _| PlotState::default()),
        };
        if self.state.is_some() || self.link_x.is_some() {
            // the app's entities do not redraw this view by themselves
            let (owned, link) = (self.state.clone(), self.link_x.clone());
            window.use_keyed_state(part(&id, "watch"), cx, move |_, cx| Watch {
                _state: owned.map(|s| cx.observe(&s, |_, _, cx| cx.notify())),
                _link: link.map(|l| cx.observe(&l, |_, _, cx| cx.notify())),
            });
        }
        let snapshot = state.read(cx).clone();
        let style = snapshot.style.unwrap_or(self.style).normalized();
        let scales = [
            snapshot.x.scale.unwrap_or(self.x.scale),
            snapshot.y.scale.unwrap_or(self.y.scale),
        ];

        let bases: Vec<Base> = self
            .series
            .iter()
            .enumerate()
            .map(|(i, s)| Base {
                name: s.name.clone(),
                style: s.style,
                color: s.style.color.map_or_else(|| series_color(i, cx), color_of),
            })
            .collect();
        // each series with the user's style over the app's
        let traces: Vec<Trace> = self
            .series
            .iter()
            .zip(&bases)
            .map(|(series, base)| {
                let style = snapshot.trace_style(&series.name).unwrap_or(series.style);
                Trace {
                    series: series.clone(),
                    style,
                    color: style.color.map_or(base.color, color_of),
                }
            })
            .collect();
        let shown: Vec<Trace> = traces
            .iter()
            .filter(|t| !snapshot.is_hidden(&t.series.name))
            .cloned()
            .collect();

        // what each axis shows: the user's span, else the range asked for,
        // else what the traces that show cover
        let placed = |scale: AxisScale, range: Option<[f64; 2]>| {
            range
                .and_then(|[lo, hi]| Some([scale.place(lo)?, scale.place(hi)?]))
                .filter(|[lo, hi]| lo < hi)
        };
        let fit = |axis: usize| {
            let all = shown
                .iter()
                .filter_map(|t| t.series.extent(axis, scales[axis]));
            let all = extent(
                all.flatten()
                    .chain(self.layers.extent(axis, scales).into_iter().flatten()),
            );
            // a spectrogram has edges of its own: no room past half the rate
            match all {
                Some([lo, hi])
                    if lo < hi
                        && (self.layers.field.is_some()
                            || (axis == 1
                                && shown.first().is_some_and(|t| t.series.is_spectrogram()))) =>
                {
                    [lo, hi]
                }
                _ => padded(all),
            }
        };
        let homes = [
            placed(scales[0], self.x.range).unwrap_or_else(|| fit(0)),
            placed(scales[1], self.y.range).unwrap_or_else(|| fit(1)),
        ];
        let user_x = match &self.link_x {
            Some(link) => link.read(cx).span,
            None => snapshot.x.span,
        };
        let spans = [
            placed(scales[0], user_x).unwrap_or(homes[0]),
            placed(scales[1], snapshot.y.span).unwrap_or(homes[1]),
        ];

        let show_legend = self.legend.unwrap_or(self.series.len() > 1);
        let header = (self.y.label.is_some() || show_legend).then(|| {
            let swatch = |color: Rgba| div().w(px(12.0)).h(px(3.0)).rounded(px(1.5)).bg(color);
            let mut legend = div().flex().flex_wrap().justify_end().gap_x(px(12.0));
            legend = legend.children(self.key.iter().map(|(color, words)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(pt(theme::TEXT_CAPTION, cx))
                    .text_color(p.ink_2)
                    .child(swatch(*color))
                    .child(words.clone())
            }));
            if show_legend {
                for (i, trace) in traces.iter().enumerate() {
                    let name = trace.series.name.clone();
                    let off = snapshot.is_hidden(&name);
                    let color = trace.color;
                    let (toggle, edit) = (state.clone(), state.clone());
                    let (n1, n2) = (name.clone(), name.clone());
                    legend = legend.child(
                        div()
                            .id(("legend", i))
                            .debug_selector(move || format!("{PLOT_LEGEND}-{i}"))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .text_size(pt(theme::TEXT_CAPTION, cx))
                            .text_color(if off { p.faint } else { p.ink_2 })
                            .hover(|s| s.text_color(p.ink))
                            .child(swatch(if off { fade(color, 0.3) } else { color }))
                            .child(name)
                            .on_click(move |_, _, cx| {
                                toggle.update(cx, |state, cx| {
                                    state.toggle_hidden(&n1);
                                    cx.notify();
                                })
                            })
                            // the legend is the easy way to a thin trace's style
                            .on_mouse_down(MouseButton::Right, move |e, _, cx| {
                                cx.stop_propagation();
                                edit.update(cx, |state, cx| {
                                    state.live.editor =
                                        Some((PlotEditor::Trace(n2.clone()), e.position));
                                    cx.notify();
                                })
                            }),
                    );
                }
            }
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(pt(theme::TEXT_CAPTION, cx))
                        .text_color(p.muted)
                        .child(self.y.label.clone().unwrap_or_default()),
                )
                .child(legend)
        });
        let footer = self.x.label.clone().map(|label| {
            div()
                .flex()
                .justify_center()
                .text_size(pt(theme::TEXT_CAPTION, cx))
                .text_color(p.muted)
                .child(label)
        });

        let raster = self.layers.field.as_ref().map(|_| {
            window.use_keyed_state(part(&id, "heatmap"), cx, |_, cx| {
                cx.on_release(heatmap::Raster::clear).detach();
                heatmap::Raster::default()
            })
        });
        let measurement = self.cursors.as_ref().map(|c| c.readout(cx));
        let grip = if self.cursors.is_some() {
            ["cursor-a", "cursor-b"].map(|name| {
                let index = usize::from(name == "cursor-b");
                crate::motion::eased_flag(
                    part(&id, name),
                    matches!(snapshot.live.drag,Some(state::Drag::Cursor(i)) if i==index),
                    window,
                    cx,
                )
            })
        } else {
            [0.; 2]
        };
        let frame = Rc::new(Frame {
            cursors: self.cursors,
            layers: self.layers,
            raster,
            traces: shown,
            scales,
            formats: [self.x.format, self.y.format],
            y_label: self.y.label,
            spans,
            homes,
            locked: self.locked,
            fixed: self.fixed,
            annotations: snapshot.annotations.clone(),
            style,
            own_style: self.style,
            interactive: self.interactive,
            on_zoom: self.on_zoom,
            on_layout: self.on_layout,
            menu_items: self.menu_items,
            state: state.clone(),
            link_x: self.link_x,
        });
        let area = {
            let frame = frame.clone();
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |bounds, hitbox, window, cx| {
                    let (map, grips) = frame.paint(bounds, window, cx);
                    if let Some(cursors) = &frame.cursors {
                        cursors.paint(&map, grip, window, cx);
                    }
                    if let Some(on_layout) = &frame.on_layout {
                        on_layout(&map, window, cx);
                    }
                    if !frame.interactive {
                        return;
                    }
                    let (hover, busy) = {
                        let live = &frame.state.read(cx).live;
                        (live.hover, live.drag.is_some() || live.editor.is_some())
                    };
                    if let Some(at) = hover.filter(|_| hitbox.is_hovered(window)) {
                        let style = interact::cursor(&frame, &map, &grips, at, cx);
                        window.set_cursor_style(style, &hitbox);
                        let free = interact::grip_at(&grips, at).is_none();
                        if !busy
                            && free
                            && frame.cursor_at(&map, at).is_none()
                            && map.well.contains(&at)
                        {
                            frame.paint_readout(at, &map, window, cx);
                        }
                    }
                    interact::listen(frame, map, grips, hitbox, window);
                },
            )
            .size_full()
        };
        let area = div()
            .id(part(&id, "area"))
            .debug_selector(|| PLOT_AREA.to_string())
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .relative()
            .child(area)
            .when(
                self.interactive && (snapshot.navigation_locked || snapshot.live.hover.is_some()),
                |area| {
                    let lock = lock_button(
                        &id,
                        snapshot.navigation_locked,
                        move |cx| {
                            state.update(cx, |s, cx| {
                                s.navigation_locked = !s.navigation_locked;
                                if matches!(s.live.drag, Some(state::Drag::Pan { .. })) {
                                    s.live.drag = None;
                                }
                                cx.notify();
                            });
                        },
                        cx,
                    );
                    area.child(
                        lock.top(paint::line_height(style.text_size, cx) * 0.5 + px(LOCK_INSET))
                            .right(px(paint::RIGHT_MARGIN + LOCK_INSET)),
                    )
                },
            );
        let area = if self.interactive {
            let frame = frame.clone();
            area.context_menu(move |menu, _, cx| editor::menu(menu, &frame, cx))
                .into_any_element()
        } else {
            area.into_any_element()
        };

        // the open editor floats over everything, where the press was
        let panel = snapshot
            .live
            .editor
            .as_ref()
            .filter(|_| self.interactive)
            .and_then(|(editor, at)| {
                let panel = editor::panel(&id, editor, &snapshot, &bases, &frame, cx)?;
                Some(
                    deferred(
                        anchored()
                            .position(*at + point(px(8.0), px(8.0)))
                            .snap_to_window_with_margin(px(8.0))
                            .child(panel),
                    )
                    .with_priority(1),
                )
            });

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .w_full()
            .map(|d| match self.height {
                Some(h) => d.h(px(h)).flex_shrink_0(),
                None => d.h_full().min_h(px(60.0)),
            })
            .children(header)
            .child(area)
            .children(footer)
            .children(measurement)
            .children(panel)
    }
}
