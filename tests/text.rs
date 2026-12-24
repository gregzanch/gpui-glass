//! Styled text, code blocks and math, laid out and pressed through the
//! crate's public API in gpui's headless windows.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test text
//! ```
//!
//! The headless windows measure every character alike, so what is checked
//! here is where things go and what they say; how they look is for the
//! `text` example.

use gpui_glass::code::{CodeBlock, CODE_COPY, CODE_TEXT};
use gpui_glass::controls::checkbox_row;
use gpui_glass::rich_text::{Emphasis, RichText};
use gpui_glass::table::Cell;
use gpui_glass::widgets::{self, SliderRow, SliderSpec};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("nothing drawn as {selector}"))
}

/// What is on screen as the debug dump has it, read from outside the
/// window, which is not in it while it is being updated.
fn dump(cx: &mut VisualTestContext) -> String {
    cx.cx.update(gpui_glass::debug::dump_json)
}

type Draw = Box<dyn Fn(&mut App) -> AnyElement>;

struct Page(Draw);

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // sixteen points a letter, twenty a line, as the tests count
        div()
            .size_full()
            .text_size(px(16.0))
            .line_height(px(20.0))
            .child((self.0)(cx))
    }
}

/// A window that shows what `draw` makes.
fn page(
    cx: &mut TestAppContext,
    draw: impl Fn(&mut App) -> AnyElement + 'static,
) -> (Entity<Page>, &mut VisualTestContext) {
    start(cx);
    let (page, cx) = cx.add_window_view(|_, _| Page(Box::new(draw)));
    redraw(cx);
    (page, cx)
}

/// `text` in a box `width` wide, which grows with its lines.
fn boxed(name: &'static str, width: f32, text: impl Into<RichText>) -> Div {
    div()
        .w(px(width))
        .debug_selector(move || name.into())
        .child(text.into())
}

#[gpui_kit::test]
fn styled_text_wraps_where_plain_text_does(cx: &mut TestAppContext) {
    let words = "one two three four five six seven";
    let (_, cx) = page(cx, move |_| {
        div()
            .child(boxed("plain", 160.0, words))
            .child(boxed(
                "styled",
                160.0,
                RichText::markup("one **two** ~~three~~ ==four== `five` *six* seven"),
            ))
            .into_any_element()
    });
    let (plain, styled) = (bounds(cx, "plain"), bounds(cx, "styled"));
    assert!(plain.size.height >= px(40.0), "it takes several lines");
    assert_eq!(plain.size.height, styled.size.height);
}

#[cfg(feature = "math")]
#[gpui_kit::test]
fn a_formula_wraps_with_the_words_and_makes_room_for_itself(cx: &mut TestAppContext) {
    let (_, cx) = page(cx, |_| {
        div()
            .child(boxed("line", 600.0, RichText::markup("so $x$ is")))
            .child(boxed(
                "tall",
                600.0,
                RichText::markup("so $\\begin{pmatrix}1\\\\2\\\\3\\end{pmatrix}$ is"),
            ))
            .child(boxed(
                "wrapped",
                120.0,
                RichText::markup("one two $x$ three four $y$, five six"),
            ))
            .child(boxed("own line", 600.0, RichText::markup("so $$x^2$$ is")))
            .child(boxed("alone", 600.0, RichText::markup("$$x^2$$")))
            .into_any_element()
    });
    assert_eq!(bounds(cx, "line").size.height, px(20.0));
    assert!(bounds(cx, "tall").size.height > px(40.0));
    // at least four lines, each a line high: an x is no taller than text
    let wrapped = bounds(cx, "wrapped").size.height;
    assert!(wrapped >= px(60.0), "{wrapped:?}");
    assert_eq!(f32::from(wrapped) % 20.0, 0.0, "{wrapped:?}");
    // the words before and after have a line each, and no empty one
    let (own, alone) = (
        bounds(cx, "own line").size.height,
        bounds(cx, "alone").size.height,
    );
    assert_eq!(own, alone + px(40.0));
}

#[cfg(feature = "math")]
#[gpui_kit::test]
fn a_word_too_long_for_its_line_is_broken_beside_math(cx: &mut TestAppContext) {
    let (_, cx) = page(cx, |_| {
        div()
            .child(boxed(
                "long",
                100.0,
                RichText::new().math("x").text("a".repeat(60)),
            ))
            // narrower than a letter: still drawn, and it ends
            .child(boxed("narrow", 1.0, RichText::new().text("abc").math("x")))
            .child(boxed("empty", 0.0, RichText::new().math("")))
            .into_any_element()
    });
    let long = bounds(cx, "long");
    assert_eq!(long.size.width, px(100.0));
    assert!(long.size.height > px(60.0));
    assert!(bounds(cx, "narrow").size.height >= px(60.0));
}

#[cfg(feature = "math")]
#[gpui_kit::test]
fn a_label_with_math_is_cut_to_its_row(cx: &mut TestAppContext) {
    let (_, cx) = page(cx, |cx| {
        div()
            .w(px(120.0))
            .debug_selector(|| "row".into())
            .child(widgets::field_label(
                RichText::markup("A long label for $x_0$ that goes on and on"),
                cx,
            ))
            .into_any_element()
    });
    let row = bounds(cx, "row");
    assert!(row.size.height <= px(24.0), "one line: {row:?}");
}

