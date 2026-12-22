//! [`switch_row`] and [`Segmented`].

use std::rc::Rc;

use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{row_label, ChangeHandler};
use crate::focus::{self, DISABLED_OPACITY, RING_W};
use crate::help::{Help, HelpExt};
use crate::motion;
use crate::theme::{self, accent, fade, pal, pt};

/// A label and a switch.
pub fn switch_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(30.0))
        .child(row_label(label.into(), cx))
        .child(
            Switch::new(id)
                .checked(on)
                .color(accent(cx))
                .on_click(move |v: &bool, window, cx| on_change(*v, window, cx)),
        )
}

/// A segmented control: one of a few values, the chosen one in white.
/// Tab stops at the control as a whole; Left and Right (or Up and Down)
/// move the choice, Home and End jump to its ends. The chosen fill fades
/// from the old segment to the new.
#[derive(IntoElement)]
pub struct Segmented<T: Copy + PartialEq + 'static> {
    id: ElementId,
    value: T,
    options: Vec<(T, SharedString)>,
    height: f32,
    fill_width: bool,
    on_change: Option<ChangeHandler<T>>,
    help: Option<Help>,
    disabled: bool,
}

/// The option an arrow key moves a segmented control to: `key` pressed
/// with option `current` chosen out of `count`. The ends do not wrap, and
/// with nothing chosen a key enters from its own end.
pub fn segment_for_key(key: &str, current: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let next = match (key, current) {
        ("home", _) | ("right" | "down", None) => 0,
        ("end", _) | ("left" | "up", None) => last,
        ("left" | "up", Some(i)) => i.saturating_sub(1),
        ("right" | "down", Some(i)) => (i + 1).min(last),
        _ => return None,
    };
    (Some(next) != current).then_some(next)
}

impl<T: Copy + PartialEq + 'static> Segmented<T> {
    pub fn new(id: impl Into<ElementId>, value: T, options: &[(T, &str)]) -> Self {
        Segmented {
            id: id.into(),
            value,
            options: options
                .iter()
                .map(|(v, l)| (*v, SharedString::from(l.to_string())))
                .collect(),
            height: 32.0,
            fill_width: true,
            on_change: None,
            help: None,
            disabled: false,
        }
    }

    /// Dim the control and take no input; Tab passes it by.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Show `help` when the pointer rests on the control: for one that has
    /// no label of its own to carry it.
    pub fn help(mut self, help: Help) -> Self {
        self.help = Some(help);
        self
    }

    /// Item height in points (32 in panels, 36 in the top bar).
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Size to the labels instead of filling the row.
    pub fn compact(mut self) -> Self {
        self.fill_width = false;
        self
    }

    pub fn on_change(mut self, f: impl Fn(T, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl<T: Copy + PartialEq + 'static> RenderOnce for Segmented<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        let h = self.height;
        let disabled = self.disabled;
        let chosen = self.options.iter().position(|(v, _)| *v == self.value);
        let values: Vec<T> = self.options.iter().map(|(v, _)| *v).collect();
        let on_key = self.on_change.clone();
        let mut row = div()
            .id(self.id.clone())
            .flex()
            // the 2 px around the segments is the focus ring's border
            .border(px(RING_W))
            .border_color(transparent_black())
            .gap(px(2.0))
            .rounded(px(9.0))
            .bg(p.track)
            .when(self.fill_width, |d| d.w_full())
            .when(disabled, |d| d.opacity(DISABLED_OPACITY))
            .when(!disabled, |d| {
                d.tab_index(0)
                    // a press does not take the keyboard from where it is
                    .on_any_mouse_down(|_, window, _| window.prevent_default())
                    .focus_visible(|s| s.border_color(focus::ring_color(cx)))
                    .on_key_down(move |e: &KeyDownEvent, window, cx| {
                        if e.keystroke.modifiers.modified() {
                            return;
                        }
                        let key = e.keystroke.key.as_str();
                        if !matches!(key, "left" | "right" | "up" | "down" | "home" | "end") {
                            return;
                        }
                        // the arrows are the control's own, even at an end
                        cx.stop_propagation();
                        if let (Some(i), Some(f)) =
                            (segment_for_key(key, chosen, values.len()), &on_key)
                        {
                            f(values[i], window, cx);
                        }
                    })
            })
            .when_some(self.help, |d, help| d.help(help));
        for (i, (v, label)) in self.options.into_iter().enumerate() {
            let on = v == self.value;
            let f = self.on_change.clone();
            // 1 while chosen, 0 otherwise, eased: the fill fades across
            let t = motion::eased_flag(
                ElementId::NamedChild(
                    std::sync::Arc::new(self.id.clone()),
                    format!("on-{i}").into(),
                ),
                on,
                window,
                cx,
            );
            row = row.child(
                div()
                    .id(i)
                    .h(px(h))
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(self.fill_width, |d| d.flex_1())
                    .rounded(px(7.0))
                    .text_size(pt(theme::TEXT_SMALL, cx))
                    .font_weight(FontWeight::MEDIUM)
                    .bg(fade(p.segment_on, t))
                    .text_color(motion::mix(p.ink_2, p.ink, t))
                    .when(!disabled, |d| {
                        d.cursor_pointer()
                            .when(!on, |d| d.hover(|s| s.bg(p.chip_hover)))
                            .on_click(move |_, window, cx| {
                                if let Some(f) = &f {
                                    if !on {
                                        f(v, window, cx);
                                    }
                                }
                            })
                    })
                    .child(label),
            );
        }
        row
    }
}
