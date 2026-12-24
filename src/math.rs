//! LaTeX math: formulas typeset the way KaTeX does, drawn in the text's
//! own color and size.
//!
//! ```no_run
//! use gpui_glass::math::Math;
//! use gpui_kit::*;
//!
//! div()
//!     // on a line of text, as `$..$` is in LaTeX
//!     .child(Math::inline(r"E = mc^2"))
//!     // on a line of its own, centered, as `$$..$$` is
//!     .child(Math::display(r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}"));
//! ```
//!
//! For a formula inside a sentence, use
//! [`RichText`](crate::rich_text::RichText): it wraps words and formulas
//! together on one baseline, and its markup reads `$..$`.
//!
//! # What it reads
//!
//! The math KaTeX does: fractions, roots, sub- and superscripts, sums,
//! integrals and limits, Greek and the usual symbols, accents, matrices,
//! `cases`, `aligned`, stretching brackets (`\left( .. \right)`), the math
//! alphabets (`\mathbb`, `\mathcal`, `\mathbf`, ..), `\text`, `\color` and
//! `\newcommand` within one formula. It is not a TeX system: there are no
//! packages (so no `\SI`, `\dv` or `tikzcd`), no documents, and no
//! `\label` and `\ref`, and a macro defined in one formula is not known
//! in the next. Chemistry (`\ce`) is not built in.
//!
//! A formula that does not parse is shown as it was written, in the
//! danger color, so a typing mistake never takes a view down. To find out
//! beforehand, ask [`Formula::parse`].
//!
//! # How it is drawn
//!
//! [RaTeX](https://crates.io/crates/ratex-layout), KaTeX's parser and
//! layout in Rust, says where every glyph goes. The glyphs are KaTeX's
//! own fonts, drawn as outlines rather than through gpui's text system:
//! gpui refuses a font without an `m`, which is most of the ones the big
//! brackets, the sums and `\mathbb` come from.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::OnceLock;

use gpui_kit::*;
use ratex_layout::{layout, to_display_list, validate_layout, LayoutOptions};
use ratex_types::color::Color;
use ratex_types::display_item::DisplayItem;
use ratex_types::math_style::MathStyle;
use ratex_types::path_command::PathCommand;
use ttf_parser::{Face, OutlineBuilder};

use crate::debug::{Mark, Marked};
use crate::theme::{self, pal};

/// How much larger math is set than the text around it. KaTeX's fonts
/// have small lowercase letters; at this size theirs are as tall as those
/// of the text (the same factor KaTeX uses on a page).
const SCALE: f32 = 1.21;

/// A stroked path's width, in em. RaTeX draws these at 1.5 for 40 units
/// to the em.
const STROKE_EM: f64 = 0.0375;

/// Stands for "the color of the text" in a layout, which wants one before
/// the text's is known. No formula can ask for it: `\color` takes no
/// alpha under zero.
const TEXT_COLOR: Color = Color::new(0.0, 0.0, 0.0, -1.0);

/// Formulas kept typeset between frames. An app that shows more at once
/// typesets some of them again.
const MAX_KEPT: usize = 512;

/// Why a formula could not be typeset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MathError {
    message: String,
    at: Option<usize>,
}

impl MathError {
    /// What was wrong, in a sentence.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Where in the source it was found, in bytes from the start, when
    /// that is known.
    pub fn position(&self) -> Option<usize> {
        self.at
    }
}

