//! Dropdowns and the rows that hold one.

use std::rc::Rc;

use gpui_kit::*;

use super::{caption, help_label, row_label};
use crate::help::Help;
use crate::theme::pal;

/// Height of a dropdown box.
const DROPDOWN_H: f32 = 34.0;

/// A filled dropdown box showing the current choice and a caret; a click
/// opens the options, the current one checked.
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
    let current = options.get(value).cloned().unwrap_or_default();
    let options: Vec<String> = options.to_vec();
    let on_change = Rc::new(on_change);
    Button::new(id)
        .label(current)
        .ghost()
        .dropdown_caret(true)
        .rounded(px(DROPDOWN_H / 2.0))
        .w_full()
        .h(px(DROPDOWN_H))
        .px(px(14.0))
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
        })
}

/// A label with a dropdown box beside it, for short choices.
pub fn choice_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    value: usize,
    options: &[String],
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(row_label(label.into(), cx))
        .child(
            div()
                .flex_none()
                .w(px(150.0))
                .child(dropdown(id, value, options, on_change, cx)),
        )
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
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(help_label(
            ElementId::NamedChild(std::sync::Arc::new(id.clone()), "label".into()),
            help,
            cx,
        ))
        .child(
            div()
                .flex_none()
                .w(px(150.0))
                .child(dropdown(id, value, options, on_change, cx)),
        )
}

/// A caption over a full-width dropdown box, for long choices.
pub fn choice_block(
    id: impl Into<ElementId>,
    caption: impl Into<SharedString>,
    value: usize,
    options: &[String],
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(self::caption(caption, cx))
        .child(dropdown(id, value, options, on_change, cx))
}
