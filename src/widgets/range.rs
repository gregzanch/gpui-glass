//! The two handles and draggable window shared with the plot navigator.
use super::{ChangeHandler, SliderSpec};
use crate::debug::{Mark, Marked};
use crate::drag::{self, Rect};
use crate::theme::{accent, fade, pal, pt};
use crate::transition::{probe, Kind, Look};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::rc::Rc;

/// Two endpoints on a linear or logarithmic rail. Drag the fill to move
/// the interval, or use Left/Right for the low end, Shift for the high end.
#[derive(IntoElement)]
pub struct RangeSlider {
    id: ElementId,
    label: SharedString,
    range: [f64; 2],
    spec: SliderSpec,
    change: Option<ChangeHandler<[f64; 2]>>,
    overview: Option<AnyElement>,
    minimum: f64,
}

impl RangeSlider {
    /// `range` and `spec` are in data units. Invalid domains are inert.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        range: [f64; 2],
        spec: SliderSpec,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            range,
            spec,
            change: None,
            overview: None,
            minimum: 0.,
        }
    }
    /// Report ordered endpoints, snapped and clamped to the rail.
    pub fn on_change(mut self, f: impl Fn([f64; 2], &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }
    pub(crate) fn overview(mut self, overview: AnyElement, minimum: f64) -> Self {
        self.overview = Some(overview);
        self.minimum = minimum;
        self
    }
}

fn adjusted(
    spec: &SliderSpec,
    mut values: [f64; 2],
    end: usize,
    value: f64,
    minimum: f64,
) -> [f64; 2] {
    if end == 0 {
        values[0] = value.clamp(spec.min, (values[1] - minimum).max(spec.min));
    } else {
        values[1] = value.clamp((values[0] + minimum).min(spec.max), spec.max);
    }
    values
}

