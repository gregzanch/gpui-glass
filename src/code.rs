//! Snippets of code in the glass look: [`CodeBlock`], with the colors of
//! its language, a title, line numbers and a button that copies it.
//!
//! ```no_run
//! use gpui_glass::code::CodeBlock;
//!
//! CodeBlock::new("snippet", "fn main() {\n    println!(\"hi\");\n}")
//!     .language("rust")
//!     .title("main.rs")
//!     .line_numbers()
//!     .highlight_lines(2..=2)
//!     .max_height(240.0);
//! ```
//!
//! The text can be selected with the pointer and copied like any other.
//! Long lines scroll sideways and never wrap, so that indentation stays
//! readable.
//!
//! # Languages
//!
//! With the `code` feature (on unless an app turns it off) more than 150
//! are known, by name (`"rust"`, `"C++"`), short name (`"py"`) or
//! file extension (`"tsx"`): [`is_known`] says whether one is, and
//! [`languages`] lists them. The grammars are the ones the `bat` program
//! uses, read by [syntect](https://crates.io/crates/syntect). A language
//! nobody knows, or no language, is plain text. Without the feature every
//! block is.
//!
//! [`highlight`] is the same reading for text an app draws itself.

use std::ops::{Range, RangeInclusive};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::SelectableText;
use gpui_kit::component::{Icon, IconName, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::corners::{Skin, Skinned};
use crate::debug::{Mark, Marked};
use crate::focus::Pressable;
use crate::motion::child_id;
use crate::theme::{self, fade, pal, pt, rgb8, Palette};

#[cfg(feature = "code")]
mod syntax;

/// Test selector of the button that copies the code.
pub const CODE_COPY: &str = "glass-code-copy";
/// Test selector of the code itself.
pub const CODE_TEXT: &str = "glass-code-text";

/// The height of a line of code, in design points.
const LINE_H: f32 = 18.0;
/// How many spaces a tab is shown as.
const TAB: &str = "    ";
/// Code up to this many bytes is colored as it is drawn; longer code
/// shows plain until a worker thread has read it.
const INLINE_BYTES: usize = 16 * 1024;
/// How long the copy button says it has copied.
const COPIED: Duration = Duration::from_millis(1400);

/// What a piece of code is, for its color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Token {
    Comment,
    Keyword,
    String,
    /// `\n` in a string, and regular expressions.
    Escape,
    Number,
    /// `true`, `None`, a constant's name.
    Constant,
    Function,
    Type,
    /// A tag of HTML or XML, a selector's element.
    Tag,
    /// An attribute, a decorator, a preprocessor line.
    Attribute,
    /// A field, a key.
    Property,
    Operator,
    Punctuation,
    Heading,
    /// A line a diff adds.
    Inserted,
    /// A line a diff takes away.
    Deleted,
}

impl Token {
    /// Every kind, in the order above.
    pub const ALL: [Token; 16] = [
        Token::Comment,
        Token::Keyword,
        Token::String,
        Token::Escape,
        Token::Number,
        Token::Constant,
        Token::Function,
        Token::Type,
        Token::Tag,
        Token::Attribute,
        Token::Property,
        Token::Operator,
        Token::Punctuation,
        Token::Heading,
        Token::Inserted,
        Token::Deleted,
    ];
}

/// The color of each [`Token`]. [`of`](Self::of) is the crate's own set;
/// change what you like of it and give it to [`CodeBlock::colors`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodeColors {
    /// Text that is no token.
    pub text: Rgba,
    pub comment: Rgba,
    pub keyword: Rgba,
    pub string: Rgba,
    pub escape: Rgba,
    pub number: Rgba,
    pub constant: Rgba,
    pub function: Rgba,
    pub r#type: Rgba,
    pub tag: Rgba,
    pub attribute: Rgba,
    pub property: Rgba,
    pub operator: Rgba,
    pub punctuation: Rgba,
    pub heading: Rgba,
    pub inserted: Rgba,
    pub deleted: Rgba,
}

