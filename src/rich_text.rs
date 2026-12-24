//! Styled text: words in bold, italic, struck out, underlined,
//! highlighted or as code, and math, inside any line of text.
//!
//! ```no_run
//! use gpui_glass::rich_text::{Emphasis, RichText};
//! use gpui_glass::widgets;
//! use gpui_kit::*;
//!
//! fn notes(cx: &App) -> Div {
//!     div()
//!         // one word at a time
//!         .child(
//!             RichText::new()
//!                 .text("Runs are ")
//!                 .bold("not")
//!                 .text(" saved until you press ")
//!                 .code("Export")
//!                 .text("."),
//!         )
//!         // or as markup
//!         .child(RichText::markup(
//!             "The ==peak== is at *f* = $\\frac{1}{2\\pi\\sqrt{LC}}$, ~~not~~ near it.",
//!         ))
//!         // wherever the crate takes a label
//!         .child(widgets::caption("Unsaved".italic(), cx))
//! }
//! ```
//!
//! [`RichText`] is an element: it takes the size, the color and the font
//! of the text around it, wraps, truncates and aligns as text does. The
//! labels, captions, badges, buttons and table cells of this crate take
//! one in place of a string. A string given to them is shown as it is;
//! only [`RichText::markup`] reads markup.
//!
//! # Markup
//!
//! | Written | Shown |
//! | --- | --- |
//! | `**bold**`, `__bold__` | bold |
//! | `*italic*`, `_italic_` | italic |
//! | `***both***` | bold italic |
//! | `~~gone~~` | struck out |
//! | `==marked==` | highlighted |
//! | `++under++` | underlined |
//! | `` `code` `` | monospace on a chip; nothing in it is markup |
//! | `$x^2$` | math in the line (the `math` feature) |
//! | `$$x^2$$` | math on a line of its own, centered |
//! | `\*` | the character itself, for any of the above |
//!
//! They nest (`**bold with *italic* in it**`). A mark opens only before a
//! word and closes only after one, so `2 * 3 * 4` and `a == b` are plain
//! text, and so is a mark that is never closed. `_` marks whole words
//! only: `snake_case_name` is left alone. A dollar sign that has a digit
//! after its pair is money, not math: `$5 or $10`.

use std::ops::Range;

use gpui_kit::*;

use crate::theme::{self, fade, pal};

#[cfg(feature = "math")]
mod flow;
mod markup;

/// How a [`Span`] is drawn. Everything off is the text around it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpanStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// A line through the middle.
    pub strike: bool,
    /// Monospace, on a chip.
    pub code: bool,
    pub highlight: Highlight,
    /// The text's color; `None` keeps the one around it.
    pub color: Option<Rgba>,
}

/// The marker behind a [`Span`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Highlight {
    /// None.
    #[default]
    Off,
    /// The theme's: its warning yellow, thinned so that text on it reads.
    Marker,
    /// A color of the app's. Give it some transparency: the text keeps its
    /// own color.
    Color(Rgba),
}

/// How strongly [`Highlight::Marker`] shows.
const MARKER_ALPHA: f32 = 0.32;

impl SpanStyle {
    /// The style as gpui's, in the live theme.
    pub fn resolve(&self, cx: &App) -> HighlightStyle {
        let p = pal(cx);
        let background = match self.highlight {
            Highlight::Marker => Some(fade(p.warn, MARKER_ALPHA)),
            Highlight::Color(color) => Some(color),
            Highlight::Off => self.code.then_some(p.chip_hover),
        };
        HighlightStyle {
            color: self.color.map(Into::into),
            font_weight: self.bold.then_some(FontWeight::BOLD),
            font_style: self.italic.then_some(FontStyle::Italic),
            background_color: background.map(Into::into),
            underline: self.underline.then(|| UnderlineStyle {
                thickness: px(1.0),
                ..UnderlineStyle::default()
            }),
            strikethrough: self.strike.then(|| StrikethroughStyle {
                thickness: px(1.0),
                ..StrikethroughStyle::default()
            }),
            fade_out: None,
        }
    }
}

/// A run of text in one style: `Span::new("0.3 dB").bold().highlight()`.
/// [`Emphasis`] makes one from any string.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub text: SharedString,
    pub style: SpanStyle,
}

