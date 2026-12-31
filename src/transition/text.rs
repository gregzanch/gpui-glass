//! Text that bends with the drop it is in.
//!
//! gpui draws text as pictures of whole letters, which it can place but not
//! bend, and gives an app no shaders. So while a change is under way
//! [`LiquidText`] leaves its drawing to the transition, which has two ways:
//! place each picture where the water carries it, or take the outlines of
//! the letters, move their points and fill them all as one path. At rest it
//! is gpui's own text.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::*;
use ttf_parser::{name_id, Face, OutlineBuilder};

use super::fluid::Rect;
use super::placed;
use super::plan::smooth;
use super::shell::{beside, part_now};
use super::style::MorphText;
use super::water::{Shift, Water};

/// A block of text that a [`ViewTransition`](super::ViewTransition) can
/// bend while the part it is in turns into another: it is pressed into the
/// moving shape, seen through its curved edge, and crossed by a ring of
/// waves. [`MorphStyle::text`](super::MorphStyle::text) says how, and
/// [`MorphStyle::classic`](super::MorphStyle::classic) lets it fade like
/// everything else.
///
/// It takes its font, size and color from the elements around it and wraps
/// to its width, as a string does. At rest it is drawn exactly as one.
///
/// ```no_run
/// use gpui_glass::prelude::*;
///
/// fn page(tab: usize, cx: &App) -> impl IntoElement {
///     let words = ["What the first tab says.", "And what the other one does."];
///     let (part, fill) = (["first", "second"][tab], pal(cx).chip);
///     div()
///         .p(px(14.0))
///         .rounded(px(12.0))
///         .bg(fill)
///         .morph_box()
///         .child(LiquidText::new(words[tab]))
///         .morph_part(part)
/// }
///
/// # fn body(tab: usize) -> impl IntoElement {
/// ViewTransition::new("body", tab)
///     .morph(["first"], ["second"])
///     .morph_style(MorphStyle::rain())
///     .view(|tab, _, cx| page(tab, cx))
/// # }
/// ```
///
/// It bends only inside a [`morph_part`](super::MorphPart::morph_part) that
/// is on its way. Underlines and backgrounds of highlights are left out
/// while it moves, and so is the line clamp of the elements around it.
pub struct LiquidText {
    text: SharedString,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    /// gpui's own text, for the layout and to draw it at rest.
    still: Option<StyledText>,
}

impl LiquidText {
    /// `text` in the style of the elements around it.
    pub fn new(text: impl Into<SharedString>) -> Self {
        LiquidText {
            text: text.into(),
            highlights: Vec::new(),
            still: None,
        }
    }

    /// Give ranges of the text, in bytes, a style of their own. They are in
    /// order and do not overlap. One that is not on the text is left out.
    pub fn highlights(
        mut self,
        highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
    ) -> Self {
        let mut end = 0;
        self.highlights = highlights
            .into_iter()
            .filter(|(range, _)| {
                let fits = range.start >= end
                    && range.start < range.end
                    && self.text.get(range.clone()).is_some();
                if fits {
                    end = range.end;
                }
                fits
            })
            .collect();
        self
    }

    /// The runs of the text in `style`.
    fn runs(&self, style: &TextStyle) -> Vec<TextRun> {
        let mut runs = Vec::with_capacity(self.highlights.len() * 2 + 1);
        let mut at = 0;
        for (range, highlight) in &self.highlights {
            if at < range.start {
                runs.push(style.to_run(range.start - at));
            }
            runs.push(style.clone().highlight(*highlight).to_run(range.len()));
            at = range.end;
        }
        if at < self.text.len() {
            runs.push(style.to_run(self.text.len() - at));
        }
        runs
    }
}

impl Element for LiquidText {
    type RequestLayoutState = <StyledText as Element>::RequestLayoutState;
    /// Whether the transition draws it.
    type PrepaintState = bool;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let highlights = self.highlights.clone();
        let still = StyledText::new(self.text.clone()).with_highlights(highlights);
        self.still
            .insert(still)
            .request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        if let Some(still) = &mut self.still {
            still.prepaint(id, inspector, bounds, state, window, cx);
        }
        let Some((part, water)) = part_now().and_then(|part| {
            let water = part.water()?;
            Some((part, water))
        }) else {
            return false;
        };
        let place = beside(bounds, part.shift.get());
        let letters = letters(self, place, window);
        part.view.texts.borrow_mut().push(Seen {
            part: part.name().clone(),
            text: self.text.clone(),
            water,
            letters,
            place,
        });
        true
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        taken: &mut bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(still) = self.still.as_mut().filter(|_| !*taken) {
            still.paint(id, inspector, bounds, state, &mut (), window, cx);
        }
    }
}

