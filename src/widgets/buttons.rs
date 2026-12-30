//! Buttons: chips, round icon buttons, toolbar buttons and their divider.

use gpui_kit::component::{Icon, IconName, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::corners::{Skin, Skinned};
use crate::debug::{Mark, Marked};
use crate::focus::{Pressable, RING_W};
use crate::rich_text::RichText;
use crate::theme::{self, pal, pt};
use crate::transition::{Kind, Shelled};

/// A small pill-shaped text button. Tab stops at it and Enter or Space
/// press it; `.disabled(true)` ([`Pressable`]) switches it off.
pub fn chip_button(
    id: impl Into<ElementId>,
    label: impl Into<RichText>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let p = pal(cx);
    let label: RichText = label.into();
    let words = label.plain_text();
    let s = theme::sizes(cx);
    div()
        .id(id)
        .h(s.button_h)
        // with the focus ring's border, `button_pad` from the edge
        .px(s.button_pad - px(RING_W))
        .flex()
        .items_center()
        .rounded(s.button_h * 0.5)
        .bg(p.chip)
        .hover(|s| s.bg(p.chip_hover))
        .cursor_pointer()
        .text_size(pt(theme::TEXT_SMALL, cx))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.ink_2)
        .shell(Kind::Body, px(RING_W))
        .child(label)
        .mark(Mark::button(words))
        .on_click(move |_, window, cx| on_click(window, cx))
        .key_stop(cx)
}

/// The button for the one thing a panel or a bar is there to do (Run,
/// Save, Export): filled with the primary button color, so there should be one in
/// sight. Tab stops at it and Enter or Space press it; `.disabled(true)`
/// ([`Pressable`]) switches it off.
pub fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<RichText>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let corners = Corners::all(theme::sizes(cx).r_group);
    primary_action(id.into(), label.into(), corners, on_click, false, true, cx)
}

/// [`primary_button`]. `whole` is off for one half of a split button,
/// which is one shape to a view transition only together with the other.
pub(super) fn primary_action(
    id: ElementId,
    label: RichText,
    radii: Corners<Pixels>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    disabled: bool,
    whole: bool,
    cx: &App,
) -> Stateful<Div> {
    let tokens = theme::tokens(cx);
    let s = tokens.sizes();
    let (fill, ink) = tokens.primary_button_colors();
    let words = label.plain_text();
    div()
        .id(id)
        .h(s.control_h)
        .px(theme::scaled(16.0, cx) - px(RING_W))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(s.space_m)
        .key_stop_ring(tokens.palette.ink)
        .skin(
            Skin::new(radii)
                .fill(fill)
                .when(whole, |s| s.shell(Kind::Body)),
            cx,
        )
        .when(!disabled, |d| d.hover(|s| s.opacity(0.9)))
        .cursor_pointer()
        .text_size(pt(theme::TEXT_BODY, cx))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .child(label)
        .mark(Mark::button(words).disabled(disabled))
        .on_click(move |_, window, cx| on_click(window, cx))
        .disabled(disabled)
}

/// Look of a round icon button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonLook {
    Chip,
    /// White fill with a dark icon: the chosen item, an open sheet.
    Selected,
}

/// A round icon button. `diameter` is in design points, which grow with
/// the interface scale: 44 for primary controls, 34-36 in panels and 28
/// in card headers. For one that also follows the density, pass a metric:
/// `theme::tokens(cx).metrics.button_h`. Tab stops at it and Enter or
/// Space press it; `.disabled(true)` ([`Pressable`]) switches it off.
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
        icon.with_size(theme::scaled(
            if diameter >= 40.0 { 18.0 } else { 16.0 },
            cx,
        ))
    } else {
        icon.small()
    };
    let id: ElementId = id.into();
    // an icon has no words: the button is named by its id
    let mark = Mark::button(id.to_string()).selected(selected);
    div()
        .id(id)
        .size(theme::scaled(diameter, cx))
        .flex()
        // round whatever the row's room: a squeezed row does not flatten it
        .flex_none()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .when(selected, |d| d.bg(p.pure_white))
        .when(!selected, |d| d.bg(p.chip).hover(|s| s.bg(p.chip_hover)))
        .shell(Kind::Body, px(RING_W))
        .child(icon.text_color(if selected { p.ground } else { p.icon }))
        .mark(mark)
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
    let s = theme::sizes(cx);
    let icon: Icon = icon.into();
    let id: ElementId = id.into();
    // an icon has no words: the button is named by its id
    let mark = Mark::button(id.to_string()).selected(on);
    div()
        .id(id)
        .size(s.control_h)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .key_stop(cx)
        .skin(
            Skin::new(s.r_group)
                .when(on, |s| s.fill(p.chip_hover))
                .hover(p.chip_hover)
                .shell(Kind::Body),
            cx,
        )
        .cursor_pointer()
        .child(
            icon.with_size(theme::scaled(16.0, cx))
                .text_color(if on { p.ink } else { p.icon }),
        )
        .mark(mark)
        .on_click(move |_, window, cx| on_click(window, cx))
}

/// A thin vertical rule between groups of dock or toolbar controls.
pub fn toolbar_divider(cx: &App) -> Div {
    div()
        .w(px(1.0))
        .h((theme::sizes(cx).control_h * 0.65).round())
        .flex_none()
        .bg(pal(cx).bar_track)
}

/// An icon by name, for [`icon_button`].
pub fn icon(name: IconName) -> Icon {
    Icon::new(name)
}
