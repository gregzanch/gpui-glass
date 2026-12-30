//! What a value box offers while an expression is typed into it: names
//! that go on from the letters typed, in a list under the box.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::*;

use super::ValueEditor;
use crate::corners::{Skin, Skinned};
use crate::debug::{Mark, Marked};
use crate::expr::Suggestion;
use crate::theme::{self, fade, pal, pt};

/// Finds what to offer for the letters typed so far.
pub(crate) type Completer = Rc<dyn Fn(&str) -> Vec<Suggestion>>;

/// Rows shown at once; the list scrolls with the highlight.
const ROWS: usize = 8;

/// The open list.
pub(super) struct Offers {
    items: Vec<Suggestion>,
    /// The highlighted one.
    at: usize,
    /// The arrows moved the highlight, so Enter takes it too.
    pub(super) moved: bool,
    /// Where the caret was; the list closes when it goes elsewhere.
    pub(super) caret: usize,
}

impl Offers {
    pub(super) fn new(items: Vec<Suggestion>, caret: usize) -> Option<Self> {
        (!items.is_empty()).then_some(Offers {
            items,
            at: 0,
            moved: false,
            caret,
        })
    }

    pub(super) fn step(&mut self, up: bool) {
        let n = self.items.len();
        self.at = (self.at + if up { n - 1 } else { 1 }) % n;
        self.moved = true;
    }

    pub(super) fn chosen(&self) -> &Suggestion {
        &self.items[self.at]
    }

    pub(super) fn choose(&mut self, at: usize) {
        self.at = at.min(self.items.len() - 1);
    }
}

/// Where a value box and what floats beside it were last drawn.
#[derive(Default)]
pub(super) struct Place {
    pub(super) field: Rc<Cell<Bounds<Pixels>>>,
    /// Nothing while nothing floats.
    pub(super) floating: Rc<Cell<Option<Bounds<Pixels>>>>,
}

/// A box that floats under a value box, over everything else, or above it
/// where the window has no room below. `place` is told where it is, for
/// the press outside the value box that lands on it.
fn floating(place: &Place, content: impl FnOnce(Div) -> Div, cx: &App) -> impl IntoElement {
    let p = pal(cx);
    let s = theme::sizes(cx);
    let content = content(
        div().skin(
            Skin::new(s.r_control)
                .fill(Rgba {
                    a: 1.0,
                    ..p.glass_rgb
                })
                .edge(px(1.0), p.glass_stroke),
            cx,
        ),
    );
    let here = place.floating.clone();
    div().absolute().child(
        deferred(
            anchored()
                .attach(place.field.get(), Anchor::BottomLeft)
                .offset(point(px(0.0), s.space_xs))
                .snap_to_window_with_margin(px(8.0))
                .child(
                    content
                        .occlude()
                        .p(s.space_xs)
                        .shadow(vec![BoxShadow {
                            color: p.shadow.into(),
                            offset: point(px(0.0), px(8.0)),
                            blur_radius: px(24.0),
                            spread_radius: px(0.0),
                            inset: false,
                        }])
                        .text_size(pt(theme::TEXT_SMALL, cx))
                        .child(
                            canvas(move |bounds, _, _| here.set(Some(bounds)), |_, _, _, _| {})
                                .absolute()
                                .inset_0(),
                        ),
                ),
        )
        .with_priority(2),
    )
}

/// Why the text in the box was not taken.
pub(super) fn error_box(place: &Place, text: String, cx: &App) -> AnyElement {
    let content = |d: Div| {
        d.max_w(theme::scaled(260.0, cx))
            .text_color(pal(cx).danger)
            .child(text.clone())
            .mark(Mark::new(Role::Alert, text).id("value-error"))
    };
    floating(place, content, cx).into_any_element()
}

/// The list: a name and its value or usage on each row, and the note of
/// the highlighted one under them.
pub(super) fn offers_box(
    editor: &Entity<ValueEditor>,
    place: &Place,
    offers: &Offers,
    cx: &App,
) -> AnyElement {
    let p = pal(cx);
    let s = theme::sizes(cx);
    // the window of rows that holds the highlight
    let first = (offers.at + 1).saturating_sub(ROWS);
    let row = |(i, item): (usize, &Suggestion)| {
        let on = i == offers.at;
        let editor = editor.clone();
        let skin = Skin::new(s.r_control);
        div()
            .id(("offer", i))
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .gap(s.space_l)
            .px(s.space_s)
            .h(s.label_h)
            .skin(
                if on {
                    skin.fill(fade(theme::accent(cx), 0.22))
                } else {
                    skin.hover(p.chip_hover)
                },
                cx,
            )
            .font_family(theme::FONT_MONO)
            .cursor_pointer()
            .child(div().flex_none().text_color(p.ink).child(item.name.clone()))
            .child(
                div()
                    .truncate()
                    .text_color(p.ink_2)
                    .child(item.detail.clone()),
            )
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                // the box keeps the keyboard
                window.prevent_default();
                cx.stop_propagation();
                editor.update(cx, |ed, cx| ed.accept_offer(Some(i), window, cx));
            })
            .mark(
                Mark::new(Role::ListBoxOption, item.name.clone())
                    .id(("offer", i))
                    .value(item.detail.clone())
                    .selected(on),
            )
    };
    let rows: Vec<_> = offers
        .items
        .iter()
        .enumerate()
        .skip(first)
        .take(ROWS)
        .map(row)
        .collect();
    let note = offers.chosen().note.clone();
    let content = |d: Div| {
        d.w(theme::scaled(260.0, cx))
            .flex()
            .flex_col()
            .children(rows)
            .children((!note.is_empty()).then(|| {
                div()
                    .mt(s.space_xs)
                    .pt(s.space_xs)
                    .px(s.space_s)
                    .border_t_1()
                    .border_color(p.hairline)
                    .text_color(p.ink_2)
                    .child(note)
            }))
    };
    floating(place, content, cx).into_any_element()
}
