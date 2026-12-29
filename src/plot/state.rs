//! What the user did to a plot: [`PlotState`], and the pieces it is made
//! of. The plot changes it; the app can own it, watch it and save it as
//! one line of text.

use gpui_kit::{Pixels, Point, SharedString};

use super::axis::AxisScale;
use super::series::{LineType, SeriesKind, TraceStyle, LINE_WIDTHS};
use crate::color_picker::{hex_text, parse_hex};

/// The user's part of one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AxisState {
    /// Linear or log, where the user switched it; `None` keeps the plot's
    /// own.
    pub scale: Option<AxisScale>,
    /// The values the axis shows from and to, where the user zoomed or
    /// panned; `None` fits the data (or the range the plot was given).
    pub span: Option<[f64; 2]>,
}

/// What the user zoomed a plot to, in the data's units: `None` on an axis
/// that still fits the data (or the range the plot was given).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlotZoom {
    pub x: Option<[f64; 2]>,
    pub y: Option<[f64; 2]>,
}

/// The stroke of a marker line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineStyle {
    /// `None` draws in the palette's marker color.
    pub color: Option<[u8; 3]>,
    /// Width in points.
    pub width: f32,
    pub line: LineType,
}

impl Default for LineStyle {
    fn default() -> Self {
        LineStyle {
            color: None,
            width: 1.0,
            line: LineType::Solid,
        }
    }
}

/// A line across the plot at one value of an axis, with a word beside it:
/// a limit, a resonance, the two -3 dB points of a filter.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkerLine {
    /// Vertical: at an x. Otherwise horizontal, at a y.
    pub vertical: bool,
    pub value: f64,
    pub label: String,
    pub style: LineStyle,
}

/// A text box with an arrow to a point of the plot.
#[derive(Clone, Debug, PartialEq)]
pub struct Callout {
    pub text: String,
    /// Where the arrow points, in the data's units.
    pub at: [f64; 2],
    /// From the arrow's tip to the middle of the box, in points, y down.
    pub offset: [f32; 2],
    /// The trace it points at: the arrow's tip snaps to that trace's
    /// samples when it is dragged, and the box takes the trace's color.
    pub trace: Option<SharedString>,
}

/// Something drawn over the data that is not data.
#[derive(Clone, Debug, PartialEq)]
pub enum Annotation {
    Line(MarkerLine),
    Callout(Callout),
}

impl Annotation {
    /// A vertical line at `x`.
    pub fn vertical(x: f64, label: impl Into<String>) -> Self {
        Annotation::Line(MarkerLine {
            vertical: true,
            value: x,
            label: label.into(),
            style: LineStyle::default(),
        })
    }

    /// A horizontal line at `y`.
    pub fn horizontal(y: f64, label: impl Into<String>) -> Self {
        Annotation::Line(MarkerLine {
            vertical: false,
            value: y,
            label: label.into(),
            style: LineStyle::default(),
        })
    }

    /// A callout whose arrow points at `at` (`[x, y]` in the data's
    /// units), its box up and to the right of it.
    pub fn callout(at: [f64; 2], text: impl Into<String>) -> Self {
        Annotation::Callout(Callout {
            text: text.into(),
            at,
            offset: DEFAULT_OFFSET,
            trace: None,
        })
    }

    /// Tie a callout to the trace named `name`: it takes that trace's
    /// color, and its tip snaps to the trace's samples when dragged. A line
    /// is left as it is.
    pub fn on_trace(mut self, name: impl Into<SharedString>) -> Self {
        if let Annotation::Callout(c) = &mut self {
            c.trace = Some(name.into());
        }
        self
    }

    /// Draw a line dashed. A callout is left as it is.
    pub fn dashed(self) -> Self {
        self.line_type(LineType::Dashed)
    }

    /// Draw a line dotted. A callout is left as it is.
    pub fn dotted(self) -> Self {
        self.line_type(LineType::Dotted)
    }

    fn line_type(mut self, line: LineType) -> Self {
        if let Annotation::Line(l) = &mut self {
            l.style.line = line;
        }
        self
    }

    /// A line's width in points. A callout is left as it is.
    pub fn width(mut self, width: f32) -> Self {
        if let Annotation::Line(l) = &mut self {
            l.style.width = clamp_width(width, 1.0);
        }
        self
    }

