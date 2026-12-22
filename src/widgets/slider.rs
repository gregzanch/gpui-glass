//! [`SliderRow`] and its rail.

use std::rc::Rc;

use gpui_kit::*;

use super::{
    commit_text_beside, help_label, row_label, value_readout, ChangeHandler, EditHandler,
    ExprParser, Scrub, ScrubTarget, SliderEdit, SliderSpec,
};
use crate::focus::DISABLED_OPACITY;
use crate::help::Help;
use crate::motion::Tween;
use crate::theme::{self, accent, fade, pal, pt};

/// A labeled slider with a typed-value readout.
#[derive(IntoElement)]
pub struct SliderRow {
    id: ElementId,
    label: SharedString,
    value: f64,
    spec: SliderSpec,
    expression: Option<String>,
    parse: Option<ExprParser>,
    on_change: Option<EditHandler>,
    help: Option<Help>,
    disabled: bool,
}

impl SliderRow {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: f64,
        spec: SliderSpec,
    ) -> Self {
        SliderRow {
            id: id.into(),
            label: label.into(),
            value,
            spec,
            expression: None,
            parse: None,
            on_change: None,
            help: None,
            disabled: false,
        }
    }

    /// Accept `=expressions`, with the one currently kept (if any).
    pub fn expression(
        mut self,
        current: Option<String>,
        parse: impl Fn(&str) -> Result<f64, String> + 'static,
    ) -> Self {
        self.expression = current;
        self.parse = Some(Rc::new(parse));
        self
    }

    /// Dim the row and take no input: the value shows but cannot be
    /// dragged or typed, and Tab passes it by.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Show `help` when the pointer rests on the label.
    pub fn help(mut self, help: Help) -> Self {
        self.help = Some(help);
        self
    }

    /// Called with each change: a drag, a click on the rail, or a typed value.
    pub fn on_change(mut self, f: impl Fn(SliderEdit, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SliderRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = if self.expression.is_some() {
            format!("= {}", (self.spec.format)(self.value))
        } else {
            (self.spec.format)(self.value)
        };
        if self.disabled {
            // the same row with nothing to press: no editor, no tab stop
            return div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .opacity(DISABLED_OPACITY)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .h(px(18.0))
                        .child(row_label(self.label, cx))
                        .child(
                            div()
                                .font_family(theme::FONT_MONO)
                                .text_size(pt(theme::TEXT_BODY, cx))
                                .text_color(pal(cx).ink)
                                .child(shown),
                        ),
                )
                .child(rail_canvas(
                    ElementId::NamedChild(std::sync::Arc::new(self.id), "rail".into()),
                    self.value,
                    self.spec,
                    None,
                    false,
                    window,
                    cx,
                ))
                .into_any_element();
        }
        let edit_text = self
            .expression
            .clone()
            .unwrap_or_else(|| self.spec.edit_text(self.value));
        let commit = {
            let spec = self.spec.clone();
            let shown = self.value;
            let current = self.expression.clone();
            let parse = self.parse.clone();
            let f = self.on_change.clone();
            Rc::new(move |text: &str, window: &mut Window, cx: &mut App| {
                let edit =
                    commit_text_beside(text, &spec, shown, current.as_deref(), parse.as_ref())?;
                if let Some(f) = &f {
                    f(edit, window, cx);
                }
                Ok(())
            })
        };
        // dragging drops a kept expression
        let had_expression = self.expression.is_some();
        let on_drag = self.on_change.clone().map(|f| {
            Rc::new(move |v: f64, window: &mut Window, cx: &mut App| {
                f(
                    SliderEdit {
                        value: v,
                        expression: had_expression.then_some(None),
                    },
                    window,
                    cx,
                )
            }) as ChangeHandler<f64>
        });
        let readout = value_readout(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "value".into()),
            shown,
            edit_text,
            commit,
            ScrubTarget {
                value: self.value,
                scrub: Scrub::for_slider(&self.spec),
                on_scrub: on_drag.clone(),
                on_click: None,
                text: Some({
                    let spec = self.spec.clone();
                    Rc::new(move |v| spec.edit_text(v))
                }),
            },
            window,
            cx,
        );
        let label = match self.help {
            Some(help) => help_label(
                ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "label".into()),
                help,
                cx,
            )
            .into_any_element(),
            None => row_label(self.label.clone(), cx).into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .h(px(18.0))
                    .child(label)
                    .child(readout),
            )
            .child(rail(
                ElementId::NamedChild(std::sync::Arc::new(self.id), "rail".into()),
                self.value,
                self.spec,
                on_drag,
                window,
                cx,
            ))
            .into_any_element()
    }
}