impl CodeColors {
    /// The crate's colors over `palette`: text, comments and punctuation
    /// in the palette's own, and the rest in hues that stay apart from
    /// each other whatever the theme's accent is.
    pub fn of(palette: &Palette) -> Self {
        CodeColors {
            text: palette.ink,
            comment: palette.muted,
            keyword: rgb8(0xC0, 0xA8, 0xFF),
            string: rgb8(0x8F, 0xDD, 0xA6),
            escape: rgb8(0x6F, 0xD8, 0xDC),
            number: rgb8(0xFF, 0xB8, 0x78),
            constant: rgb8(0xFF, 0xB8, 0x78),
            function: rgb8(0x86, 0xB6, 0xFF),
            r#type: rgb8(0x74, 0xD5, 0xE4),
            tag: rgb8(0xFF, 0x93, 0x9C),
            attribute: rgb8(0xF6, 0xD2, 0x7C),
            property: rgb8(0xB4, 0xCF, 0xFF),
            operator: palette.ink_2,
            punctuation: palette.ink_2,
            heading: rgb8(0x86, 0xB6, 0xFF),
            inserted: rgb8(0x8F, 0xDD, 0xA6),
            deleted: rgb8(0xFF, 0x93, 0x9C),
        }
    }

    /// The color `token` is drawn in.
    pub fn get(&self, token: Token) -> Rgba {
        match token {
            Token::Comment => self.comment,
            Token::Keyword => self.keyword,
            Token::String => self.string,
            Token::Escape => self.escape,
            Token::Number => self.number,
            Token::Constant => self.constant,
            Token::Function => self.function,
            Token::Type => self.r#type,
            Token::Tag => self.tag,
            Token::Attribute => self.attribute,
            Token::Property => self.property,
            Token::Operator => self.operator,
            Token::Punctuation => self.punctuation,
            Token::Heading => self.heading,
            Token::Inserted => self.inserted,
            Token::Deleted => self.deleted,
        }
    }

    /// `token` as a gpui style: its color, comments in italics and
    /// headings in bold.
    pub fn style(&self, token: Token) -> HighlightStyle {
        HighlightStyle {
            color: Some(self.get(token).into()),
            font_style: (token == Token::Comment).then_some(FontStyle::Italic),
            font_weight: (token == Token::Heading).then_some(FontWeight::BOLD),
            ..HighlightStyle::default()
        }
    }
}

/// The tokens of `code` in `language`, in order and without overlap, as
/// ranges of bytes. What lies between them is plain text. Empty for a
/// language that is not known, and without the `code` feature.
///
/// ```
/// use gpui_glass::code::{highlight, Token};
///
/// # #[cfg(feature = "code")] {
/// let code = "let x = 42;";
/// let tokens = highlight(code, "rust");
/// assert!(tokens.contains(&(0..3, Token::Keyword)));
/// assert!(tokens.contains(&(8..10, Token::Number)));
/// # }
/// ```
pub fn highlight(code: &str, language: &str) -> Vec<(Range<usize>, Token)> {
    #[cfg(feature = "code")]
    return syntax::highlight(code, language);
    #[cfg(not(feature = "code"))]
    {
        let _ = (code, language);
        Vec::new()
    }
}

/// Whether `language` (a name, a short name or a file extension, in any
/// case) has colors.
pub fn is_known(language: &str) -> bool {
    #[cfg(feature = "code")]
    return syntax::is_known(language);
    #[cfg(not(feature = "code"))]
    {
        let _ = language;
        false
    }
}

/// The names of the languages that have colors, sorted: for a menu.
/// Empty without the `code` feature.
pub fn languages() -> Vec<&'static str> {
    #[cfg(feature = "code")]
    return syntax::languages();
    #[cfg(not(feature = "code"))]
    Vec::new()
}

/// `code` as it is drawn: tabs as spaces, Unix line ends, and no empty
/// line at the end.
fn shown(code: &str) -> SharedString {
    let code = code.strip_suffix('\n').unwrap_or(code);
    let code = code.strip_suffix('\r').unwrap_or(code);
    if code.contains(['\t', '\r']) {
        code.replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\t', TAB)
            .into()
    } else {
        code.to_owned().into()
    }
}

type Tokens = Rc<Vec<(Range<usize>, Token)>>;

/// What a block keeps between frames.
#[derive(Default)]
struct Kept {
    /// What `shown` and `tokens` were made from.
    code: SharedString,
    language: Option<SharedString>,
    shown: SharedString,
    lines: usize,
    tokens: Tokens,
    /// Reads long code; dropped, and so stopped, when the code changes.
    reading: Option<Task<()>>,
    copied: Option<Task<()>>,
}