    /// A line's color. A callout is left as it is.
    pub fn color(mut self, rgb: [u8; 3]) -> Self {
        if let Annotation::Line(l) = &mut self {
            l.style.color = Some(rgb);
        }
        self
    }
}

/// Where a new callout's box sits from its tip: up and to the right.
pub(crate) const DEFAULT_OFFSET: [f32; 2] = [64.0, -44.0];

fn clamp_width(width: f32, default: f32) -> f32 {
    if width.is_finite() {
        width.clamp(LINE_WIDTHS[0], LINE_WIDTHS[1])
    } else {
        default
    }
}

/// The text size range a plot's style holds, in points.
pub const TEXT_SIZES: [f32; 2] = [8.0, 20.0];
/// The most labelled ticks a style can ask an axis for.
pub const MAX_TICKS: usize = 20;
/// The most steps between two labelled ticks.
pub const MAX_STEPS: usize = 10;

/// How the plot itself is drawn, apart from its traces: what the app gives
/// with [`Plot::style`](super::Plot::style), and what the user changes from
/// "Plot style" (then kept in [`PlotState`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotStyle {
    /// Size of the tick labels, readouts and annotations, in points (11).
    pub text_size: f32,
    /// About how many labelled ticks the x axis has (8).
    pub x_ticks: usize,
    /// About how many labelled ticks the y axis has (6).
    pub y_ticks: usize,
    /// Steps from one labelled tick to the next on a linear axis: 1 draws
    /// no lines between them, 5 draws four (1).
    pub steps: usize,
    /// Draw the grid lines.
    pub grid: bool,
    /// The plot's ground. `None` is the palette's inset well.
    pub background: Option<[u8; 3]>,
    /// The grid lines. `None` is the palette's graticule.
    pub grid_color: Option<[u8; 3]>,
    /// The tick labels. `None` is the palette's caption color.
    pub text_color: Option<[u8; 3]>,
}

impl Default for PlotStyle {
    fn default() -> Self {
        PlotStyle {
            text_size: crate::theme::TEXT_CAPTION,
            x_ticks: 8,
            y_ticks: 6,
            steps: 1,
            grid: true,
            background: None,
            grid_color: None,
            text_color: None,
        }
    }
}

impl PlotStyle {
    /// The style with every number inside its range.
    pub fn normalized(mut self) -> Self {
        self.text_size = if self.text_size.is_finite() {
            self.text_size.clamp(TEXT_SIZES[0], TEXT_SIZES[1])
        } else {
            crate::theme::TEXT_CAPTION
        };
        self.x_ticks = self.x_ticks.clamp(2, MAX_TICKS);
        self.y_ticks = self.y_ticks.clamp(2, MAX_TICKS);
        self.steps = self.steps.clamp(1, MAX_STEPS);
        self
    }
}

/// What the pointer is doing to the plot right now.
#[derive(Clone, Debug)]
pub(crate) enum Drag {
    /// A or B on the measurement trace.
    Cursor(usize),
    /// Moving the view: where the press was and the spans (axis positions)
    /// it started from, `None` for an axis the drag leaves alone.
    Pan {
        at: Point<Pixels>,
        x: Option<[f64; 2]>,
        y: Option<[f64; 2]>,
    },
    /// Moving the tip of callout `0`.
    Tip(usize),
    /// Moving the box of callout `0`; `1` is from the pointer to the
    /// middle of the box.
    Box(usize, Point<Pixels>),
    /// Moving marker line `0`.
    Line(usize),
}

/// What a right press landed on; the menu is built for it.
#[derive(Clone, Debug)]
pub(crate) enum Target {
    /// A trace, and its sample nearest the press.
    Trace(SharedString, [f64; 2]),
    Annotation(usize),
    /// An axis: 0 is x, 1 is y.
    Axis(usize),
    /// The plot's ground, at these values; and the nearest trace's nearest
    /// sample, when one is close enough to snap to.
    Well([f64; 2], Option<(SharedString, [f64; 2])>),
}

/// One of the small panels a plot opens over itself.
#[derive(Clone, Debug, PartialEq)]
pub enum PlotEditor {
    /// The style of the trace with this name.
    Trace(SharedString),
    /// The annotation at this place in [`PlotState::annotations`].
    Annotation(usize),
    /// The plot's own style.
    Plot,
}