/// Whether a rail is being dragged, and how far its handle's halo has
/// grown toward the hovered size; kept per rail across frames.
struct RailState {
    dragging: bool,
    halo: Tween,
}

/// Just the slider: a 2 px rail, accent fill and a white handle with a halo.
/// A press jumps to the pointer and drags; a double click resets to the
/// spec's default, if it has one.
pub fn rail(
    id: ElementId,
    value: f64,
    spec: SliderSpec,
    on_change: Option<ChangeHandler<f64>>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    rail_canvas(id, value, spec, on_change, true, window, cx)
}

/// [`rail`], or with `enabled` off a rail that only shows the value: no
/// pointer cursor and no halo growing under the pointer.
fn rail_canvas(
    id: ElementId,
    value: f64,
    spec: SliderSpec,
    on_change: Option<ChangeHandler<f64>>,
    enabled: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let state = window.use_keyed_state(id, cx, |_, _| RailState {
        dragging: false,
        halo: Tween::at(0.0),
    });
    const HANDLE_R: f32 = 7.0;
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            let p = pal(cx);
            let left = bounds.origin.x + px(HANDLE_R);
            let width = (bounds.size.width - px(2.0 * HANDLE_R)).max(px(1.0));
            let cy = bounds.center().y;
            let t = spec.fraction_of(value);
            let hx = left + width * t;
            let rail = Bounds::new(point(left, cy - px(1.0)), size(width, px(2.0)));
            window.paint_quad(fill(rail, p.track).corner_radii(px(1.0)));
            window.paint_quad(
                fill(
                    Bounds::new(rail.origin, size(hx - left, px(2.0))),
                    accent(cx),
                )
                .corner_radii(px(1.0)),
            );
            let dragging = state.read(cx).dragging;
            let hot = enabled && (dragging || hitbox.is_hovered(window));
            // the halo eases out to its hovered size and back
            let (now, still) = (cx.background_executor().now(), cx.reduce_motion());
            let (hot_t, moving) = state.update(cx, |s, _| {
                s.halo.step(if hot { 1.0 } else { 0.0 }, now, still)
            });
            if moving {
                window.request_animation_frame();
            }
            let halo = HANDLE_R + 4.0 + hot_t;
            let circle = |r: f32, c: Rgba| {
                fill(
                    Bounds::new(
                        point(hx - px(r), cy - px(r)),
                        size(px(2.0 * r), px(2.0 * r)),
                    ),
                    c,
                )
                .corner_radii(px(r))
            };
            window.paint_quad(circle(halo, fade(accent(cx), 0.18 + 0.10 * hot_t)));
            window.paint_quad(circle(HANDLE_R, p.ink));
            if !enabled {
                return;
            }
            window.set_cursor_style(CursorStyle::PointingHand, &hitbox);

            let Some(on_change) = on_change else {
                return;
            };
            let default = spec.default;
            let value_at = {
                let spec = spec.clone();
                move |x: Pixels| spec.value_at(((x - left) / width) as f32)
            };
            {
                let (state, on_change, value_at, hitbox) = (
                    state.clone(),
                    on_change.clone(),
                    value_at.clone(),
                    hitbox.clone(),
                );
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && e.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        cx.stop_propagation();
                        // a double click puts the default back
                        if let Some(d) = default.filter(|_| e.click_count >= 2) {
                            state.update(cx, |s, _| s.dragging = false);
                            if d != value {
                                on_change(d, window, cx);
                            }
                            return;
                        }
                        state.update(cx, |s, _| s.dragging = true);
                        let v = value_at(e.position.x);
                        if v != value {
                            on_change(v, window, cx);
                        }
                        cx.stop_propagation();
                    }
                });
            }
            {
                let (state, on_change) = (state.clone(), on_change.clone());
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && state.read(cx).dragging {
                        if e.dragging() {
                            on_change(value_at(e.position.x), window, cx);
                        } else {
                            state.update(cx, |s, _| s.dragging = false);
                        }
                    }
                });
            }
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && state.read(cx).dragging {
                    state.update(cx, |s, _| s.dragging = false);
                    window.refresh();
                }
            });
        },
    )
    .w_full()
    .h(px(20.0))
}