/// One letter of a block of text, where it rests.
#[derive(Clone, Copy, Debug)]
struct Letter {
    font: FontId,
    glyph: GlyphId,
    size: f32,
    /// Its origin on the baseline, beside the transition's corner.
    x: f32,
    y: f32,
    color: Hsla,
    emoji: bool,
}

impl Letter {
    /// About the middle of what is seen of it.
    fn middle(&self) -> [f32; 2] {
        [self.x + self.size * 0.27, self.y - self.size * 0.27]
    }
}

/// A block of text that the transition draws.
pub(super) struct Seen {
    pub part: ElementId,
    pub text: SharedString,
    pub water: Water,
    letters: Vec<Letter>,
    place: Rect,
}

/// Where gpui puts the letters of `text`, laid out in `place`.
fn letters(text: &LiquidText, place: Rect, window: &mut Window) -> Vec<Letter> {
    let style = window.text_style();
    let rem = window.rem_size();
    let size = style.font_size.to_pixels(rem);
    let line_height = window.pixel_snap(style.line_height.to_pixels(size.into(), rem));
    let runs = text.runs(&style);
    let wrap = (style.white_space == WhiteSpace::Normal).then_some(px(place.w));
    let shaped = window
        .text_system()
        .shape_text(text.text.clone(), size, &runs, wrap, None);
    let Ok(lines) = shaped else {
        return Vec::new();
    };
    let height = f32::from(line_height);
    let (mut out, mut top, mut start) = (Vec::with_capacity(text.text.len()), place.y, 0);
    for line in &lines {
        let layout = &line.unwrapped_layout;
        let (ascent, descent) = (f32::from(layout.ascent), f32::from(layout.descent));
        let mut wraps = line.wrap_boundaries.iter().peekable();
        // where the line that begins `from` points into the text starts
        let begins = |from: f32, next: Option<&&WrapBoundary>| {
            let end = next
                .and_then(|w| layout.runs.get(w.run_ix)?.glyphs.get(w.glyph_ix))
                .map_or(layout.width, |glyph| glyph.position.x);
            let free = place.w - (f32::from(end) - from);
            place.x
                + match style.text_align {
                    TextAlign::Left => 0.0,
                    TextAlign::Center => free * 0.5,
                    TextAlign::Right => free,
                }
        };
        let (mut from, mut left) = (0.0, begins(0.0, wraps.peek()));
        for (run_ix, run) in layout.runs.iter().enumerate() {
            for (glyph_ix, glyph) in run.glyphs.iter().enumerate() {
                let x = f32::from(glyph.position.x);
                if wraps.peek() == Some(&&WrapBoundary { run_ix, glyph_ix }) {
                    wraps.next();
                    (from, left) = (x, begins(x, wraps.peek()));
                    top += height;
                }
                out.push(Letter {
                    font: run.font_id,
                    glyph: glyph.id,
                    size: f32::from(layout.font_size),
                    x: left + x - from,
                    y: top
                        + (height - ascent - descent) * 0.5
                        + ascent
                        + f32::from(glyph.position.y),
                    color: color_at(&runs, start + glyph.index),
                    emoji: glyph.is_emoji,
                });
            }
        }
        top += height;
        // the line break is one byte of the text
        start += line.text.len() + 1;
    }
    out
}

/// The color of the run that byte `at` is in.
fn color_at(runs: &[TextRun], at: usize) -> Hsla {
    let mut end = 0;
    let run = runs.iter().find(|run| {
        end += run.len;
        at < end
    });
    run.or(runs.last())
        .map_or_else(Hsla::default, |run| run.color)
}