/// The parts of a plot's state that last only as long as a gesture.
#[derive(Clone, Debug, Default)]
pub(crate) struct Live {
    pub drag: Option<Drag>,
    pub hover: Option<Point<Pixels>>,
    pub target: Option<Target>,
    /// Where in the window that press was.
    pub target_at: Point<Pixels>,
    /// The editor and the window position it opened at.
    pub editor: Option<(PlotEditor, Point<Pixels>)>,
}

impl PartialEq for Live {
    /// Two states are the same plot whatever the pointer is doing.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Everything the user changed about one plot: the zoom and scale of its
/// axes, which traces are hidden, how each is drawn, the annotations, and
/// the plot's own style.
///
/// A [`Plot`](super::Plot) keeps one per `id` by itself. To save it, watch
/// it or change it from code, own it in an entity and hand it to the plot
/// with [`Plot::state`](super::Plot::state):
///
/// ```
/// use gpui_glass::plot::{Annotation, PlotState};
///
/// let mut state = PlotState::default();
/// state.annotations.push(Annotation::vertical(950.0, "-3 dB").dotted());
/// let line = state.to_pref(); // one line, for your settings file
/// assert_eq!(PlotState::from_pref(&line), Some(state));
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlotState {
    pub x: AxisState,
    pub y: AxisState,
    /// Prevent zoom, pan and fit from this plot. Linked axes and changes
    /// made by the app still take effect.
    pub navigation_locked: bool,
    /// The names of the series the user hid from the legend.
    pub hidden: Vec<SharedString>,
    /// The styles the user gave traces, by series name.
    pub traces: Vec<(SharedString, TraceStyle)>,
    pub annotations: Vec<Annotation>,
    /// The plot style the user set; `None` keeps the plot's own.
    pub style: Option<PlotStyle>,
    pub(crate) live: Live,
}

impl PlotState {
    /// What the axes are zoomed to.
    pub fn zoom(&self) -> PlotZoom {
        PlotZoom {
            x: self.x.span,
            y: self.y.span,
        }
    }

    /// Fit the data again and put both axes back on the plot's own scales:
    /// what a double click does.
    pub fn reset_view(&mut self) {
        self.x = AxisState::default();
        self.y = AxisState::default();
    }

    /// Whether the user changed the view from the plot's own.
    pub fn view_changed(&self) -> bool {
        self.x != AxisState::default() || self.y != AxisState::default()
    }

    pub fn is_hidden(&self, name: &str) -> bool {
        self.hidden.iter().any(|n| n.as_ref() == name)
    }

    /// Hide the series named `name`, or show it again.
    pub fn toggle_hidden(&mut self, name: &SharedString) {
        match self.hidden.iter().position(|n| n == name) {
            Some(at) => {
                self.hidden.remove(at);
            }
            None => self.hidden.push(name.clone()),
        }
    }

    /// The style the user gave the trace named `name`, if any.
    pub fn trace_style(&self, name: &str) -> Option<TraceStyle> {
        self.traces
            .iter()
            .find(|(n, _)| n.as_ref() == name)
            .map(|(_, style)| *style)
    }

    /// Give the trace named `name` a style of the user's.
    pub fn set_trace_style(&mut self, name: &SharedString, style: TraceStyle) {
        let style = style.normalized();
        match self.traces.iter_mut().find(|(n, _)| n == name) {
            Some((_, kept)) => *kept = style,
            None => self.traces.push((name.clone(), style)),
        }
    }

    /// Put the trace named `name` back on the style the app gave it.
    pub fn clear_trace_style(&mut self, name: &str) {
        self.traces.retain(|(n, _)| n.as_ref() != name);
    }

    /// The editor that is open over the plot, if one is.
    pub fn editor(&self) -> Option<&PlotEditor> {
        self.live.editor.as_ref().map(|(editor, _)| editor)
    }

    /// Open `editor` with its corner at the window point `at`: what the
    /// plot's menu does, for a button of the app's own.
    pub fn open_editor(&mut self, editor: PlotEditor, at: Point<Pixels>) {
        self.live.editor = Some((editor, at));
    }

    /// Close the open editor.
    pub fn close_editor(&mut self) {
        self.live.editor = None;
    }