impl Kept {
    fn set(&mut self, code: SharedString, language: Option<SharedString>, cx: &mut Context<Self>) {
        if self.lines > 0 && self.code == code && self.language == language {
            return;
        }
        // a block that grows line by line keeps its colors while the new
        // ones are read
        let grown = self.language == language && code.starts_with(self.code.as_ref());
        self.shown = shown(&code);
        self.lines = self.shown.split('\n').count();
        self.code = code;
        self.language = language.clone();
        self.reading = None;
        if !grown {
            self.tokens = Tokens::default();
        }
        let Some(language) = language else {
            return;
        };
        if self.shown.len() <= INLINE_BYTES {
            self.tokens = Rc::new(highlight(&self.shown, &language));
            return;
        }
        let shown = self.shown.clone();
        self.reading = Some(cx.spawn(async move |this, cx| {
            let tokens = cx
                .background_executor()
                .spawn(async move { highlight(&shown, &language) })
                .await;
            // the block may be gone by now
            let _ = this.update(cx, |this, cx| {
                this.tokens = Rc::new(tokens);
                this.reading = None;
                cx.notify();
            });
        }));
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.code.to_string()));
        self.copied = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED).await;
            let _ = this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

/// A snippet in the colors of its language, with line numbers and a button
/// that copies it. See the [module](self) for an example.
#[derive(IntoElement)]
pub struct CodeBlock {
    id: ElementId,
    code: SharedString,
    language: Option<SharedString>,
    title: Option<SharedString>,
    header: bool,
    numbers: Option<usize>,
    marked: Vec<RangeInclusive<usize>>,
    max_height: Option<f32>,
    colors: Option<CodeColors>,
}

impl CodeBlock {
    /// A block that shows `code`. `id` is unique among its siblings.
    pub fn new(id: impl Into<ElementId>, code: impl Into<SharedString>) -> Self {
        CodeBlock {
            id: id.into(),
            code: code.into(),
            language: None,
            title: None,
            header: true,
            numbers: None,
            marked: Vec::new(),
            max_height: None,
            colors: None,
        }
    }

    /// The language it is written in: a name, a short name or a file
    /// extension. It is named in the header.
    pub fn language(mut self, language: impl Into<SharedString>) -> Self {
        self.language = Some(language.into()).filter(|l: &SharedString| !l.is_empty());
        self
    }

    /// A name for the snippet, in the header: a file, a step.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// No header: neither names nor the copy button.
    pub fn bare(mut self) -> Self {
        self.header = false;
        self
    }

    /// Number the lines, from 1.
    pub fn line_numbers(self) -> Self {
        self.line_numbers_from(1)
    }

    /// Number the lines from `first`: for part of a file.
    pub fn line_numbers_from(mut self, first: usize) -> Self {
        self.numbers = Some(first);
        self
    }

    /// Put a marker behind these lines, by the numbers they are shown
    /// with (or would be, counted from 1). Call it again for more.
    pub fn highlight_lines(mut self, lines: RangeInclusive<usize>) -> Self {
        self.marked.push(lines);
        self
    }

    /// Scroll code taller than `height` design points instead of growing
    /// with it.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    /// Colors of the app's own.
    pub fn colors(mut self, colors: CodeColors) -> Self {
        self.colors = Some(colors);
        self
    }
}