impl std::fmt::Display for MathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.at {
            Some(at) => write!(f, "{} (at {at})", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for MathError {}

/// A typeset formula: its size and how to paint it. Cheap to clone.
///
/// [`Math`] and [`RichText`](crate::rich_text::RichText) draw formulas
/// for an app; this is for one that paints its own (a label on a canvas)
/// or wants to know whether a formula reads before it shows it.
///
/// ```
/// use gpui_glass::math::Formula;
///
/// assert!(Formula::parse(r"\frac{1}{2}", true).is_ok());
/// let wrong = Formula::parse(r"\frac{1}{", true).unwrap_err();
/// assert!(!wrong.message().is_empty());
/// ```
#[derive(Clone, Debug)]
pub struct Formula(Rc<Typeset>);

#[derive(Debug)]
struct Typeset {
    source: SharedString,
    display: bool,
    /// Em.
    width: f32,
    ascent: f32,
    descent: f32,
    /// The ink's extent about the baseline's left end, in em: it can
    /// reach past the box (a leaning `f`, a `\smash`).
    ink: Ink,
    layers: Vec<Layer>,
    /// Characters KaTeX's fonts do not have, for the text system.
    foreign: Vec<Foreign>,
    /// The SVG documents of the sizes last drawn.
    drawn: RefCell<Vec<(u64, Rc<Drawing>)>>,
}

/// Shapes of one color, in drawing order.
#[derive(Debug)]
struct Layer {
    /// `None` is the color of the text.
    color: Option<Rgba>,
    /// SVG path data in em, y down from the baseline.
    fills: String,
    strokes: String,
}

#[derive(Debug)]
struct Foreign {
    character: char,
    x: f32,
    y: f32,
    scale: f32,
    color: Option<Rgba>,
}

/// The formula at one size: the box its ink fills about the baseline, in
/// points, and one SVG per layer.
#[derive(Debug)]
struct Drawing {
    bounds: Bounds<Pixels>,
    layers: Vec<(SharedString, Vec<u8>)>,
}

/// A rectangle that grows to hold what is drawn, in em, y down.
#[derive(Clone, Copy, Debug)]
struct Ink {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Ink {
    const NONE: Ink = Ink {
        left: f64::INFINITY,
        top: f64::INFINITY,
        right: f64::NEG_INFINITY,
        bottom: f64::NEG_INFINITY,
    };

    fn add(&mut self, x: f64, y: f64) {
        self.left = self.left.min(x);
        self.top = self.top.min(y);
        self.right = self.right.max(x);
        self.bottom = self.bottom.max(y);
    }
}

impl Formula {
    /// Typeset `source`, LaTeX without its dollar signs. `display` is the
    /// larger form of a formula on its own line, with limits over and
    /// under a sum; without it, the form that fits in a line of text.
    ///
    /// # Errors
    ///
    /// When the source is not math this crate reads: an unknown command, a
    /// missing brace. The error says what and where.
    pub fn parse(source: &str, display: bool) -> Result<Formula, MathError> {
        let nodes = ratex_parser::parse(source).map_err(|e| MathError {
            message: e.message,
            at: e.loc.map(|loc| loc.start),
        })?;
        let options = LayoutOptions {
            style: if display {
                MathStyle::Display
            } else {
                MathStyle::Text
            },
            color: TEXT_COLOR,
            ..LayoutOptions::default()
        };
        let root = layout(&nodes, &options);
        // a short source can ask for a lot of drawing
        validate_layout(&root).map_err(|message| MathError { message, at: None })?;
        let list = to_display_list(&root);
        Ok(Formula(Rc::new(Typeset::new(
            source.to_owned().into(),
            display,
            &list,
        ))))
    }

    /// [`parse`](Self::parse), or the result of the last time this source
    /// was: what an element asks every frame.
    pub(crate) fn kept(source: &SharedString, display: bool) -> Result<Formula, MathError> {
        type Kept = HashMap<(SharedString, bool), Result<Formula, MathError>>;
        thread_local! {
            static KEPT: RefCell<Kept> = RefCell::default();
        }
        let key = (source.clone(), display);
        KEPT.with_borrow_mut(|kept| {
            if let Some(formula) = kept.get(&key) {
                return formula.clone();
            }
            if kept.len() >= MAX_KEPT {
                kept.clear();
            }
            let formula = Formula::parse(source, display);
            kept.insert(key, formula.clone());
            formula
        })
    }

    /// The LaTeX it was made from.
    pub fn source(&self) -> &SharedString {
        &self.0.source
    }

    /// Whether it was set for a line of its own.
    pub fn is_display(&self) -> bool {
        self.0.display
    }

    /// Its width beside text of `font_size`.
    pub fn width(&self, font_size: Pixels) -> Pixels {
        font_size * SCALE * self.0.width
    }

    /// How far it reaches above the baseline beside text of `font_size`.
    pub fn ascent(&self, font_size: Pixels) -> Pixels {
        font_size * SCALE * self.0.ascent
    }

    /// How far it reaches below the baseline beside text of `font_size`.
    pub fn descent(&self, font_size: Pixels) -> Pixels {
        font_size * SCALE * self.0.descent
    }

    /// Paint it with the left end of its baseline at `origin`, beside text
    /// of `font_size`, in `color` (parts under a `\color` keep their own).
    /// Call it while painting, from a `canvas` or an element's `paint`.
    pub fn paint(
        &self,
        origin: Point<Pixels>,
        font_size: Pixels,
        color: impl Into<Hsla>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let color = color.into();
        let em = f32::from(font_size) * SCALE;
        if !em.is_finite() || em <= 0.0 {
            return;
        }
        // whole device pixels, so that the picture is not resampled
        let origin = window.pixel_snap_point(origin);
        if let Some(drawing) = self.0.at(em, window.scale_factor()) {
            let place = drawing.bounds + origin;
            for (layer, (name, svg)) in self.0.layers.iter().zip(&drawing.layers) {
                let color = layer.color.map_or(color, Hsla::from);
                let painted = window.paint_svg(
                    place,
                    name.clone(),
                    Some(svg),
                    TransformationMatrix::unit(),
                    color,
                    cx,
                );
                debug_assert!(painted.is_ok(), "{painted:?}");
            }
        }
        for glyph in &self.0.foreign {
            let size = px(em * glyph.scale);
            let run = TextRun {
                len: glyph.character.len_utf8(),
                font: font(theme::FONT),
                color: glyph.color.map_or(color, Hsla::from),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window
                .text_system()
                .shape_line(glyph.character.into(), size, &[run], None);
            let height = line.ascent + line.descent;
            let at = origin + point(px(em * glyph.x), px(em * glyph.y) - line.ascent);
            // a glyph no font has is left out; the rest still reads
            let _ = line.paint(at, height, TextAlign::Left, None, window, cx);
        }
    }
}

impl Typeset {
    fn new(
        source: SharedString,
        display: bool,
        list: &ratex_types::display_item::DisplayList,
    ) -> Self {
        let mut typeset = Typeset {
            source,
            display,
            width: list.width as f32,
            ascent: list.height as f32,
            descent: list.depth as f32,
            ink: Ink::NONE,
            layers: Vec::new(),
            foreign: Vec::new(),
            drawn: RefCell::default(),
        };
        // the list's origin is the box's top left; ours is the baseline
        let baseline = list.height;
        for item in &list.items {
            typeset.add(item, baseline);
        }
        typeset
    }

    /// The layer to draw `color` in: the last one if it has that color, so
    /// what is drawn later stays on top.
    fn layer(&mut self, color: Color) -> usize {
        let color = own_color(color);
        if self.layers.last().is_none_or(|layer| layer.color != color) {
            self.layers.push(Layer {
                color,
                fills: String::new(),
                strokes: String::new(),
            });
        }
        self.layers.len() - 1
    }

    fn add(&mut self, item: &DisplayItem, baseline: f64) {
        match item {
            DisplayItem::GlyphPath {
                x,
                y,
                scale,
                font,
                char_code,
                color,
            } => {
                let Some(character) = char::from_u32(*char_code) else {
                    return;
                };
                let (x, y) = (*x, *y - baseline);
                let glyph = face(font).and_then(|face| Some((face, face.glyph_index(character)?)));
                let Some((face, glyph)) = glyph else {
                    self.foreign.push(Foreign {
                        character,
                        x: x as f32,
                        y: y as f32,
                        scale: *scale as f32,
                        color: own_color(*color),
                    });
                    return;
                };
                let layer = self.layer(*color);
                let mut pen = Pen {
                    out: &mut self.layers[layer].fills,
                    ink: &mut self.ink,
                    x,
                    y,
                    scale_x: scale / f64::from(face.units_per_em()),
                    scale_y: -scale / f64::from(face.units_per_em()),
                    pad: 0.0,
                };
                // a space has no outline
                let _ = face.outline_glyph(glyph, &mut pen);
            }
            DisplayItem::Line {
                x,
                y,
                width,
                thickness,
                color,
                dashed,
            } => {
                // `y` is the line's middle
                let top = y - baseline - thickness / 2.0;
                let layer = self.layer(*color);
                if *dashed {
                    // a dash and a gap of four thicknesses each, as KaTeX's
                    let dash = (4.0 * thickness).max(0.01);
                    let mut at = 0.0;
                    while at < *width {
                        self.rect(layer, x + at, top, dash.min(width - at), *thickness);
                        at += 2.0 * dash;
                    }
                } else {
                    self.rect(layer, *x, top, *width, *thickness);
                }
            }
            DisplayItem::Rect {
                x,
                y,
                width,
                height,
                color,
            } => {
                let layer = self.layer(*color);
                self.rect(layer, *x, y - baseline, *width, *height);
            }
            DisplayItem::Path {
                x,
                y,
                commands,
                fill,
                color,
            } => {
                let layer = self.layer(*color);
                let layer = &mut self.layers[layer];
                let mut pen = Pen {
                    out: if *fill {
                        &mut layer.fills
                    } else {
                        &mut layer.strokes
                    },
                    ink: &mut self.ink,
                    x: *x,
                    y: y - baseline,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    pad: if *fill { 0.0 } else { STROKE_EM / 2.0 },
                };
                for command in commands {
                    match *command {
                        PathCommand::MoveTo { x, y } => pen.command('M', &[(x, y)]),
                        PathCommand::LineTo { x, y } => pen.command('L', &[(x, y)]),
                        PathCommand::QuadTo { x1, y1, x, y } => {
                            pen.command('Q', &[(x1, y1), (x, y)]);
                        }
                        PathCommand::CubicTo {
                            x1,
                            y1,
                            x2,
                            y2,
                            x,
                            y,
                        } => pen.command('C', &[(x1, y1), (x2, y2), (x, y)]),
                        PathCommand::Close => pen.command('Z', &[]),
                    }
                }
            }
        }
    }

    fn rect(&mut self, layer: usize, x: f64, y: f64, width: f64, height: f64) {
        let mut pen = Pen {
            out: &mut self.layers[layer].fills,
            ink: &mut self.ink,
            x,
            y,
            scale_x: 1.0,
            scale_y: 1.0,
            pad: 0.0,
        };
        pen.command('M', &[(0.0, 0.0)]);
        pen.command('L', &[(width, 0.0)]);
        pen.command('L', &[(width, height)]);
        pen.command('L', &[(0.0, height)]);
        pen.command('Z', &[]);
    }

    /// The SVGs at `em` points to the em on a display of `scale` pixels to
    /// the point, or nothing when there is nothing to draw.
    fn at(&self, em: f32, scale: f32) -> Option<Rc<Drawing>> {
        const SIZES: usize = 4;
        if self.layers.is_empty() || !self.ink.left.is_finite() {
            return None;
        }
        let key = u64::from(em.to_bits()) << 32 | u64::from(scale.to_bits());
        let mut drawn = self.drawn.borrow_mut();
        if let Some((_, drawing)) = drawn.iter().find(|(k, _)| *k == key) {
            return Some(drawing.clone());
        }
        // out to whole device pixels, and one more for the soft edge
        let (em64, scale64) = (f64::from(em), f64::from(scale));
        let out = |v: f64| (v * em64 * scale64).floor() - 1.0;
        let (left, top) = (out(self.ink.left), out(self.ink.top));
        let (right, bottom) = (-out(-self.ink.right), -out(-self.ink.bottom));
        let (width, height) = (right - left, bottom - top);
        let layers = self
            .layers
            .iter()
            .enumerate()
            .map(|(i, layer)| {
                let mut svg = String::with_capacity(layer.fills.len() + layer.strokes.len() + 320);
                // writing to a string does not fail
                let _ = write!(
                    svg,
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><g transform="translate({} {}) scale({})">"#,
                    -left,
                    -top,
                    em64 * scale64,
                );
                if !layer.fills.is_empty() {
                    let _ = write!(svg, r##"<path fill="#fff" d="{}"/>"##, layer.fills);
                }
                if !layer.strokes.is_empty() {
                    let _ = write!(
                        svg,
                        r##"<path fill="none" stroke="#fff" stroke-width="{STROKE_EM}" d="{}"/>"##,
                        layer.strokes
                    );
                }
                svg.push_str("</g></svg>");
                // gpui keeps the picture under this name and its size
                let name = format!(
                    "gpui-glass-math/{}/{i}/{key:x}/{}",
                    if self.display { "display" } else { "inline" },
                    self.source
                );
                (SharedString::from(name), svg.into_bytes())
            })
            .collect();
        let points = |v: f64| px((v / scale64) as f32);
        let drawing = Rc::new(Drawing {
            bounds: Bounds::new(
                point(points(left), points(top)),
                size(points(width), points(height)),
            ),
            layers,
        });
        if drawn.len() >= SIZES {
            drawn.remove(0);
        }
        drawn.push((key, drawing.clone()));
        Some(drawing)
    }
}

/// The color to draw in, or `None` for the text's.
fn own_color(color: Color) -> Option<Rgba> {
    (color != TEXT_COLOR).then_some(Rgba {
        r: color.r,
        g: color.g,
        b: color.b,
        a: color.a,
    })
}

/// Writes outlines as SVG path data and keeps track of their extent.
struct Pen<'a> {
    out: &'a mut String,
    ink: &'a mut Ink,
    x: f64,
    y: f64,
    scale_x: f64,
    scale_y: f64,
    /// Room around each point for a stroke's width.
    pad: f64,
}

impl Pen<'_> {
    fn command(&mut self, letter: char, points: &[(f64, f64)]) {
        self.out.push(letter);
        for (i, (x, y)) in points.iter().enumerate() {
            let x = self.x + x * self.scale_x;
            let y = self.y + y * self.scale_y;
            // a curve stays inside the hull of its control points
            self.ink.add(x - self.pad, y - self.pad);
            self.ink.add(x + self.pad, y + self.pad);
            if i > 0 {
                self.out.push(' ');
            }
            let _ = write!(self.out, "{x:.4} {y:.4}");
        }
    }
}

impl OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.command('M', &[(x.into(), y.into())]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.command('L', &[(x.into(), y.into())]);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.command('Q', &[(x1.into(), y1.into()), (x.into(), y.into())]);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.command(
            'C',
            &[
                (x1.into(), y1.into()),
                (x2.into(), y2.into()),
                (x.into(), y.into()),
            ],
        );
    }

    fn close(&mut self) {
        self.command('Z', &[]);
    }
}

/// The faces of KaTeX's fonts, by the names a layout calls them.
const FACES: [&str; 20] = [
    "AMS-Regular",
    "Caligraphic-Bold",
    "Caligraphic-Regular",
    "Fraktur-Bold",
    "Fraktur-Regular",
    "Main-Bold",
    "Main-BoldItalic",
    "Main-Italic",
    "Main-Regular",
    "Math-BoldItalic",
    "Math-Italic",
    "SansSerif-Bold",
    "SansSerif-Italic",
    "SansSerif-Regular",
    "Script-Regular",
    "Size1-Regular",
    "Size2-Regular",
    "Size3-Regular",
    "Size4-Regular",
    "Typewriter-Regular",
];

/// One of KaTeX's faces, read the first time any is asked for.
fn face(name: &str) -> Option<&'static Face<'static>> {
    static READ: OnceLock<HashMap<&'static str, Face<'static>>> = OnceLock::new();
    READ.get_or_init(|| {
        FACES
            .into_iter()
            .filter_map(|name| {
                let bytes = ratex_katex_fonts::ttf_bytes(&format!("KaTeX_{name}.ttf"))?;
                let Cow::Borrowed(bytes) = bytes else {
                    return None;
                };
                Some((name, Face::parse(bytes, 0).ok()?))
            })
            .collect()
    })
    .get(name)
}

/// A formula as an element. It takes the size and the color of the text
/// around it: `div().text_size(..).text_color(..).child(Math::inline(..))`.
#[derive(IntoElement, Clone, Debug)]
pub struct Math {
    source: SharedString,
    display: bool,
}

impl Math {
    /// A formula in the form that fits in a line of text, as wide as it
    /// needs. `source` is LaTeX without its dollar signs.
    pub fn inline(source: impl Into<SharedString>) -> Self {
        Math {
            source: source.into(),
            display: false,
        }
    }

    /// A formula on a line of its own, centered in the width it is given.
    /// One wider than that is drawn smaller, to fit.
    pub fn display(source: impl Into<SharedString>) -> Self {
        Math {
            source: source.into(),
            display: true,
        }
    }
}

impl RenderOnce for Math {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let display = self.display;
        let mark = Mark::new(Role::Math, self.source.clone());
        let row = div().mark(mark);
        let row = if display {
            row.w_full()
        } else {
            row.flex().flex_none()
        };
        row.child(match Formula::kept(&self.source, display) {
            Ok(formula) => FormulaElement { formula }.into_any_element(),
            Err(_) => unread(self.source, cx).into_any_element(),
        })
    }
}

/// A formula that does not parse: its source, in the danger color.
fn unread(source: SharedString, cx: &App) -> Div {
    div()
        .font_family(theme::FONT_MONO)
        .text_color(pal(cx).danger)
        .child(source)
}

/// The formula itself, scaled down to the width it is given.
struct FormulaElement {
    formula: Formula,
}

/// How much smaller than its own size a formula `natural` wide is drawn
/// in `room`.
pub(crate) fn fit(natural: Pixels, room: Pixels) -> f32 {
    if natural > room && natural > px(0.0) {
        (room / natural).max(0.0)
    } else {
        1.0
    }
}

impl Element for FormulaElement {
    /// The size of the text the formula stands in.
    type RequestLayoutState = Pixels;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, Pixels) {
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let formula = self.formula.clone();
        let mut style = Style::default();
        if formula.is_display() {
            // all of the line; the formula is centered in it
            style.size.width = relative(1.0).into();
        }
        let id = window.request_measured_layout(style, move |known, room, _, _| {
            // up to a whole point: a box a hair too narrow would shrink it
            let width = formula.width(font_size).ceil();
            let room = known.width.or(match room.width {
                AvailableSpace::Definite(room) if formula.is_display() => Some(room),
                _ => None,
            });
            let scale = room.map_or(1.0, |room| fit(width, room));
            let height = formula.ascent(font_size) + formula.descent(font_size);
            size(width * scale, (height * scale).ceil())
        });
        (id, font_size)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Pixels,
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        font_size: &mut Pixels,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let natural = self.formula.width(*font_size).ceil();
        let scale = fit(natural, bounds.size.width);
        let font_size = *font_size * scale;
        let spare = (bounds.size.width - natural * scale).max(px(0.0));
        let baseline = bounds.origin + point(spare / 2.0, self.formula.ascent(font_size));
        let color = window.text_style().color;
        self.formula.paint(baseline, font_size, color, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    fn formula(source: &str, display: bool) -> Formula {
        Formula::parse(source, display).unwrap_or_else(|e| panic!("{source}: {e}"))
    }

    #[test]
    fn every_face_a_layout_can_name_is_read() {
        for name in FACES {
            let face = face(name).unwrap_or_else(|| panic!("no face {name}"));
            assert_eq!(face.units_per_em(), 1000, "{name}");
        }
        assert!(face("CJK-Fallback").is_none());
    }

    #[test]
    fn the_usual_math_is_read_and_has_ink() {
        for source in [
            r"E = mc^2",
            r"x_i^{n+1}",
            r"\frac{a+b}{c}",
            r"\sqrt{x^2 + y^2}",
            r"\sqrt[3]{x}",
            r"\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6}",
            r"\int_0^\infty e^{-x^2}\,dx",
            r"\oint_C \vec{F}\cdot d\vec{r}",
            r"\lim_{x \to 0} \frac{\sin x}{x}",
            r"\alpha\beta\gamma\Delta\Omega \leq \geq \neq \approx \in \forall",
            r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
            r"\begin{cases} x & x > 0 \\ -x & \text{otherwise} \end{cases}",
            r"\begin{aligned} a &= b \\ &= c \end{aligned}",
            r"\left( \frac{a}{b} \right)^2",
            r"\mathbb{R}, \mathcal{L}, \mathbf{x}, \mathfrak{g}, \mathrm{d}x",
            r"\hat{x} \bar{y} \dot{z} \overline{AB} \underbrace{a+b}_{n}",
            r"\binom{n}{k}",
            r"\nabla \times \mathbf{E} = -\frac{\partial \mathbf{B}}{\partial t}",
            r"\color{red}{x} + y",
            r"\boxed{x = 1}",
            r"\newcommand{\half}{\frac{1}{2}} \half + \half",
        ] {
            for display in [false, true] {
                let f = formula(source, display);
                let t = &f.0;
                assert!(t.width > 0.0 && t.ascent > 0.0, "{source}");
                assert!(!t.layers.is_empty(), "{source} draws nothing");
                assert!(t.foreign.is_empty(), "{source}: {:?}", t.foreign);
                assert!(t.ink.right > t.ink.left && t.ink.bottom > t.ink.top);
            }
        }
    }

    #[test]
    fn a_mistake_says_what_and_where() {
        let e = Formula::parse(r"a + \nosuchthing", false).unwrap_err();
        assert!(e.message().contains("nosuchthing"), "{e}");
        assert_eq!(e.position(), Some(4));
        assert!(Formula::parse(r"\frac{1}{", false).is_err());
        assert!(Formula::parse(r"\left( x", false).is_err());
        // nothing to typeset is nothing to draw, not a mistake
        let empty = formula("", false);
        assert_eq!(empty.width(px(16.0)), px(0.0));
        assert!(empty.0.at(16.0, 1.0).is_none());
    }

    #[test]
    fn a_line_of_its_own_gives_a_sum_more_room() {
        let source = r"\sum_{i=0}^{n} i";
        let (inline, display) = (formula(source, false), formula(source, true));
        let tall = |f: &Formula| f.ascent(px(16.0)) + f.descent(px(16.0));
        assert!(tall(&display) > tall(&inline) * 1.5);
        assert!(display.is_display() && !inline.is_display());
        assert_eq!(display.source().as_ref(), source);
    }

    #[test]
    fn sizes_follow_the_text() {
        let f = formula(r"x^2", false);
        let (one, two) = (f.width(px(13.0)), f.width(px(26.0)));
        assert!((two / one - 2.0).abs() < 1e-4);
        // an x is as tall as the text's: 0.431 em of KaTeX's, enlarged
        let x = formula("x", false).ascent(px(10.0));
        assert!((f32::from(x) - 4.31 * SCALE).abs() < 0.1, "{x:?}");
    }

    #[test]
    fn a_color_is_the_formulas_own_and_the_rest_is_the_texts() {
        let f = formula(r"a \textcolor{#ff0000}{b} c", false);
        let colors: Vec<_> = f.0.layers.iter().map(|layer| layer.color).collect();
        let red = Rgba {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        assert_eq!(colors, [None, Some(red), None]);
        // a background is drawn before what stands on it
        let f = formula(r"\colorbox{#ff0000}{$b$}", false);
        assert_eq!(f.0.layers[0].color, Some(red));
        assert_eq!(f.0.layers.last().unwrap().color, None);
    }

    #[test]
    fn a_picture_holds_all_the_ink_in_whole_pixels() {
        let f = formula(r"\int f(x)\,dx", true);
        for scale in [1.0_f32, 1.25, 2.0] {
            let drawing = f.0.at(17.0, scale).unwrap();
            let b = drawing.bounds;
            for v in [b.left(), b.top(), b.size.width, b.size.height] {
                let device = f32::from(v) * scale;
                assert!((device - device.round()).abs() < 1e-3, "{v:?} at {scale}");
            }
            let ink = f.0.ink;
            assert!(f32::from(b.left()) < ink.left as f32 * 17.0);
            assert!(f32::from(b.right()) > ink.right as f32 * 17.0);
            assert!(f32::from(b.top()) < ink.top as f32 * 17.0);
            assert!(f32::from(b.bottom()) > ink.bottom as f32 * 17.0);
        }
        // a size drawn before is not drawn again, and few are kept
        let first = f.0.at(17.0, 2.0).unwrap();
        assert!(Rc::ptr_eq(&first, &f.0.at(17.0, 2.0).unwrap()));
        for em in 1..20 {
            f.0.at(em as f32, 1.0);
        }
        assert!(f.0.drawn.borrow().len() <= 4);
    }

    #[test]
    fn letters_the_math_fonts_lack_are_left_to_the_text_system() {
        let f = formula(r"\text{温度} = T", false);
        let foreign: String = f.0.foreign.iter().map(|g| g.character).collect();
        assert_eq!(foreign, "温度");
    }

    #[test]
    fn a_formula_too_wide_is_made_to_fit() {
        assert_eq!(fit(px(100.0), px(200.0)), 1.0);
        assert_eq!(fit(px(100.0), px(50.0)), 0.5);
        assert_eq!(fit(px(0.0), px(0.0)), 1.0);
    }

    #[test]
    fn a_source_is_typeset_once() {
        let source = SharedString::from(r"\frac{p}{q}");
        let (a, b) = (
            Formula::kept(&source, false).unwrap(),
            Formula::kept(&source, false).unwrap(),
        );
        assert!(Rc::ptr_eq(&a.0, &b.0));
        let display = Formula::kept(&source, true).unwrap();
        assert!(!Rc::ptr_eq(&a.0, &display.0));
    }
}