    /// The state as one line of text, for the app's settings file. The
    /// pointer's doings (a drag, an open editor) are not part of it.
    pub fn to_pref(&self) -> String {
        let mut line = String::from(PREF_VERSION);
        let mut push = |token: String| {
            if !line.ends_with('|') {
                line.push(' ');
            }
            line.push_str(&token);
        };
        if self.navigation_locked {
            push("lock=1".into());
        }
        for (key, axis) in [("x", &self.x), ("y", &self.y)] {
            if *axis != AxisState::default() {
                let scale = match axis.scale {
                    None => "-",
                    Some(AxisScale::Linear) => "lin",
                    Some(AxisScale::Log) => "log",
                };
                let span = match axis.span {
                    Some([lo, hi]) => format!("{lo}:{hi}"),
                    None => "-:-".to_string(),
                };
                push(format!("{key}={scale}:{span}"));
            }
        }
        for name in &self.hidden {
            push(format!("hide={}", escape(name)));
        }
        for (name, style) in &self.traces {
            push(format!(
                "trace={}:{}:{}:{}:{}",
                escape(name),
                color_text(style.color),
                style.width,
                style.line.key(),
                style.kind.key(),
            ));
        }
        for annotation in &self.annotations {
            match annotation {
                Annotation::Line(l) => push(format!(
                    "line={}:{}:{}:{}:{}:{}",
                    if l.vertical { "v" } else { "h" },
                    l.value,
                    escape(&l.label),
                    color_text(l.style.color),
                    l.style.width,
                    l.style.line.key(),
                )),
                Annotation::Callout(c) => push(format!(
                    "callout={}:{}:{}:{}:{}:{}",
                    c.at[0],
                    c.at[1],
                    c.offset[0],
                    c.offset[1],
                    c.trace.as_ref().map_or("-".to_string(), |t| escape(t)),
                    escape(&c.text),
                )),
            }
        }
        if let Some(s) = &self.style {
            push(format!(
                "style={}:{}:{}:{}:{}:{}:{}:{}",
                s.text_size,
                s.x_ticks,
                s.y_ticks,
                s.steps,
                if s.grid { 1 } else { 0 },
                color_text(s.background),
                color_text(s.grid_color),
                color_text(s.text_color),
            ));
        }
        line
    }