impl RenderOnce for RangeSlider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            label,
            mut range,
            mut spec,
            change,
            overview,
            minimum,
        } = self;
        spec.step = spec.step.filter(|v| v.is_finite() && *v > 0.);
        let p = pal(cx);
        let a = accent(cx);
        if !((spec.max - spec.min).is_finite()
            && spec.min < spec.max
            && (!spec.logarithmic || spec.min > 0.)
            && range.iter().all(|v| v.is_finite()))
        {
            return div()
                .text_color(p.muted)
                .child("Invalid range")
                .into_any_element();
        }
        range.sort_by(f64::total_cmp);
        let min = minimum.clamp(0., spec.max - spec.min);
        range[0] = range[0].clamp(spec.min, (spec.max - min).max(spec.min));
        range[1] = range[1].clamp((range[0] + min).min(spec.max), spec.max);
        let t = range.map(|v| spec.fraction_of(v));
        let value = format!("{} … {}", (spec.format)(range[0]), (spec.format)(range[1]));
        let nav = overview.is_some();
        let padding = if nav { px(0.) } else { pt(7., cx) };
        let rail = move |b: Rect| {
            (
                b.left() + padding,
                (b.size.width - padding * 2.).max(px(1.)),
            )
        };
        let enabled = change.is_some();
        let key_change = change.clone();
        let key_spec = spec.clone();
        let canvas = drag::surface(
            &id,
            window,
            cx,
            move |b, grip, w, _| {
                let (left, width) = rail(b);
                let [lo, hi] = t.map(|t| left + width * t);
                let y = b.center().y;
                if nav {
                    for (start, end) in [(left, lo), (hi, b.right())] {
                        w.paint_quad(fill(
                            Bounds::from_corners(point(start, b.top()), point(end, b.bottom())),
                            fade(p.ground, 0.65),
                        ));
                    }
                    w.paint_quad(
                        fill(
                            Bounds::from_corners(point(lo, b.top()), point(hi, b.bottom())),
                            fade(a, 0.16 + 0.1 * grip),
                        )
                        .border_widths(px(1.))
                        .border_color(a),
                    );
                    for x in [lo, hi] {
                        w.paint_quad(
                            fill(
                                Bounds::new(point(x - px(3.), y - px(8.)), size(px(6.), px(16.))),
                                a,
                            )
                            .corner_radii(px(3.)),
                        );
                    }
                } else {
                    for (x, len, color) in [(left, width, p.track), (lo, hi - lo, a)] {
                        w.paint_quad(fill(
                            Bounds::new(point(x, y - px(1.)), size(len, px(2.))),
                            color,
                        ));
                    }
                    for x in [lo, hi] {
                        drag::dot(w, point(x, y), 5. + grip, p.pure_white);
                    }
                }
            },
            move |e, b, w, cx| {
                let change = change.clone()?;
                let (left, width) = rail(b);
                let start = ((e.position.x - left) / width).clamp(0., 1.);
                let end = usize::from(start >= (t[0] + t[1]) * 0.5);
                let pan = start > t[0] && start < t[1] && width * (start - t[end]).abs() > px(7.);
                let spec = spec.clone();
                let action: drag::Move = Rc::new(move |pos, b, w, cx| {
                    let (left, width) = rail(b);
                    let x = ((pos.x - left) / width).clamp(0., 1.);
                    let next = if pan {
                        let d = (x - start).clamp(-t[0], 1. - t[1]);
                        t.map(|v| spec.value_at(v + d).clamp(spec.min, spec.max))
                    } else {
                        adjusted(&spec, range, end, spec.value_at(x), min)
                    };
                    if next.iter().all(|x| x.is_finite()) && next[1] - next[0] >= min {
                        change(next, w, cx);
                    }
                });
                if !pan {
                    action(e.position, b, w, cx);
                }
                Some(action)
            },
        );
        // what a view transition moves of it
        let looks = move |b: Rect| {
            let (left, width) = rail(b);
            let [lo, hi] = t.map(|t| left + width * t);
            let y = b.center().y;
            let bar = |x: Pixels, w: Pixels| Bounds::new(point(x, y - px(1.)), size(w, px(2.)));
            let dot = |x| Bounds::centered_at(point(x, y), size(px(10.), px(10.)));
            vec![
                (bar(left, width), Look::own(Kind::Track, 1., p.track)),
                (bar(lo, hi - lo), Look::own(Kind::Fill, 1., a)),
                (dot(lo), Look::own(Kind::Handle, 5., p.pure_white)),
                (dot(hi), Look::own(Kind::Handle, 5., p.pure_white)),
            ]
        };
        let canvas = if nav {
            canvas.into_any_element()
        } else {
            probe(canvas, looks)
        };
        let header = (!nav).then(|| {
            div()
                .flex()
                .justify_between()
                .text_color(p.ink_2)
                .text_size(pt(12., cx))
                .child(label.clone())
                .child(
                    div()
                        .font_family(crate::theme::FONT_MONO)
                        .child(value.clone()),
                )
        });
        div()
            .id(id)
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(5.))
            .border_1()
            .border_color(transparent_black())
            .debug_selector(move || {
                if nav {
                    "plot-navigator".into()
                } else {
                    "range-slider".into()
                }
            })
            .mark(
                Mark::new(Role::Slider, label)
                    .value(value)
                    .disabled(!enabled),
            )
            .when(enabled, |d| {
                d.tab_index(0)
                    .focus_visible(move |s| s.border_color(a))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_key_down(move |e, w, cx| {
                        let direction = match e.keystroke.key.as_str() {
                            "left" => -1.,
                            "right" => 1.,
                            _ => return,
                        };
                        let end = usize::from(e.keystroke.modifiers.shift);
                        let v = match key_spec.step.filter(|s| s.is_finite() && *s > 0.) {
                            Some(step) => range[end] + direction * step,
                            None => key_spec.value_at(t[end] + direction as f32 * 0.01),
                        };
                        if let Some(change) = &key_change {
                            change(adjusted(&key_spec, range, end, v, min), w, cx);
                        }
                        cx.stop_propagation();
                    })
            })
            .children(header)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(pt(if nav { 48. } else { 24. }, cx))
                    .overflow_hidden()
                    .children(overview)
                    .child(div().absolute().inset_0().child(canvas)),
            )
            .into_any_element()
    }
}