impl Span {
    /// `text`, drawn like the text around it.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Span {
            text: text.into(),
            style: SpanStyle::default(),
        }
    }

    pub fn bold(mut self) -> Self {
        self.style.bold = true;
        self
    }

    pub fn italic(mut self) -> Self {
        self.style.italic = true;
        self
    }

    pub fn underline(mut self) -> Self {
        self.style.underline = true;
        self
    }

    /// A line through the text.
    pub fn strike(mut self) -> Self {
        self.style.strike = true;
        self
    }

    /// Monospace, on a chip: a name from code, a key to press.
    pub fn code(mut self) -> Self {
        self.style.code = true;
        self
    }

    /// The theme's marker behind the text.
    pub fn highlight(mut self) -> Self {
        self.style.highlight = Highlight::Marker;
        self
    }

    /// A marker of the app's own color behind the text; give it some
    /// transparency.
    pub fn highlight_in(mut self, color: Rgba) -> Self {
        self.style.highlight = Highlight::Color(color);
        self
    }

    /// The text's color.
    pub fn color(mut self, color: Rgba) -> Self {
        self.style.color = Some(color);
        self
    }
}

/// Styles for any string: `"Unsaved".italic()`, `name.bold().strike()`.
/// Each gives a [`Span`], which has the same methods, so they chain; a
/// span goes wherever the crate takes a [`RichText`].
pub trait Emphasis: Into<SharedString> {
    fn bold(self) -> Span {
        Span::new(self).bold()
    }

    fn italic(self) -> Span {
        Span::new(self).italic()
    }

    fn underline(self) -> Span {
        Span::new(self).underline()
    }

    /// A line through the text.
    fn strike(self) -> Span {
        Span::new(self).strike()
    }

    /// Monospace, on a chip.
    fn code(self) -> Span {
        Span::new(self).code()
    }

    /// The theme's marker behind the text.
    fn highlight(self) -> Span {
        Span::new(self).highlight()
    }
}

impl<T: Into<SharedString>> Emphasis for T {}

/// One part of a [`RichText`].
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Text(Span),
    #[cfg(feature = "math")]
    Math {
        source: SharedString,
        /// On a line of its own.
        display: bool,
    },
}

/// Text in several styles, with math in it: see the [module](self).
///
/// Any string is one (`RichText::from("plain")`), and so is a [`Span`],
/// which is how the crate's labels take all three.
#[derive(IntoElement, Clone, Debug, Default, PartialEq)]
pub struct RichText {
    pieces: Vec<Piece>,
}

impl<T: Into<SharedString>> From<T> for RichText {
    fn from(text: T) -> Self {
        RichText::new().text(text)
    }
}

impl From<Span> for RichText {
    fn from(span: Span) -> Self {
        RichText::new().span(span)
    }
}

impl RichText {
    /// Nothing yet: add to it with the methods below.
    pub fn new() -> Self {
        RichText::default()
    }

    /// Read `source` as markup (the [module](self) lists it). There is
    /// nothing it refuses: what is not markup is text.
    pub fn markup(source: &str) -> Self {
        markup::read(source)
    }

    /// Add text in the style of what is around it.
    pub fn text(self, text: impl Into<SharedString>) -> Self {
        self.span(Span::new(text))
    }

    /// Add bold text.
    pub fn bold(self, text: impl Into<SharedString>) -> Self {
        self.span(Span::new(text).bold())
    }

    /// Add italic text.
    pub fn italic(self, text: impl Into<SharedString>) -> Self {
        self.span(Span::new(text).italic())
    }

    /// Add underlined text.
    pub fn underline(self, text: impl Into<SharedString>) -> Self {
        self.span(Span::new(text).underline())
    }

    /// Add text with a line through it.
    pub fn strike(self, text: impl Into<SharedString>) -> Self {
        self.span(Span::new(text).strike())
    }

    /// Add monospace text on a chip.
    pub fn code(self, text: impl Into<SharedString>) -> Self {
        self.span(Span::new(text).code())
    }

    /// Add text with the theme's marker behind it.
    pub fn highlight(self, text: impl Into<SharedString>) -> Self {
        self.span(Span::new(text).highlight())
    }

    /// Add a span in a style of your own: `.span("late".bold().strike())`.
    pub fn span(mut self, span: Span) -> Self {
        if !span.text.is_empty() {
            self.pieces.push(Piece::Text(span));
        }
        self
    }

    /// Add a formula to the line: LaTeX without its dollar signs. See
    /// [`crate::math`] for what it reads.
    #[cfg(feature = "math")]
    pub fn math(mut self, source: impl Into<SharedString>) -> Self {
        self.pieces.push(Piece::Math {
            source: source.into(),
            display: false,
        });
        self
    }

    /// Add a formula on a line of its own, centered.
    #[cfg(feature = "math")]
    pub fn display_math(mut self, source: impl Into<SharedString>) -> Self {
        self.pieces.push(Piece::Math {
            source: source.into(),
            display: true,
        });
        self
    }

    /// Add all of another.
    pub fn append(mut self, other: impl Into<RichText>) -> Self {
        self.pieces.extend(other.into().pieces);
        self
    }

