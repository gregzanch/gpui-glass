//! [`SliderRow`] and its rail.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{
    help_label, row_label, value_readout, ChangeHandler, EditHandler, Expressions, Readout, Scrub,
    ScrubTarget, SliderEdit, SliderSpec,
};
use crate::debug::{Mark, Marked};
use crate::focus::DISABLED_OPACITY;
use crate::help::Help;
use crate::motion::Tween;
use crate::rich_text::RichText;
use crate::theme::{self, accent, fade, pal, pt};
use crate::transition::{note, Kind, Look};

/// A labeled slider with a typed-value readout.
#[derive(IntoElement)]
pub struct SliderRow {
    id: ElementId,
    label: RichText,
    value: f64,
    spec: SliderSpec,
    expressions: Expressions,
    on_change: Option<EditHandler>,
    help: Option<Help>,
    disabled: bool,
}

impl SliderRow {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<RichText>,
        value: f64,
        spec: SliderSpec,
    ) -> Self {
        SliderRow {
            id: id.into(),
            label: label.into(),
            value,
            spec,
            expressions: Expressions::default(),
            on_change: None,
            help: None,
            disabled: false,
        }
    }

    /// Keep `=expressions`, with the one kept now (if any): the crate's
    /// own language ([`expr`](crate::expr)) with the workspace variables
    /// ([`variables`](crate::variables)) and the field's unit. While it
    /// holds one the value cannot be dragged, only typed over, and it
    /// follows the variables it uses: each new value goes to `on_change`.
    ///
    /// The app keeps the text beside the value;
    /// [`SliderEdit::store`] writes both. Without this a typed expression
    /// gives its value once and is not kept.
    pub fn formula(mut self, current: Option<String>) -> Self {
        self.expressions = Expressions {
            current,
            parse: None,
            kept: true,
        };
        self
    }

    /// Read `=expressions` with a language of the app's own, with the one
    /// currently kept (if any). For the crate's see [`formula`](Self::formula).
    pub fn expression(
        mut self,
        current: Option<String>,
        parse: impl Fn(&str) -> Result<f64, String> + 'static,
    ) -> Self {
        self.expressions = Expressions {
            current,
            parse: Some(Rc::new(parse)),
            kept: true,
        };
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
        let formula = self.expressions.ready(
            &self.id,
            self.value,
            &self.spec,
            self.on_change.as_ref(),
            window,
            cx,
        );
        // an expression gives the value: there is nothing to drag
        let locked = formula.current().is_some();
        let shown = if locked {
            format!("= {}", (self.spec.format)(self.value))
        } else {
            (self.spec.format)(self.value)
        };
        if self.disabled {
            // the same row with nothing to press: no editor, no tab stop
            let s = theme::sizes(cx);
            return div()
                .flex()
                .flex_col()
                .gap(s.space_xxs)
                .opacity(DISABLED_OPACITY)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(s.space_m)
                        .h(s.label_h)
                        .child(row_label(self.label.clone(), cx))
                        .child(
                            div()
                                .font_family(theme::FONT_MONO)
                                .text_size(pt(theme::TEXT_BODY, cx))
                                .text_color(pal(cx).ink)
                                .child(shown.clone()),
                        ),
                )
                .child(marked_rail(
                    Mark::new(Role::Slider, self.label.plain_text())
                        .id(self.id.clone())
                        .value(shown.clone())
                        .numeric(self.value)
                        .disabled(true),
                    rail_canvas(
                        ElementId::NamedChild(std::sync::Arc::new(self.id), "rail".into()),
                        self.value,
                        self.spec,
                        None,
                        false,
                        window,
                        cx,
                    ),
                ))
                .into_any_element();
        }
        let edit_text = formula
            .current()
            .map_or_else(|| self.spec.edit_text(self.value), str::to_string);
        let commit = {
            let spec = self.spec.clone();
            let shown = self.value;
            let formula = formula.clone();
            let f = self.on_change.clone();
            Rc::new(move |text: &str, window: &mut Window, cx: &mut App| {
                let edit = formula.commit(text, &spec, shown)?;
                if let Some(f) = &f {
                    f(edit, window, cx);
                }
                Ok(())
            })
        };
        let on_drag = self.on_change.clone().filter(|_| !locked).map(|f| {
            Rc::new(move |v: f64, window: &mut Window, cx: &mut App| {
                f(
                    SliderEdit {
                        value: v,
                        expression: None,
                    },
                    window,
                    cx,
                )
            }) as ChangeHandler<f64>
        });
        let mark = Mark::new(Role::Slider, self.label.plain_text())
            .id(self.id.clone())
            .value(shown.clone())
            .numeric(self.value)
            .disabled(locked);
        let readout = value_readout(
            Readout {
                id: ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "value".into()),
                shown,
                edit_text,
                commit,
            },
            ScrubTarget {
                value: self.value,
                scrub: Scrub::for_slider(&self.spec),
                on_scrub: on_drag.clone(),
                on_click: None,
                text: Some({
                    let spec = self.spec.clone();
                    Rc::new(move |v| spec.edit_text(v))
                }),
                locked,
                double: false,
            },
            &formula,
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
        let s = theme::sizes(cx);
        div()
            .flex()
            .flex_col()
            .gap(s.space_xxs)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(s.space_m)
                    .h(s.label_h)
                    .child(label)
                    .child(readout),
            )
            .child(marked_rail(
                mark,
                div()
                    .when(locked, |d| d.opacity(DISABLED_OPACITY))
                    .child(rail_canvas(
                        ElementId::NamedChild(std::sync::Arc::new(self.id), "rail".into()),
                        self.value,
                        self.spec,
                        on_drag,
                        !locked,
                        window,
                        cx,
                    )),
            ))
            .into_any_element()
    }
}