    /// Read a line written by [`to_pref`](Self::to_pref). `None` when the
    /// line does not start with the version tag. A part that is unknown or
    /// does not parse is skipped, so a line from a newer version still
    /// reads; numbers are clamped.
    pub fn from_pref(text: &str) -> Option<PlotState> {
        let text = text.trim().strip_prefix(PREF_VERSION)?;
        let mut state = PlotState::default();
        for (key, value) in text.split_whitespace().filter_map(|p| p.split_once('=')) {
            let parts: Vec<&str> = value.split(':').collect();
            let number = |i: usize| -> Option<f64> {
                parts.get(i)?.parse::<f64>().ok().filter(|v| v.is_finite())
            };
            let color = |i: usize| -> Option<Option<[u8; 3]>> {
                match *parts.get(i)? {
                    "-" => Some(None),
                    hex if hex.len() == 6 => parse_hex(hex).map(Some),
                    _ => None,
                }
            };
            let word = |i: usize| parts.get(i).and_then(|t| unescape(t));
            match key {
                "lock" => state.navigation_locked = value == "1",
                "x" | "y" => {
                    let scale = match parts.first().copied() {
                        Some("lin") => Some(AxisScale::Linear),
                        Some("log") => Some(AxisScale::Log),
                        _ => None,
                    };
                    let span = match (number(1), number(2)) {
                        (Some(lo), Some(hi)) if lo < hi => Some([lo, hi]),
                        _ => None,
                    };
                    let axis = AxisState { scale, span };
                    if key == "x" {
                        state.x = axis;
                    } else {
                        state.y = axis;
                    }
                }
                "hide" => {
                    if let Some(name) = unescape(value) {
                        if !state.is_hidden(&name) {
                            state.hidden.push(name.into());
                        }
                    }
                }
                "trace" => {
                    let style = (|| {
                        Some(TraceStyle {
                            color: color(1)?,
                            width: number(2)? as f32,
                            line: LineType::from_key(parts.get(3)?)?,
                            kind: SeriesKind::from_key(parts.get(4)?)?,
                        })
                    })();
                    if let (Some(name), Some(style)) = (word(0), style) {
                        state.set_trace_style(&name.into(), style);
                    }
                }
                "line" => {
                    let line = (|| {
                        Some(MarkerLine {
                            vertical: match *parts.first()? {
                                "v" => true,
                                "h" => false,
                                _ => return None,
                            },
                            value: number(1)?,
                            label: word(2)?,
                            style: LineStyle {
                                color: color(3)?,
                                width: clamp_width(number(4)? as f32, 1.0),
                                line: LineType::from_key(parts.get(5)?)?,
                            },
                        })
                    })();
                    state.annotations.extend(line.map(Annotation::Line));
                }
                "callout" => {
                    let callout = (|| {
                        Some(Callout {
                            at: [number(0)?, number(1)?],
                            offset: [number(2)? as f32, number(3)? as f32],
                            trace: match *parts.get(4)? {
                                "-" => None,
                                name => Some(unescape(name)?.into()),
                            },
                            text: word(5)?,
                        })
                    })();
                    state.annotations.extend(callout.map(Annotation::Callout));
                }
                "style" => {
                    let style = (|| {
                        Some(PlotStyle {
                            text_size: number(0)? as f32,
                            x_ticks: number(1)? as usize,
                            y_ticks: number(2)? as usize,
                            steps: number(3)? as usize,
                            grid: number(4)? != 0.0,
                            background: color(5)?,
                            grid_color: color(6)?,
                            text_color: color(7)?,
                        })
                    })();
                    if let Some(style) = style {
                        state.style = Some(style.normalized());
                    }
                }
                _ => {}
            }
        }
        Some(state)
    }
}

/// The tag a saved line starts with.
const PREF_VERSION: &str = "plot1|";

/// A color as six hex digits, or `-` for none.
fn color_text(color: Option<[u8; 3]>) -> String {
    match color {
        Some(rgb) => hex_text(rgb).trim_start_matches('#').to_string(),
        None => "-".to_string(),
    }
}

/// `text` with every byte that could end a part of the line (a space, a
/// colon, an equals sign, a bar, a percent sign) or that is not plain
/// ASCII written as `%` and two hex digits. A lone `-` means "none" in the
/// line, so it is written out too.
fn escape(text: &str) -> String {
    if text == "-" {
        return "%2D".to_string();
    }
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+' | b',' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The inverse of [`escape`]; `None` for a broken escape or bytes that are
/// not text.
fn unescape(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(b) = rest.next() {
        if b == b'%' {
            let hex = [rest.next()?, rest.next()?];
            let hex = std::str::from_utf8(&hex).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
        } else {
            bytes.push(b);
        }
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> PlotState {
        let mut state = PlotState {
            navigation_locked: true,
            x: AxisState {
                scale: Some(AxisScale::Log),
                span: Some([20.0, 20_000.0]),
            },
            hidden: vec!["Model".into(), "a b:c=d|e%".into()],
            ..PlotState::default()
        };
        state.y.span = Some([-60.5, 3.25]);
        state.set_trace_style(
            &"Measured".into(),
            TraceStyle {
                color: Some([255, 0, 128]),
                width: 2.5,
                line: LineType::Dashed,
                kind: SeriesKind::Steps,
            },
        );
        state.annotations = vec![
            Annotation::vertical(950.0, "-3 dB").dotted().width(2.0),
            Annotation::horizontal(-3.0, "").color([1, 2, 3]),
            Annotation::callout([1000.0, -0.5], "Peak: 1 kHz, \u{2212}0.5 dB").on_trace("Measured"),
            Annotation::callout([1.0, 2.0], "-"),
        ];
        state.style = Some(PlotStyle {
            text_size: 13.0,
            x_ticks: 10,
            y_ticks: 4,
            steps: 5,
            grid: false,
            background: Some([0, 0, 0]),
            grid_color: None,
            text_color: Some([200, 200, 200]),
        });
        state
    }

    #[test]
    fn a_state_reads_back_from_its_line() {
        let state = full();
        let line = state.to_pref();
        assert!(!line.contains('\n'));
        assert_eq!(PlotState::from_pref(&line), Some(state));
        // nothing changed is just the tag
        assert_eq!(PlotState::default().to_pref(), PREF_VERSION);
        assert_eq!(
            PlotState::from_pref(PREF_VERSION),
            Some(PlotState::default())
        );
        // another kind of line is not a plot's
        assert_eq!(PlotState::from_pref("1|scale=1"), None);
        assert_eq!(PlotState::from_pref(""), None);
    }

    #[test]
    fn a_damaged_line_keeps_what_it_can() {
        let line = "plot1|x=log:20:20000 y=lin:9:1 hide=A trace=B:zzzzzz:2:solid:line \
                    line=v:abc:x:-:1:solid line=h:5:ok:-:99:dotted callout=1:2 \
                    style=99:1:500:0:1:-:-:- later=thing";
        let state = PlotState::from_pref(line).expect("the tag is right");
        assert_eq!(state.x.scale, Some(AxisScale::Log));
        assert_eq!(state.x.span, Some([20.0, 20_000.0]));
        // a span that runs backwards is dropped, the scale kept
        assert_eq!(
            state.y,
            AxisState {
                scale: Some(AxisScale::Linear),
                span: None
            }
        );
        assert_eq!(state.hidden, ["A"]);
        assert!(state.traces.is_empty(), "a bad color drops the trace style");
        // one good line of two, its width clamped
        assert_eq!(state.annotations.len(), 1);
        let Annotation::Line(l) = &state.annotations[0] else {
            panic!("a line")
        };
        assert_eq!((l.value, l.style.width), (5.0, LINE_WIDTHS[1]));
        let style = state.style.expect("the style reads");
        assert_eq!(style.text_size, TEXT_SIZES[1]);
        assert_eq!(
            (style.x_ticks, style.y_ticks, style.steps),
            (2, MAX_TICKS, 1)
        );
    }

    #[test]
    fn names_survive_the_line() {
        for text in [
            "",
            "-",
            "a b",
            "50%",
            "x=y:z|w",
            "caf\u{e9} \u{2212}3 dB",
            "a,b/c",
        ] {
            assert_eq!(unescape(&escape(text)).as_deref(), Some(text), "{text:?}");
            assert!(!escape(text).contains([' ', ':', '=', '|']));
        }
        assert_eq!(unescape("%"), None);
        assert_eq!(unescape("%zz"), None);
        assert_eq!(unescape("%FF"), None, "not text");
    }

    #[test]
    fn the_user_parts_change_one_at_a_time() {
        let mut state = PlotState::default();
        let name: SharedString = "A".into();
        state.toggle_hidden(&name);
        assert!(state.is_hidden("A"));
        state.toggle_hidden(&name);
        assert!(!state.is_hidden("A"));

        let wide = TraceStyle {
            width: 100.0,
            ..TraceStyle::default()
        };
        state.set_trace_style(&name, wide);
        assert_eq!(
            state.trace_style("A").map(|s| s.width),
            Some(LINE_WIDTHS[1])
        );
        state.set_trace_style(&name, TraceStyle::default());
        assert_eq!(state.traces.len(), 1, "set again, not added again");
        state.clear_trace_style("A");
        assert_eq!(state.trace_style("A"), None);

        assert!(!state.view_changed());
        state.x.span = Some([1.0, 2.0]);
        state.y.scale = Some(AxisScale::Log);
        assert!(state.view_changed());
        assert_eq!(state.zoom().x, Some([1.0, 2.0]));
        state.reset_view();
        assert_eq!(state, PlotState::default());
    }

    #[test]
    fn a_plot_style_stays_in_range() {
        let s = PlotStyle {
            text_size: f32::NAN,
            x_ticks: 0,
            y_ticks: 1000,
            steps: 0,
            ..PlotStyle::default()
        }
        .normalized();
        assert_eq!(s.text_size, crate::theme::TEXT_CAPTION);
        assert_eq!((s.x_ticks, s.y_ticks, s.steps), (2, MAX_TICKS, 1));
        assert_eq!(PlotStyle::default().normalized(), PlotStyle::default());
    }

    #[test]
    fn annotations_build_in_one_line() {
        let Annotation::Line(l) = Annotation::vertical(3.0, "f0")
            .dashed()
            .width(2.0)
            .color([9, 9, 9])
        else {
            panic!("a line")
        };
        assert!(l.vertical);
        assert_eq!(
            l.style,
            LineStyle {
                color: Some([9, 9, 9]),
                width: 2.0,
                line: LineType::Dashed
            }
        );
        let Annotation::Callout(c) = Annotation::callout([1.0, 2.0], "hi").on_trace("A") else {
            panic!("a callout")
        };
        assert_eq!(c.trace.as_deref(), Some("A"));
        assert_eq!(c.offset, DEFAULT_OFFSET);
        // the line setters leave a callout alone, and the other way round
        assert_eq!(
            Annotation::callout([1.0, 2.0], "hi").dashed().width(3.0),
            Annotation::callout([1.0, 2.0], "hi")
        );
        assert_eq!(
            Annotation::horizontal(1.0, "").on_trace("A"),
            Annotation::horizontal(1.0, "")
        );
    }
}
