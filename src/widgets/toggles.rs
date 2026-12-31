//! [`switch_row`] and [`Segmented`].

use std::rc::Rc;

use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme, Sizable, Size};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{row_label, ChangeHandler};
use crate::corners::{Skin, Skinned};
use crate::debug::{Mark, Marked};
use crate::focus::{self, DISABLED_OPACITY, RING_W};
use crate::help::{Help, HelpExt};
use crate::motion;
use crate::rich_text::RichText;
use crate::theme::{self, accent, fade, pal, pt};
use crate::transition::{probe, Kind, Look};

/// gpui-component's switch comes in three fixed sizes. The one nearest a
/// row of the live density at the interface scale: small in compact
/// panels and at small scales, large from about 115%.
fn switch_size(cx: &App) -> Size {
    let t = theme::tokens(cx);
    // the medium switch is 20 pt tall, made for the comfortable row
    let wanted = 20.0 * t.text_scale * t.metrics.row_h / theme::Metrics::COMFORTABLE.row_h;
    if wanted <= 17.0 {
        Size::Small
    } else if wanted >= 23.0 {
        Size::Large
    } else {
        Size::Medium
    }
}

/// What a switch is made of, for a view transition: its track, and the
/// handle 2 points inside it at the end it rests at.
fn switch_looks(on: bool, cx: &App) -> impl FnOnce(Bounds<Pixels>) -> Vec<(Bounds<Pixels>, Look)> {
    let p = pal(cx);
    let track = if on { accent(cx) } else { p.switch_off };
    let handle = Rgba::from(cx.theme().switch_thumb);
    move |bounds| {
        let d = bounds.size.height - px(4.0);
        let x = if on {
            bounds.right() - px(2.0) - d
        } else {
            bounds.left() + px(2.0)
        };
        let round = f32::from(bounds.size.height) * 0.5;
        vec![
            (bounds, Look::own(Kind::Track, round, track)),
            (
                Bounds::new(point(x, bounds.top() + px(2.0)), size(d, d)),
                Look::own(Kind::Handle, round, handle),
            ),
        ]
    }
}

/// A label and a switch.
pub fn switch_row(
    id: impl Into<ElementId>,
    label: impl Into<RichText>,
    on: bool,
    on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let label: RichText = label.into();
    let words = label.plain_text();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(theme::sizes(cx).space_m)
        .h(theme::sizes(cx).row_h)
        .child(row_label(label, cx))
        .child(probe(
            Switch::new(id)
                .with_size(switch_size(cx))
                .checked(on)
                // the name the tests, the driver and a screen reader ask for
                .accessibility_label(words)
                .color(accent(cx))
                .on_click(move |v: &bool, window, cx| on_change(*v, window, cx)),
            switch_looks(on, cx),
        ))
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
    /// Item height in design points; `None` is the metrics' `segment_h`.
    height: Option<f32>,
    /// On the toolbar: sized to its tool buttons and drawn at 100%
    /// whatever the interface scale, as the bar is.
    in_toolbar: bool,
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
            height: None,
            in_toolbar: false,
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

    /// Item height in design points, which grow with the interface scale
    /// (36 in a top bar). Left alone, items are the metrics' `segment_h`:
    /// 32 in comfortable panels, 24 in compact ones.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Size the items to the toolbar's tool buttons and draw at 100%
    /// whatever the interface scale: the bar's height is one the panel
    /// layout counts on.
    pub(crate) fn in_toolbar(mut self) -> Self {
        self.in_toolbar = true;
        self
    }

    /// Size to the labels instead of filling the row.
    pub fn compact(mut self) -> Self {
        self.fill_width = false;
        self
    }

    /// Called with the value the user chose.
    pub fn on_change(mut self, f: impl Fn(T, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl<T: Copy + PartialEq + 'static> RenderOnce for Segmented<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        let t = theme::tokens(cx);
        let scale = if self.in_toolbar { 1.0 } else { t.text_scale };
        let s = t.metrics.at(scale);
        let h = match self.height {
            Some(h) => px((h * scale).round()),
            // on the bar, a little under the tool buttons beside it
            None if self.in_toolbar => s.control_h - px(6.0),
            None => s.segment_h,
        };
        let disabled = self.disabled;
        let chosen = self.options.iter().position(|(v, _)| *v == self.value);
        let values: Vec<T> = self.options.iter().map(|(v, _)| *v).collect();
        let on_key = self.on_change.clone();
        let mut row = div()
            .id(self.id.clone())
            .flex()
            // the 2 px around the segments is the focus ring's border, as
            // wide at every density and scale
            .border(px(RING_W))
            .border_color(transparent_black())
            .gap(s.space_xxs)
            .skin(Skin::new(s.r_group).fill(p.track).shell(Kind::Body), cx)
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
                    .h(h)
                    .px(s.control_pad)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(self.fill_width, |d| d.flex_1())
                    .skin(
                        Skin::new(s.r_control)
                            .fill(fade(p.segment_on, t))
                            .when(!disabled && !on, |s| s.hover(p.chip_hover))
                            .when(on, |s| s.shell(Kind::Fill)),
                        cx,
                    )
                    .text_size(pt(theme::TEXT_SMALL, cx))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(motion::mix(p.ink_2, p.ink, t))
                    .when(!disabled, |d| {
                        d.cursor_pointer().on_click(move |_, window, cx| {
                            if let Some(f) = &f {
                                if !on {
                                    f(v, window, cx);
                                }
                            }
                        })
                    })
                    .mark(
                        Mark::new(Role::RadioButton, label.clone())
                            .selected(on)
                            .disabled(disabled),
                    )
                    .child(label),
            );
        }
        row
    }
}