    /// Whether there is nothing in it.
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// The words alone, with a formula as its LaTeX: what a test, a screen
    /// reader or a sort goes by.
    pub fn plain_text(&self) -> SharedString {
        match self.pieces.as_slice() {
            [Piece::Text(span)] => span.text.clone(),
            pieces => pieces
                .iter()
                .map(|piece| match piece {
                    Piece::Text(span) => span.text.as_ref(),
                    #[cfg(feature = "math")]
                    Piece::Math { source, .. } => source.as_ref(),
                })
                .collect::<String>()
                .into(),
        }
    }

    /// The same with its words in capitals; formulas and code stay as
    /// they are.
    pub(crate) fn uppercase(mut self) -> Self {
        for piece in &mut self.pieces {
            match piece {
                Piece::Text(span) if !span.style.code => {
                    span.text = span.text.to_uppercase().into();
                }
                _ => {}
            }
        }
        self
    }

    /// The one plain string it is, if it is no more than that.
    pub(crate) fn as_plain(&self) -> Option<&SharedString> {
        match self.pieces.as_slice() {
            [Piece::Text(span)] if span.style == SpanStyle::default() => Some(&span.text),
            _ => None,
        }
    }

    #[cfg(feature = "math")]
    fn has_math(&self) -> bool {
        self.pieces
            .iter()
            .any(|piece| matches!(piece, Piece::Math { .. }))
    }
}

/// Spans as one string, with the ranges that have a style and the ranges
/// in the monospace face: what gpui's [`StyledText`] is made of.
#[derive(Debug, Default)]
struct Runs {
    text: String,
    styles: Vec<(Range<usize>, HighlightStyle)>,
    mono: Vec<(Range<usize>, SharedString)>,
}

impl Runs {
    fn push(&mut self, span: &Span, cx: &App) -> Range<usize> {
        let start = self.text.len();
        self.text.push_str(&span.text);
        let range = start..self.text.len();
        if span.style != SpanStyle::default() {
            self.styles.push((range.clone(), span.style.resolve(cx)));
        }
        if span.style.code {
            self.mono.push((range.clone(), theme::FONT_MONO.into()));
        }
        range
    }
}

impl RenderOnce for RichText {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // a plain string is the same element it would be without this
        if let Some(text) = self.as_plain() {
            return text.clone().into_any_element();
        }
        #[cfg(feature = "math")]
        if self.has_math() {
            return flow::Flow::new(&self.pieces, cx).into_any_element();
        }
        let mut runs = Runs::default();
        for piece in &self.pieces {
            match piece {
                Piece::Text(span) => runs.push(span, cx),
                // drawn above
                #[cfg(feature = "math")]
                Piece::Math { .. } => continue,
            };
        }
        StyledText::new(runs.text)
            .with_highlights(runs.styles)
            .with_font_family_overrides(runs.mono)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    #[test]
    fn any_string_is_rich_text_shown_as_it_is() {
        let name = String::from("a **b** $c$");
        for text in [
            RichText::from("a **b** $c$"),
            RichText::from(name.clone()),
            RichText::from(&name),
            RichText::from(SharedString::from(name.clone())),
        ] {
            assert_eq!(text, RichText::new().text("a **b** $c$"));
            assert_eq!(text.plain_text(), "a **b** $c$");
        }
        assert!(RichText::from("").is_empty());
        assert_eq!(RichText::new().plain_text(), "");
    }

    #[test]
    fn styles_chain_and_add_up() {
        let span = "late".bold().strike().highlight();
        assert_eq!(
            span.style,
            SpanStyle {
                bold: true,
                strike: true,
                highlight: Highlight::Marker,
                ..SpanStyle::default()
            }
        );
        let text = RichText::new()
            .text("a ")
            .bold("b")
            .append("c".italic())
            .span("d".underline())
            .code("e")
            .strike("f")
            .highlight("g");
        assert_eq!(text.plain_text(), "a bcdefg");
        assert_eq!(text.pieces.len(), 7);
        assert_eq!(RichText::from("b".bold()), RichText::new().bold("b"));
    }

    #[test]
    fn capitals_leave_code_as_it_is() {
        let text = RichText::new().text("press ").code("esc").bold(" now");
        assert_eq!(text.uppercase().plain_text(), "PRESS esc NOW");
    }

    #[cfg(feature = "math")]
    #[test]
    fn a_formula_reads_as_its_latex() {
        let text = RichText::new().text("so ").math(r"x_1").text("!");
        assert_eq!(text.plain_text(), "so x_1!");
        assert_eq!(text.uppercase().plain_text(), "SO x_1!");
    }
}