/// A slider row's rail under the row's mark: a press on the mark's center
/// lands on the middle of the rail.
fn marked_rail(mark: Mark, rail: impl IntoElement) -> Div {
    div().relative().w_full().child(rail).mark(mark)
}

/// Whether a rail is being dragged, and how far its handle's halo has
/// grown toward the hovered size; kept per rail across frames.
struct RailState {
    dragging: bool,
    halo: Tween,
}

/// Just the slider: a 2 pt rail, accent fill and a white handle with a halo.
/// A press jumps to the pointer and drags; a double click resets to the
/// spec's default, if it has one. Its height and its handle are the
/// metrics' `rail_h` and `handle_r`.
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

/// What a rail in `bounds` is made of, with its handle `t` of the way
/// along and not hovered: the shapes a view transition moves.
fn rail_looks(bounds: Bounds<Pixels>, t: f32, cx: &App) -> [(Bounds<Pixels>, Look); 4] {
    let p = pal(cx);
    let r = theme::sizes(cx).handle_r;
    let thick = theme::scaled(2.0, cx).max(px(1.0));
    let width = (bounds.size.width - r * 2.0).max(px(1.0));
    let (left, cy) = (bounds.origin.x + r, bounds.center().y);
    let bar = |w: Pixels| Bounds::new(point(left, cy - thick * 0.5), size(w, thick));
    let circle =
        |r: Pixels| Bounds::centered_at(point(left + width * t, cy), size(r * 2.0, r * 2.0));
    let halo = r + theme::scaled(4.0, cx);
    let look = |kind, radius: Pixels, fill| Look::new(kind, radius.into(), fill);
    [
        (bar(width), look(Kind::Track, thick * 0.5, p.track)),
        (bar(width * t), look(Kind::Fill, thick * 0.5, accent(cx))),
        (circle(halo), look(Kind::Halo, halo, fade(accent(cx), 0.18))),
        (circle(r), look(Kind::Handle, r, p.ink)),
    ]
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
    let rail_h = theme::sizes(cx).rail_h;
    let shapes_of = spec.clone();
    canvas(
        move |bounds, window, cx| {
            // a view transition may be drawing the shapes in the rail's place
            let taken = rail_looks(bounds, shapes_of.fraction_of(value), cx)
                .into_iter()
                .fold(false, |taken, (at, look)| note(at, look) || taken);
            (window.insert_hitbox(bounds, HitboxBehavior::Normal), taken)
        },
        move |bounds, (hitbox, taken), window, cx| {
            let p = pal(cx);
            let handle_r = theme::sizes(cx).handle_r;
            // the rail is 2 pt thick, the halo 4 pt wider than the handle
            let thick = theme::scaled(2.0, cx).max(px(1.0));
            let left = bounds.origin.x + handle_r;
            let width = (bounds.size.width - handle_r * 2.0).max(px(1.0));
            let cy = bounds.center().y;
            let t = spec.fraction_of(value);
            let hx = left + width * t;
            let rail = Bounds::new(point(left, cy - thick * 0.5), size(width, thick));
            if !taken {
                window.paint_quad(fill(rail, p.track).corner_radii(thick * 0.5));
                window.paint_quad(
                    fill(Bounds::new(rail.origin, size(hx - left, thick)), accent(cx))
                        .corner_radii(thick * 0.5),
                );
            }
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
            let halo = handle_r + theme::scaled(4.0, cx) + px(hot_t);
            let circle = |r: Pixels, c: Rgba| {
                fill(
                    Bounds::new(point(hx - r, cy - r), size(r * 2.0, r * 2.0)),
                    c,
                )
                .corner_radii(r)
            };
            if !taken {
                window.paint_quad(circle(halo, fade(accent(cx), 0.18 + 0.10 * hot_t)));
                window.paint_quad(circle(handle_r, p.ink));
            }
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
    .h(rail_h)
}