/// A step of a letter's outline, in shares of the text's size, down the
/// page.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Move([f32; 2]),
    Line([f32; 2]),
    Quad([f32; 2], [f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

/// Gathers a letter's outline.
struct Pen {
    steps: Vec<Step>,
    /// One over the units the font is drawn in.
    unit: f32,
    at: [f32; 2],
}

/// The longest straight line that is bent as one, as a share of the text's
/// size. A stem has to be able to curve.
const STRAIGHT: f32 = 0.25;

impl Pen {
    fn point(&self, x: f32, y: f32) -> [f32; 2] {
        [x * self.unit, -y * self.unit]
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = self.point(x, y);
        self.steps.push(Step::Move(self.at));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (from, to) = (self.at, self.point(x, y));
        let parts = ((to[0] - from[0]).hypot(to[1] - from[1]) / STRAIGHT)
            .ceil()
            .clamp(1.0, 8.0) as usize;
        for i in 1..=parts {
            let t = i as f32 / parts as f32;
            let at = [0, 1].map(|k| from[k] + (to[k] - from[k]) * t);
            self.steps.push(Step::Line(at));
        }
        self.at = to;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.at = self.point(x, y);
        self.steps.push(Step::Quad(self.point(x1, y1), self.at));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.at = self.point(x, y);
        let (a, b) = (self.point(x1, y1), self.point(x2, y2));
        self.steps.push(Step::Cubic(a, b, self.at));
    }

    fn close(&mut self) {
        self.steps.push(Step::Close);
    }
}

/// A font file whose outlines can be bent.
struct Source {
    bytes: Cow<'static, [u8]>,
    family: String,
    weight: f32,
    italic: bool,
}

impl Source {
    fn read(bytes: Cow<'static, [u8]>) -> Option<Source> {
        let face = Face::parse(&bytes, 0).ok()?;
        let named = |id: u16| {
            let names = face.names().into_iter();
            names
                .filter(|name| name.name_id == id)
                .find_map(|name| name.to_string())
        };
        let family = named(name_id::TYPOGRAPHIC_FAMILY).or_else(|| named(name_id::FAMILY))?;
        let (weight, italic) = (f32::from(face.weight().to_number()), face.is_italic());
        Some(Source {
            family,
            weight,
            italic,
            bytes,
        })
    }

    /// Whether this is the file gpui draws `id` from: letters go by their
    /// number in the file, and another version of a font may count them
    /// differently.
    fn draws(&self, id: FontId, text: &WindowTextSystem) -> bool {
        const SIZE: f32 = 1000.0;
        let Ok(face) = Face::parse(&self.bytes, 0) else {
            return false;
        };
        ['a', 'g', 'M', '1', '.'].into_iter().all(|c| {
            let own = face
                .glyph_index(c)
                .and_then(|glyph| face.glyph_hor_advance(glyph))
                .map(|w| f32::from(w) / f32::from(face.units_per_em()) * SIZE);
            let gpui = text.advance(id, px(SIZE), c).ok();
            match (own, gpui) {
                (Some(own), Some(gpui)) => (own - f32::from(gpui.width)).abs() < 2.0,
                (None, _) => true,
                _ => false,
            }
        })
    }
}

/// The outlines read so far.
#[derive(Default)]
struct Outlines {
    sources: Vec<Rc<Source>>,
    /// The file of each font of gpui's, once it was looked for.
    fonts: HashMap<FontId, Option<Rc<Source>>>,
    letters: HashMap<(FontId, GlyphId), Option<Rc<[Step]>>>,
}

impl Outlines {
    fn letter(&mut self, letter: &Letter, text: &WindowTextSystem) -> Option<Rc<[Step]>> {
        if letter.emoji {
            return None;
        }
        let key = (letter.font, letter.glyph);
        if let Some(known) = self.letters.get(&key) {
            return known.clone();
        }
        let steps = self.font(letter.font, text).and_then(|source| {
            let face = Face::parse(&source.bytes, 0).ok()?;
            let glyph = ttf_parser::GlyphId(u16::try_from(letter.glyph.0).ok()?);
            let mut pen = Pen {
                steps: Vec::new(),
                unit: 1.0 / f32::from(face.units_per_em()),
                at: [0.0; 2],
            };
            // a space has none
            let _ = face.outline_glyph(glyph, &mut pen);
            Some(Rc::from(pen.steps))
        });
        self.letters.insert(key, steps.clone());
        steps
    }

    fn font(&mut self, id: FontId, text: &WindowTextSystem) -> Option<Rc<Source>> {
        if let Some(known) = self.fonts.get(&id) {
            return known.clone();
        }
        let found = text.get_font_for_id(id).and_then(|font| {
            let italic = font.style != FontStyle::Normal;
            let same = self.sources.iter();
            let mut same: Vec<_> = same
                .filter(|s| s.family == *font.family && s.italic == italic)
                .collect();
            // the weight asked for is not always the one gpui draws: the
            // system may take another file of the family. The widths say
            // which it is, and the nearest weight is looked at first
            same.sort_by(|a, b| {
                let off = |s: &Source| (s.weight - font.weight.0).abs();
                off(a).total_cmp(&off(b))
            });
            same.into_iter().find(|s| s.draws(id, text)).cloned()
        });
        self.fonts.insert(id, found.clone());
        found
    }
}

thread_local! {
    // gpui draws on one thread
    static OUTLINES: RefCell<Outlines> = RefCell::new(Outlines {
        sources: crate::theme::face_files()
            .filter_map(|bytes| Source::read(Cow::Borrowed(bytes)))
            .map(Rc::new)
            .collect(),
        ..Outlines::default()
    });
}

/// Let [`MorphText::Lens`] and [`MorphText::Wave`] bend text in a font of
/// the app's own. gpui does not hand out the outlines of its fonts, so give
/// it the font file here as well as to `TextSystem::add_fonts`: one file
/// for each weight and slant, not a variable font. The fonts of this crate
/// are there already. Letters of any other font drift whole.
///
/// Call it on the main thread, before the text is first drawn or at any
/// time after.
///
/// # Returns
///
/// Whether the file is a font it can read.
pub fn add_text_outlines(font: impl Into<Cow<'static, [u8]>>) -> bool {
    let Some(source) = Source::read(font.into()) else {
        return false;
    };
    OUTLINES.with_borrow_mut(|outlines| {
        outlines.sources.push(Rc::new(source));
        // a font that had no file may have one now
        outlines.fonts.clear();
        outlines.letters.clear();
    });
    true
}

/// How many shades there are between hidden and shown: letters of one shade
/// are filled as one path.
const SHADES: f32 = 12.0;

/// Letters of one color, to be filled together.
struct Ink {
    color: Hsla,
    path: PathBuilder,
}

/// The path to add letters of `color` to.
fn ink(inks: &mut Vec<Ink>, color: Hsla) -> &mut PathBuilder {
    let at = inks.iter().position(|ink| ink.color == color);
    let at = at.unwrap_or_else(|| {
        // parts of a letter may lie over each other
        let options = FillOptions {
            fill_rule: FillRule::NonZero,
        };
        inks.push(Ink {
            color,
            path: PathBuilder::fill().with_style(PathStyle::Fill(options)),
        });
        inks.len() - 1
    });
    &mut inks[at].path
}

/// Add a letter to `path`, each point of its outline moved by `to`.
fn trace(path: &mut PathBuilder, steps: &[Step], to: impl Fn([f32; 2]) -> Point<Pixels>) {
    for step in steps {
        match *step {
            Step::Move(p) => path.move_to(to(p)),
            Step::Line(p) => path.line_to(to(p)),
            Step::Quad(a, p) => path.curve_to(to(p), to(a)),
            Step::Cubic(a, b, p) => path.cubic_bezier_to(to(p), to(a), to(b)),
            Step::Close => path.close(),
        }
    }
}

/// How the text of a view is shown at a point of the change.
#[derive(Clone, Copy)]
pub(super) struct Showing {
    /// How much of the view is there.
    pub alpha: f32,
    /// How much of its bending text is, which fades for longer.
    pub words: f32,
    /// Whether the ring uncovers this view and does not cover it.
    pub second: bool,
    /// Whether the other view has the same words in the same part: they
    /// only move.
    pub stays: bool,
}

/// What was drawn, for the tests: gpui does not say what paths and glyphs
/// a frame holds.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Drawn {
    pub blocks: usize,
}

#[cfg(test)]
thread_local! {
    pub(super) static DRAWN: std::cell::Cell<Drawn> = std::cell::Cell::default();
}

/// Draw `seen`, with the transition's corner at `origin`.
pub(super) fn paint(seen: &Seen, show: Showing, origin: Point<Pixels>, window: &mut Window) {
    #[cfg(test)]
    DRAWN.set(Drawn {
        blocks: DRAWN.get().blocks + 1,
    });
    let water = &seen.water;
    // a little more than the block, for what hangs out of the line
    let bent = water.over(seen.place.grown(4.0));
    let whole = water.style.text == MorphText::Drift;
    // the two ways differ by a hair in weight: go gently from one to the
    // other near the ends
    let ends = smooth(0.0, 0.06, water.t) * (1.0 - smooth(0.94, 1.0, water.t));
    let mut alpha = match (show.stays, water.crowded) {
        (true, _) => 1.0,
        // blocks that run together would lie over each other, and the one
        // they become over the gap between them
        (_, true) => show.alpha,
        _ => show.words,
    };
    if whole && !show.stays {
        // letters that keep their size run into each other when pressed
        alpha *= smooth(0.5, 0.9, water.pressed());
    }
    let shade = |letter: &Letter, shift: Shift| {
        if show.stays {
            return alpha;
        }
        let [x, y] = letter.middle();
        let at = [x + shift.all[0], y + shift.all[1]];
        let shown = match (water.sweeps(), water.crowded) {
            (false, _) => alpha,
            (true, false) => water.shown(at, show.second),
            (true, true) => water.shown(at, show.second).min(alpha),
        };
        let legible = water.legible(at);
        if legible == 1.0 && !water.sweeps() {
            return shown;
        }
        (shown * legible * SHADES).round() / SHADES
    };
    let apart = water.style.dispersion * 0.4;
    let colored = !whole && apart * bent.most_bent() > 0.2;

    let text = window.text_system().clone();
    let mut pictures: Vec<(Letter, Shift, f32)> = Vec::new();
    let mut inks: Vec<Ink> = Vec::new();
    let mut fringes: [Vec<Ink>; 2] = Default::default();
    OUTLINES.with_borrow_mut(|outlines| {
        for letter in &seen.letters {
            let shift = bent.at(letter.middle());
            let shown = shade(letter, shift);
            if shown <= 0.004 {
                continue;
            }
            let steps = if whole {
                None
            } else {
                outlines.letter(letter, &text)
            };
            let Some(steps) = steps else {
                pictures.push((*letter, shift, shown));
                continue;
            };
            if ends < 1.0 {
                pictures.push((*letter, shift, shown * (1.0 - ends)));
            }
            let seen_at = |by: f32| {
                let bent = &bent;
                move |[x, y]: [f32; 2]| {
                    let p = [letter.x + x * letter.size, letter.y + y * letter.size];
                    let Shift { all, bent } = bent.at(p);
                    origin
                        + point(
                            px(p[0] + all[0] + bent[0] * by),
                            px(p[1] + all[1] + bent[1] * by),
                        )
                }
            };
            let color = letter.color.opacity(shown * ends);
            trace(ink(&mut inks, color), &steps, seen_at(0.0));
            if colored {
                for (inks, (hue, by)) in fringes.iter_mut().zip(FRINGES) {
                    let color = Hsla {
                        h: hue,
                        s: 0.95,
                        l: letter.color.l.clamp(0.45, 0.62),
                        a: color.a * 0.7,
                    };
                    trace(ink(inks, color), &steps, seen_at(by * apart));
                }
            }
        }
    });
    let edge = placed(water.now.grown(6.0), origin);
    window.with_content_mask(Some(ContentMask { bounds: edge }), |window| {
        let [red, blue] = fringes;
        for inks in [red, blue, inks] {
            window.paint_layer(|window| {
                for Ink { color, path } in inks {
                    if let Ok(path) = path.build() {
                        window.paint_path(path, color);
                    }
                }
            });
        }
        window.paint_layer(|window| {
            for (letter, shift, shown) in pictures {
                let at = origin + point(px(letter.x + shift.all[0]), px(letter.y + shift.all[1]));
                let size = px(letter.size);
                // a letter that cannot be drawn is missing at rest too
                let _ = if letter.emoji {
                    window.paint_emoji(at, letter.font, letter.glyph, size)
                } else {
                    let color = letter.color.opacity(shown);
                    window.paint_glyph(at, letter.font, letter.glyph, size, color)
                };
            }
        });
    });
}

/// The hues bent text comes apart into, and which way each goes.
const FRINGES: [(f32, f32); 2] = [(0.0, 1.0), (0.58, -1.0)];
