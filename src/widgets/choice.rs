//! Dropdowns and the rows that hold one.

use std::rc::Rc;

use gpui_kit::*;

use super::{caption, help_label, row_label};
use crate::debug::{Mark, Marked};
use crate::help::Help;
use crate::rich_text::RichText;
use crate::theme::{self, pal};
use crate::transition::{probe, Kind, Look};

/// A filled dropdown box showing the current choice and a caret; a click
/// opens the options, the current one checked. It is the metrics'
/// `control_h` tall.
pub fn dropdown(
    id: impl Into<ElementId>,
    value: usize,
    options: &[String],
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    use gpui_kit::component::button::{Button, ButtonVariants};
    use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
    let p = pal(cx);
    let s = theme::sizes(cx);
    let current = options.get(value).cloned().unwrap_or_default();
    let options: Vec<String> = options.to_vec();
    let on_change = Rc::new(on_change);
    let fill = p.chip;
    let button = Button::new(id)
        .label(current)
        .ghost()
        .dropdown_caret(true)
        .rounded(s.control_h * 0.5)
        .w_full()
        .h(s.control_h)
        .px(s.control_pad)
        .bg(p.chip)
        .text_color(p.ink)
        .font_weight(FontWeight::MEDIUM)
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |mut menu, _, _| {
            for (i, o) in options.iter().enumerate() {
                let f = on_change.clone();
                menu = menu.item(
                    PopupMenuItem::new(o.clone())
                        .checked(i == value)
                        .on_click(move |_, window, cx| f(i, window, cx)),
                );
            }
            menu
        });
    probe(button, move |bounds| {
        vec![(bounds, Look::own(Kind::Body, f32::MAX, fill))]
    })
}

/// Width of the dropdown box beside a label, in design points.
const CHOICE_W: f32 = 150.0;

/// A label with a dropdown box beside it, for short choices.
pub fn choice_row(
    id: impl Into<ElementId>,
    label: impl Into<RichText>,
    value: usize,
    options: &[String],
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let (id, label): (ElementId, RichText) = (id.into(), label.into());
    let mark = choice_mark(&id, label.plain_text(), value, options);
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(theme::sizes(cx).space_l)
        .child(row_label(label, cx))
        .child(
            div()
                .flex_none()
                .w(theme::scaled(CHOICE_W, cx))
                .child(dropdown(id, value, options, on_change, cx))
                .mark(mark),
        )
}

/// The mark of a dropdown row: the row's name, with the choice as its
/// value. (The box itself is a button named by the choice.)
fn choice_mark(id: &ElementId, label: SharedString, value: usize, options: &[String]) -> Mark {
    Mark::new(Role::ComboBox, label)
        .id(ElementId::NamedChild(
            std::sync::Arc::new(id.clone()),
            "choice".into(),
        ))
        .value(options.get(value).cloned().unwrap_or_default())
}

/// [`choice_row`] whose label shows `help` when the pointer rests on it.
pub fn help_choice_row(
    id: impl Into<ElementId>,
    help: Help,
    value: usize,
    options: &[String],
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let id: ElementId = id.into();
    let mark = choice_mark(&id, help.label.into(), value, options);
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(theme::sizes(cx).space_l)
        .child(help_label(
            ElementId::NamedChild(std::sync::Arc::new(id.clone()), "label".into()),
            help,
            cx,
        ))
        .child(
            div()
                .flex_none()
                .w(theme::scaled(CHOICE_W, cx))
                .child(dropdown(id, value, options, on_change, cx))
                .mark(mark),
        )
}

/// A caption over a full-width dropdown box, for long choices.
pub fn choice_block(
    id: impl Into<ElementId>,
    caption: impl Into<RichText>,
    value: usize,
    options: &[String],
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let (id, caption): (ElementId, RichText) = (id.into(), caption.into());
    let mark = choice_mark(&id, caption.plain_text(), value, options);
    div()
        .flex()
        .flex_col()
        .gap(theme::sizes(cx).space_s)
        .child(self::caption(caption, cx))
        .child(
            div()
                .w_full()
                .child(dropdown(id, value, options, on_change, cx))
                .mark(mark),
        )
}
