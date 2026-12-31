//! A primary button and a menu of related actions.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::A11yDisabledExt;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::{ElementExt, Icon, IconName, Selectable, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::buttons::primary_action;
use crate::bind::PressHandler;
use crate::corners::{Skin, Skinned};
use crate::debug::{Mark, Marked};
use crate::focus::{Pressable, RING_W};
use crate::motion::child_id;
use crate::rich_text::RichText;
use crate::theme;
use crate::transition::{probe, Kind, Look};
use crate::window_frame;

type Action = Rc<dyn Fn(&mut Window, &mut App)>;

/// A [`primary_button`](super::primary_button) with a separate menu button on its right.
/// Each half is a Tab stop. Choosing an item runs it once and leaves the primary action alone.
///
/// ```
/// use gpui_glass::widgets::SplitButton;
///
/// let save = SplitButton::new("save", "Save", |_, _| { /* save */ })
///     .item("Save as...", |_, _| { /* choose a file */ })
///     .item("Save all", |_, _| { /* save all files */ });
/// ```
#[derive(IntoElement)]
pub struct SplitButton {
    id: ElementId,
    label: RichText,
    primary: PressHandler,
    items: Vec<(SharedString, Action)>,
    icon: Icon,
    menu_label: Option<SharedString>,
    disabled: bool,
}

impl SplitButton {
    /// Set the label and primary action. With no menu items this renders a regular primary button.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<RichText>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            primary: Box::new(on_click),
            items: Vec::new(),
            icon: IconName::ChevronDown.into(),
            menu_label: None,
            disabled: false,
        }
    }

    /// Append an alternative action to the menu, in display order.
    pub fn item(
        mut self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.items.push((label.into(), Rc::new(on_click)));
        self
    }

    /// Replace the down chevron with another icon.
    pub fn menu_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = icon.into();
        self
    }

    /// Name the menu button for accessibility and tests. Defaults to "More options for {label}".
    pub fn menu_label(mut self, label: impl Into<SharedString>) -> Self {
        self.menu_label = Some(label.into());
        self
    }

    /// Dim both halves and remove them from pointer and keyboard interaction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for SplitButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let words = self.label.plain_text();
        let whole = self.items.is_empty();
        // the halves meet in a straight line
        let (round, square) = (theme::sizes(cx).r_group, px(0.0));
        let inner = if whole { round } else { square };
        let halves = |left: Pixels, right: Pixels| Corners {
            top_left: left,
            top_right: right,
            bottom_right: right,
            bottom_left: left,
        };
        let primary = primary_action(
            self.id.clone(),
            self.label,
            halves(round, inner),
            self.primary,
            self.disabled,
            whole,
            cx,
        )
        .role(Role::Button)
        .aria_label(words.clone())
        .a11y_disabled(self.disabled);
        if whole {
            return primary.into_any_element();
        }

        let tokens = theme::tokens(cx);
        let s = tokens.sizes();
        let (fill, ink) = tokens.primary_button_colors();
        // The dropdown clamps its position to the window. Choose the side first so a
        // menu near the bottom doesn't slide back over the button that opened it.
        let bounds = window.use_keyed_state(child_id(&self.id, "bounds"), cx, |_, _| {
            Cell::<Bounds<Pixels>>::default()
        });
        let last = bounds.read(cx).get();
        let below = window_frame::content(window, cx).bottom() - last.bottom();
        // Allow two rem per menu row including its gap, plus padding and the window margin.
        let needed = window.rem_size() * (2.0 * self.items.len() as f32 + 1.5);
        let anchor = if below < needed && last.top() > below {
            Anchor::BottomRight
        } else {
            Anchor::TopRight
        };
        let trigger = MenuTrigger {
            base: div()
                .id(child_id(&self.id, "menu"))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(s.control_h)
                .on_prepaint(move |rect, _, cx| bounds.read(cx).set(rect))
                .cursor_pointer()
                .key_stop_ring(tokens.palette.ink)
                .skin(Skin::new(halves(square, round)).fill(fill), cx)
                .child(self.icon.with_size(tokens.scaled(16.0)).text_color(ink))
                // Keep the divider inside the hit target, including the ring's border.
                .child(
                    div()
                        .absolute()
                        .left(px(-RING_W))
                        .w(px(1.0))
                        .h(s.control_h * 0.6)
                        .bg(theme::fade(ink, 0.3)),
                ),
            label: self
                .menu_label
                .unwrap_or_else(|| format!("More options for {words}").into()),
            disabled: self.disabled,
            open: false,
        };
        // A dropdown listens on the parent of its trigger. Omit that listener entirely while disabled.
        let menu = if self.disabled {
            trigger.into_any_element()
        } else {
            trigger
                .dropdown_menu_with_anchor(anchor, move |mut menu, _, _| {
                    for (label, action) in &self.items {
                        let action = action.clone();
                        menu = menu.item(
                            PopupMenuItem::new(label.clone())
                                .on_click(move |_, window, cx| action(window, cx)),
                        );
                    }
                    menu.scrollable(true)
                })
                .into_any_element()
        };
        let halves = div().flex().flex_none().child(primary).child(menu);
        let look = Look::own(Kind::Body, tokens.corners.radius(s.r_group).into(), fill);
        // the row can be stretched by a column; the two halves are not
        div()
            .flex()
            .flex_none()
            .h(s.control_h)
            .child(probe(halves, move |bounds| vec![(bounds, look)]))
            .into_any_element()
    }
}

/// Let the standard dropdown manage focus, dismissal and the open state of a glass button.
#[derive(IntoElement)]
struct MenuTrigger {
    base: Stateful<Div>,
    label: SharedString,
    disabled: bool,
    open: bool,
}

impl DropdownMenu for MenuTrigger {}

impl Styled for MenuTrigger {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl InteractiveElement for MenuTrigger {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl Selectable for MenuTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for MenuTrigger {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.base
            .role(Role::Button)
            .aria_label(self.label.clone())
            .aria_expanded(self.open)
            .mark(
                Mark::button(self.label)
                    .expanded(self.open)
                    .disabled(self.disabled),
            )
            .when(self.open, |d| d.opacity(0.8))
            .when(!self.open && !self.disabled, |d| {
                d.hover(|s| s.opacity(0.9))
            })
            .disabled(self.disabled)
            .a11y_disabled(self.disabled)
    }
}