impl RenderOnce for CodeBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        let s = theme::sizes(cx);
        let colors = self.colors.unwrap_or_else(|| CodeColors::of(&p));
        let kept = window.use_keyed_state(self.id.clone(), cx, |_, _| Kept::default());
        kept.update(cx, |kept, cx| {
            kept.set(self.code.clone(), self.language.clone(), cx);
        });
        let (code, lines, tokens, copied) = {
            let kept = kept.read(cx);
            (
                kept.shown.clone(),
                kept.lines,
                kept.tokens.clone(),
                kept.copied.is_some(),
            )
        };
        let name = self
            .title
            .clone()
            .or_else(|| self.language.clone())
            .unwrap_or_else(|| "Code".into());

        let line_h = window.pixel_snap(theme::scaled(LINE_H, cx));
        let first = self.numbers.unwrap_or(1);
        let last = first + lines - 1;
        let bands = self.marked.iter().filter_map(|marked| {
            let (from, to) = (*marked.start().max(&first), *marked.end().min(&last));
            (from <= to).then(|| {
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(s.space_m + line_h * (from - first) as f32)
                    .h(line_h * (to - from + 1) as f32)
                    .bg(fade(p.warn, 0.13))
            })
        });
        let numbers = self.numbers.map(|_| {
            let text: String = (first..=last)
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join("\n");
            div()
                .flex_none()
                .pl(s.space_l)
                // stays between them and a line that is scrolled sideways
                .pr(s.space_m)
                .text_right()
                .text_color(p.faint)
                .child(text)
        });
        let left = if numbers.is_some() {
            s.space_xl - s.space_m
        } else {
            s.space_xl
        };
        // a grown block's old tokens still fit; any that do not are left out
        let styles: Vec<_> = tokens
            .iter()
            .filter(|(range, _)| code.get(range.clone()).is_some())
            .map(|(range, token)| (range.clone(), colors.style(*token)))
            .collect();
        let text = SelectableText::new(child_id(&self.id, "text"), code)
            .in_paint_order()
            .selection_color(fade(theme::accent(cx), 0.35).into())
            .highlights(styles);
        let body = div()
            .id(child_id(&self.id, "body"))
            .w_full()
            .when_some(self.max_height, |d, height| {
                d.max_h(theme::scaled(height, cx)).overflow_y_scroll()
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex()
                    .py(s.space_m)
                    .children(bands)
                    .children(numbers)
                    .child(
                        div()
                            .id(child_id(&self.id, "line"))
                            .debug_selector(|| CODE_TEXT.into())
                            .flex_1()
                            .min_w_0()
                            // as wide as its longest line inside
                            .flex()
                            .overflow_x_scroll()
                            .pl(left)
                            .pr(s.space_xl)
                            .child(div().flex_none().child(text)),
                    ),
            );
        let header = self.header.then(|| {
            let quiet = self.title.is_some().then_some(self.language).flatten();
            div()
                .flex()
                .items_center()
                .gap(s.space_m)
                .h(s.row_h)
                .pl(s.space_xl)
                .pr(s.space_xs)
                .border_b_1()
                .border_color(p.hairline)
                .text_size(pt(theme::TEXT_CAPTION, cx))
                .font_family(theme::FONT)
                .text_color(p.ink_2)
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .children(
                    quiet.map(|language| div().flex_none().text_color(p.faint).child(language)),
                )
                .child(copy_button(&self.id, &kept, copied, cx))
        });
        div()
            .id(self.id)
            .mark(Mark::group(name))
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .skin(
                Skin::new(s.r_group)
                    .fill(p.plot_bg)
                    .edge(px(1.0), p.hairline),
                cx,
            )
            .children(header)
            .child(
                body.font_family(theme::FONT_MONO)
                    .text_size(pt(theme::TEXT_SMALL, cx))
                    .line_height(line_h)
                    .whitespace_nowrap()
                    .text_color(colors.text),
            )
    }
}

/// The header's button: copies the code and says for a moment that it has.
fn copy_button(id: &ElementId, kept: &Entity<Kept>, copied: bool, cx: &App) -> Stateful<Div> {
    let p = pal(cx);
    let s = theme::sizes(cx);
    let kept = kept.clone();
    let (icon, color) = if copied {
        (IconName::Check, p.live)
    } else {
        (IconName::Copy, p.muted)
    };
    div()
        .id(child_id(id, "copy"))
        .debug_selector(|| CODE_COPY.into())
        .size(s.button_h - s.space_xs)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .key_stop(cx)
        .skin(Skin::new(s.r_control).hover(p.chip_hover), cx)
        .child(Icon::new(icon).xsmall().text_color(color))
        .mark(Mark::button("Copy").selected(copied))
        .on_click(move |_, _, cx| kept.update(cx, Kept::copy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{luminance, ThemePreset, UiRole};
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    #[test]
    fn code_is_shown_with_spaces_and_unix_line_ends() {
        assert_eq!(shown("a\n\tb\n"), "a\n    b");
        assert_eq!(shown("a\r\nb\r\n"), "a\nb");
        assert_eq!(shown("a\rb"), "a\nb");
        // only the last line end goes: an empty line before it was meant
        assert_eq!(shown("a\n\n"), "a\n");
        assert_eq!(shown(""), "");
    }

    #[test]
    fn every_token_reads_on_every_theme() {
        for theme in ThemePreset::ALL {
            let ui = theme.colors();
            let (palette, _) = ui.palette();
            let colors = CodeColors::of(&palette);
            // the block is darker than the panel it is on
            let [r, g, b] = ui.get(UiRole::Panel);
            let ground = luminance(rgb8(r, g, b));
            for token in Token::ALL {
                let ratio = (luminance(colors.get(token)) + 0.05) / (ground + 0.05);
                assert!(ratio >= 4.5, "{}: {token:?} is {ratio:.1}:1", theme.name());
            }
        }
    }
}
