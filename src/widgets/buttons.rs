//! Buttons: chips, round icon buttons, toolbar buttons and their divider.

use gpui_kit::component::{Icon, IconName, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::focus::{Pressable, RING_W};
use crate::theme::{self, pal, pt};

/// A small pill-shaped text button. Tab stops at it and Enter or Space
/// press it; `.disabled(true)` ([`Pressable`]) switches it off.
pub fn chip_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let p = pal(cx);
    div()
        .id(id)
        .h(px(28.0))
        // with the focus ring's border, 12 from the edge as before
        .px(px(12.0 - RING_W))
        .flex()
        .items_center()
        .rounded(px(14.0))
        .bg(p.chip)
        .hover(|s| s.bg(p.chip_hover))
        .cursor_pointer()
        .text_size(pt(theme::TEXT_SMALL, cx))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.ink_2)
        .child(label.into())
        .on_click(move |_, window, cx| on_click(window, cx))
        .key_stop(cx)
}

/// Look of a round icon button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonLook {
    Chip,
    /// White fill with a dark icon: the chosen item, an open sheet.
    Selected,
}

/// A round icon button. `diameter` is 44 for primary controls, 34-36 in
/// panels and 28 in card headers. Tab stops at it and Enter or Space
/// press it; `.disabled(true)` ([`Pressable`]) switches it off.
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: impl Into<Icon>,
    diameter: f32,
    look: ButtonLook,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let p = pal(cx);
    let selected = look == ButtonLook::Selected;
    let icon: Icon = icon.into();
    let icon = if diameter >= 32.0 {
        icon.with_size(px(if diameter >= 40.0 { 18.0 } else { 16.0 }))
    } else {
        icon.small()
    };
    div()
        .id(id)
        .size(px(diameter))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .when(selected, |d| d.bg(p.pure_white))
        .when(!selected, |d| d.bg(p.chip).hover(|s| s.bg(p.chip_hover)))
        .child(icon.text_color(if selected { p.ground } else { p.icon }))
        .on_click(move |_, window, cx| on_click(window, cx))
        .key_stop(cx)
}

/// A square, borderless icon button for the dock and the top bar: quiet
/// until hovered, filled while `on` (the active tool, an open pane). Tab
/// stops at it and Enter or Space press it; `.disabled(true)`
/// ([`Pressable`]) switches it off.
pub fn tool_button(
    id: impl Into<ElementId>,
    icon: impl Into<Icon>,
    on: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let p = pal(cx);
    let icon: Icon = icon.into();
    div()
        .id(id)
        .size(px(34.0))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(9.0))
        .cursor_pointer()
        .when(on, |d| d.bg(p.chip_hover))
        .hover(|s| s.bg(p.chip_hover))
        .child(
            icon.with_size(px(16.0))
                .text_color(if on { p.ink } else { p.icon }),
        )
        .on_click(move |_, window, cx| on_click(window, cx))
        .key_stop(cx)
}

/// A thin vertical rule between groups of dock or toolbar controls.
pub fn toolbar_divider(cx: &App) -> Div {
    div()
        .w(px(1.0))
        .h(px(22.0))
        .flex_none()
        .bg(pal(cx).bar_track)
}

/// An icon by name, for [`icon_button`].
pub fn icon(name: IconName) -> Icon {
    Icon::new(name)
}