#[cfg(feature = "math")]
#[gpui_kit::test]
fn a_wide_formula_is_drawn_smaller_to_fit(cx: &mut TestAppContext) {
    use gpui_glass::math::{Formula, Math};
    const WIDE: &str = r"a+b+c+d+e+f+g+h+i+j+k+l+m+n+o+p+q+r";
    let (_, cx) = page(cx, |_| {
        let math = |name: &'static str, width: f32| {
            div()
                .w(px(width))
                .debug_selector(move || name.into())
                .child(Math::display(WIDE))
        };
        div()
            .child(math("wide", 2000.0))
            .child(math("narrow", 100.0))
            .into_any_element()
    });
    let (wide, narrow) = (bounds(cx, "wide"), bounds(cx, "narrow"));
    assert_eq!(narrow.size.width, px(100.0));
    let natural = Formula::parse(WIDE, true).unwrap().width(px(16.0));
    let expected = f32::from(wide.size.height) * 100.0 / f32::from(natural);
    let got = f32::from(narrow.size.height);
    assert!((got - expected).abs() <= 1.0, "{got} for {expected}");
}

#[gpui_kit::test]
fn a_styled_label_goes_by_its_words(cx: &mut TestAppContext) {
    let (_, cx) = page(cx, |cx| {
        div()
            .w(px(400.0))
            .child(SliderRow::new(
                "gain",
                RichText::new().text("Main ").bold("gain"),
                0.5,
                SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}")),
            ))
            .child(widgets::chip_button("go", "Go".italic(), |_, _| {}, cx))
            .child(checkbox_row("on", "Loud".strike(), true, |_, _, _| {}, cx))
            .into_any_element()
    });
    let json = dump(cx);
    for words in ["Main gain", "Go", "Loud"] {
        assert!(json.contains(&format!("\"{words}\"")), "{words} in {json}");
    }
}

#[test]
fn cells_and_labels_take_strings_and_styles_alike() {
    // it is enough that these compile
    let _ = [
        Cell::text("plain"),
        Cell::text(String::from("owned")),
        Cell::text("struck".strike()),
        Cell::number(0.5, RichText::markup("**0.5** dB")),
    ];
}

const CODE: &str = "fn main() {\n\tlet x = 1;\n}\n";

#[gpui_kit::test]
fn a_block_is_as_tall_as_its_lines(cx: &mut TestAppContext) {
    let (_, cx) = page(cx, |_| {
        let block = |name: &'static str, block: CodeBlock| {
            div()
                .w(px(300.0))
                .debug_selector(move || name.into())
                .child(block.bare())
        };
        div()
            .child(block("three", CodeBlock::new("a", CODE).language("rust")))
            .child(block("one", CodeBlock::new("b", "x")))
            .child(block("none", CodeBlock::new("c", "")))
            .child(block(
                "numbered",
                CodeBlock::new("d", CODE)
                    .line_numbers_from(98)
                    // reaches past both ends, and one that is not there
                    .highlight_lines(1..=99)
                    .highlight_lines(400..=500),
            ))
            .child(block(
                "short",
                CodeBlock::new("e", "x\n".repeat(50)).max_height(60.0),
            ))
            .into_any_element()
    });
    let mut height = |name| f32::from(bounds(cx, name).size.height);
    assert_eq!(height("three") - height("one"), 2.0 * 18.0);
    assert_eq!(height("one"), height("none"));
    assert_eq!(height("numbered"), height("three"));
    // the border is outside of what scrolls
    assert_eq!(height("short"), 62.0);
}

#[gpui_kit::test]
fn the_button_copies_the_code_as_it_was_given(cx: &mut TestAppContext) {
    let (_, cx) = page(cx, |_| {
        div()
            .w(px(300.0))
            .child(CodeBlock::new("snippet", CODE).language("rust"))
            .into_any_element()
    });
    let copied = |cx: &mut VisualTestContext| cx.read_from_clipboard().and_then(|c| c.text());
    assert_ne!(copied(cx).as_deref(), Some(CODE));
    let at = bounds(cx, CODE_COPY).center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    redraw(cx);
    // the tab and the last line end are in it, though neither is drawn
    assert_eq!(copied(cx).as_deref(), Some(CODE));
    // it says so for a moment
    let says = |cx: &mut VisualTestContext| dump(cx).contains("\"selected\": true");
    assert!(says(cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    redraw(cx);
    assert!(!says(cx));
}

#[gpui_kit::test]
fn a_block_follows_its_code(cx: &mut TestAppContext) {
    let lines = std::rc::Rc::new(std::cell::Cell::new(1_usize));
    let shown = lines.clone();
    let (page, cx) = page(cx, move |_| {
        // past what is colored as it is drawn when it is long
        let code = "let answer = 42; // of all\n".repeat(shown.get());
        div()
            .w(px(300.0))
            .child(CodeBlock::new("growing", code).language("rust"))
            .into_any_element()
    });
    let one = bounds(cx, CODE_TEXT).size.height;
    lines.set(2_000);
    page.update(cx, |_, cx| cx.notify());
    redraw(cx);
    let many = bounds(cx, CODE_TEXT).size.height;
    assert_eq!(many - one, px(18.0 * 1_999.0));
    // shorter than what was being read: the old colors do not fit it
    lines.set(3);
    page.update(cx, |_, cx| cx.notify());
    redraw(cx);
    assert_eq!(bounds(cx, CODE_TEXT).size.height - one, px(18.0 * 2.0));
}
