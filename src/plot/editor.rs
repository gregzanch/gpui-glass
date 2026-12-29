//! The plot's right-click menu and the small panels it opens: a trace's
//! style, an annotation, and the plot's own style.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, IconName};
use gpui_kit::*;

use super::axis::AxisScale;
use super::paint::Frame;
use super::series::{LineType, SeriesKind, TraceStyle, LINE_WIDTHS};
use super::state::{
    Annotation, Callout, PlotEditor, PlotState, PlotStyle, Target, DEFAULT_OFFSET, MAX_STEPS,
    MAX_TICKS, TEXT_SIZES,
};
use crate::color_picker::rgb_bytes;
use crate::glass::{dialog_backing, glass};
use crate::theme::{self, pal, pt};
use crate::widgets::{
    self, color_swatch, switch_row, text_row, ButtonLook, Segmented, SliderEdit, SliderRow,
    SliderSpec,
};

/// A series as the app gave it: what "Reset style" goes back to.
#[derive(Clone)]
pub(crate) struct Base {
    pub name: SharedString,
    pub style: TraceStyle,
    /// The color of its turn, when neither the app nor the user names one.
    pub color: Rgba,
}

/// An id under the plot's own, for a part of it that keeps state.
pub(crate) fn part(id: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
}

/// A handler that changes the plot's state with the value it is given.
fn set<T: 'static>(
    state: &Entity<PlotState>,
    f: impl Fn(&mut PlotState, T) + 'static,
) -> impl Fn(T, &mut Window, &mut App) + 'static {
    let state = state.clone();
    move |value, _, cx| {
        state.update(cx, |state, cx| {
            f(state, value);
            cx.notify();
        })
    }
}

/// A menu item that changes the plot's state.
fn item(
    label: impl Into<SharedString>,
    state: &Entity<PlotState>,
    f: impl Fn(&mut PlotState, &mut App) + 'static,
) -> PopupMenuItem {
    let state = state.clone();
    PopupMenuItem::new(label).on_click(move |_, _, cx| {
        state.update(cx, |state, cx| {
            f(state, cx);
            cx.notify();
        })
    })
}

/// The menu for what the last right press landed on.
pub(crate) fn menu(mut menu: PopupMenu, frame: &Rc<Frame>, cx: &mut App) -> PopupMenu {
    let state = &frame.state;
    let locked = state.read(cx).navigation_locked;
    let (target, at) = {
        let live = &state.read(cx).live;
        (live.target.clone(), live.target_at)
    };
    let Some(target) = target else {
        return menu;
    };
    // "x, y" of a point, as the readout writes it: a new callout's words
    let words = {
        let frame = frame.clone();
        move |values: [f64; 2]| -> String {
            let text = |axis: usize| {
                frame.scales[axis]
                    .place(values[axis])
                    .map(|at| frame.value_text(axis, at))
                    .unwrap_or_default()
            };
            format!("{}, {}", text(0), text(1))
        }
    };
    let add_callout = |at_values: [f64; 2], trace: Option<SharedString>| {
        let text = words(at_values);
        item("Add callout", state, move |s, _| {
            s.annotations.push(Annotation::Callout(Callout {
                text: text.clone(),
                at: at_values,
                offset: DEFAULT_OFFSET,
                trace: trace.clone(),
            }));
            s.live.editor = Some((PlotEditor::Annotation(s.annotations.len() - 1), at));
        })
    };
    let fit = {
        let frame = frame.clone();
        item("Fit data", state, move |s, cx| {
            s.reset_view();
            if let Some(link) = &frame.link_x {
                link.update(cx, |link, cx| {
                    link.span = None;
                    cx.notify();
                });
            }
        })
        .disabled(locked)
    };
    let plot_style = item("Plot style\u{2026}", state, move |s, _| {
        s.live.editor = Some((PlotEditor::Plot, at));
    });

    if let (Target::Trace(..) | Target::Well(..), Some(items)) = (&target, &frame.menu_items) {
        menu = items(menu, cx).separator();
    }
    match target {
        Target::Trace(name, sample) => {
            menu = menu.item(PopupMenuItem::label(name.clone()));
            let n = name.clone();
            menu = menu.item(item("Edit style\u{2026}", state, move |s, _| {
                s.live.editor = Some((PlotEditor::Trace(n.clone()), at));
            }));
            menu = menu.item(add_callout(sample, Some(name.clone())));
            let n = name.clone();
            menu = menu.item(item("Hide", state, move |s, _| s.toggle_hidden(&n)));
            menu = menu.separator().item(fit);
        }
        Target::Annotation(index) => {
            menu = menu.item(item("Edit\u{2026}", state, move |s, _| {
                s.live.editor = Some((PlotEditor::Annotation(index), at));
            }));
            menu = menu.item(
                item("Delete", state, move |s, _| {
                    if index < s.annotations.len() {
                        s.annotations.remove(index);
                    }
                    s.live.editor = None;
                })
                .danger(),
            );
        }
        Target::Axis(axis) => {
            let scale = frame.scales[axis];
            for (label, to) in [
                ("Linear", AxisScale::Linear),
                ("Logarithmic", AxisScale::Log),
            ] {
                menu = menu.item(
                    item(label, state, move |s, _| {
                        let a = if axis == 0 { &mut s.x } else { &mut s.y };
                        a.scale = Some(to);
                    })
                    .checked(scale == to),
                );
            }
            let frame_ = frame.clone();
            menu = menu.separator().item(
                item(
                    if axis == 0 {
                        "Fit x axis"
                    } else {
                        "Fit y axis"
                    },
                    state,
                    move |s, cx| match (&frame_.link_x, axis) {
                        (Some(link), 0) => link.update(cx, |link, cx| {
                            link.span = None;
                            cx.notify();
                        }),
                        (_, 0) => s.x.span = None,
                        _ => s.y.span = None,
                    },
                )
                .disabled(locked),
            );
            menu = menu.item(plot_style);
        }
        Target::Well(values, near) => {
            menu = menu.item(match near {
                Some((name, sample)) => add_callout(sample, Some(name)),
                None => add_callout(values, None),
            });
            let x_words = frame.scales[0]
                .place(values[0])
                .map(|at| frame.value_text(0, at))
                .unwrap_or_default();
            menu = menu.item(item("Add vertical line", state, move |s, _| {
                s.annotations
                    .push(Annotation::vertical(values[0], x_words.clone()));
            }));
            let y_words = frame.scales[1]
                .place(values[1])
                .map(|at| frame.value_text(1, at))
                .unwrap_or_default();
            menu = menu.item(item("Add horizontal line", state, move |s, _| {
                s.annotations
                    .push(Annotation::horizontal(values[1], y_words.clone()));
            }));
            menu = menu.separator().item(fit).item(plot_style);
        }
    }
    menu
}

/// A label with a color swatch at the end of its row.
fn color_row(
    id: ElementId,
    label: &'static str,
    value: [u8; 3],
    on_change: impl Fn([u8; 3], &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(30.0))
        .child(widgets::field_label(label, cx))
        .child(color_swatch(id, value, on_change))
}

/// A caption over a control.
fn under(label: &'static str, control: impl IntoElement, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(widgets::caption(label, cx))
        .child(control)
}

fn width_row(
    id: ElementId,
    width: f32,
    on_change: impl Fn(f64, &mut Window, &mut App) + 'static,
) -> SliderRow {
    let spec = SliderSpec::new(LINE_WIDTHS[0] as f64, LINE_WIDTHS[1] as f64, |v| {
        format!("{v:.1} pt")
    })
    .step(0.5)
    .strict();
    SliderRow::new(id, "Width", width as f64, spec)
        .on_change(move |e: SliderEdit, window, cx| on_change(e.value, window, cx))
}

fn line_type_row(
    id: ElementId,
    line: LineType,
    on_change: impl Fn(LineType, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    under(
        "Line",
        Segmented::new(
            id,
            line,
            &[
                (LineType::Solid, "Solid"),
                (LineType::Dashed, "Dashed"),
                (LineType::Dotted, "Dotted"),
            ],
        )
        .height(26.0)
        .on_change(on_change),
        cx,
    )
}

/// The debug selector of the open editor panel, for tests.
pub const PLOT_EDITOR: &str = "plot-editor";

/// The open editor's panel, if `editor` still has something to edit.
pub(crate) fn panel(
    id: &ElementId,
    editor: &PlotEditor,
    snapshot: &PlotState,
    bases: &[Base],
    frame: &Rc<Frame>,
    cx: &App,
) -> Option<AnyElement> {
    let p = pal(cx);
    let state = &frame.state;
    let (title, rows): (SharedString, Vec<AnyElement>) = match editor {
        PlotEditor::Trace(name) => {
            let base = bases.iter().find(|b| b.name == *name)?;
            let style = snapshot.trace_style(name).unwrap_or(base.style);
            let shown = style.color.unwrap_or_else(|| rgb_bytes(base.color));
            // each control changes one part of the trace's style
            let edit = |f: fn(&mut TraceStyle, Change)| {
                let (name, base) = (name.clone(), base.style);
                move |s: &mut PlotState, change: Change| {
                    let mut style = s.trace_style(&name).unwrap_or(base);
                    f(&mut style, change);
                    s.set_trace_style(&name, style);
                }
            };
            let color = edit(|s, c| s.color = c.color());
            let width = edit(|s, c| s.width = c.number() as f32);
            let line = edit(|s, c| s.line = c.line());
            let kind = edit(|s, c| s.kind = c.kind());
            let reset = name.clone();
            let rows = vec![
                color_row(
                    part(id, "trace-color"),
                    "Color",
                    shown,
                    set(state, move |s, rgb| color(s, Change::Color(rgb))),
                    cx,
                )
                .into_any_element(),
                width_row(
                    part(id, "trace-width"),
                    style.width,
                    set(state, move |s, v| width(s, Change::Number(v))),
                )
                .into_any_element(),
                line_type_row(
                    part(id, "trace-line"),
                    style.line,
                    set(state, move |s, v| line(s, Change::Line(v))),
                    cx,
                )
                .into_any_element(),
                under(
                    "Draw as",
                    Segmented::new(
                        part(id, "trace-kind"),
                        style.kind,
                        &[
                            (SeriesKind::Line, "Line"),
                            (SeriesKind::Steps, "Steps"),
                            (SeriesKind::Points, "Points"),
                        ],
                    )
                    .height(26.0)
                    .on_change(set(state, move |s, v| kind(s, Change::Kind(v)))),
                    cx,
                )
                .into_any_element(),
                foot(widgets::chip_button(
                    part(id, "trace-reset"),
                    "Reset style",
                    {
                        let state = state.clone();
                        move |_, cx| {
                            state.update(cx, |s, cx| {
                                s.clear_trace_style(&reset);
                                cx.notify();
                            })
                        }
                    },
                    cx,
                ))
                .into_any_element(),
            ];
            (name.clone(), rows)
        }
        PlotEditor::Annotation(index) => {
            let index = *index;
            let delete = foot(widgets::chip_button(
                part(id, "note-delete"),
                "Delete",
                {
                    let state = state.clone();
                    move |_, cx| {
                        state.update(cx, |s, cx| {
                            if index < s.annotations.len() {
                                s.annotations.remove(index);
                            }
                            s.live.editor = None;
                            cx.notify();
                        })
                    }
                },
                cx,
            ))
            .into_any_element();
            match snapshot.annotations.get(index)? {
                Annotation::Line(l) => {
                    let line = |f: fn(&mut super::state::MarkerLine, Change)| {
                        move |s: &mut PlotState, change: Change| {
                            if let Some(Annotation::Line(l)) = s.annotations.get_mut(index) {
                                f(l, change);
                            }
                        }
                    };
                    let label = line(|l, c| l.label = c.text());
                    let value = line(|l, c| {
                        if let Ok(v) = c.text().trim().parse::<f64>() {
                            if v.is_finite() {
                                l.value = v;
                            }
                        }
                    });
                    let color = line(|l, c| l.style.color = c.color());
                    let width = line(|l, c| l.style.width = c.number() as f32);
                    let kind = line(|l, c| l.style.line = c.line());
                    let shown = l.style.color.unwrap_or_else(|| rgb_bytes(p.target_line));
                    let rows = vec![
                        text_row(
                            part(id, "line-label"),
                            "Label",
                            &l.label,
                            set(state, move |s, t| label(s, Change::Text(t))),
                        )
                        .into_any_element(),
                        text_row(
                            part(id, "line-value"),
                            if l.vertical { "At x" } else { "At y" },
                            &number_text(l.value),
                            set(state, move |s, t| value(s, Change::Text(t))),
                        )
                        .into_any_element(),
                        color_row(
                            part(id, "line-color"),
                            "Color",
                            shown,
                            set(state, move |s, rgb| color(s, Change::Color(rgb))),
                            cx,
                        )
                        .into_any_element(),
                        width_row(
                            part(id, "line-width"),
                            l.style.width,
                            set(state, move |s, v| width(s, Change::Number(v))),
                        )
                        .into_any_element(),
                        line_type_row(
                            part(id, "line-type"),
                            l.style.line,
                            set(state, move |s, v| kind(s, Change::Line(v))),
                            cx,
                        )
                        .into_any_element(),
                        delete,
                    ];
                    let title = if l.vertical {
                        "Vertical line"
                    } else {
                        "Horizontal line"
                    };
                    (title.into(), rows)
                }
                Annotation::Callout(c) => {
                    let frame_ = frame.clone();
                    let rows = vec![
                        text_row(
                            part(id, "callout-text"),
                            "Text",
                            &c.text,
                            set(state, move |s, text: String| {
                                if let Some(Annotation::Callout(c)) = s.annotations.get_mut(index) {
                                    c.text = text;
                                }
                            }),
                        )
                        .into_any_element(),
                        switch_row(
                            part(id, "callout-snap"),
                            "Snap to a trace",
                            c.trace.is_some(),
                            set(state, move |s, on: bool| {
                                let Some(Annotation::Callout(c)) = s.annotations.get_mut(index)
                                else {
                                    return;
                                };
                                if !on {
                                    c.trace = None;
                                    return;
                                }
                                // onto the trace whose sample at this x is
                                // nearest the point
                                let nearest = frame_
                                    .traces
                                    .iter()
                                    .filter_map(|t| {
                                        let (_, sample) = t.series.nearest(c.at[0])?;
                                        Some((t.series.name.clone(), sample))
                                    })
                                    .min_by(|a, b| {
                                        (a.1[1] - c.at[1])
                                            .abs()
                                            .total_cmp(&(b.1[1] - c.at[1]).abs())
                                    });
                                if let Some((name, sample)) = nearest {
                                    c.trace = Some(name);
                                    c.at = sample;
                                }
                            }),
                            cx,
                        )
                        .into_any_element(),
                        widgets::note(
                            "Drag the arrow's tip to point elsewhere, and the box to move it.",
                            cx,
                        )
                        .into_any_element(),
                        delete,
                    ];
                    ("Callout".into(), rows)
                }
            }
        }
        PlotEditor::Plot => {
            let style = frame.style;
            let own = frame.own_style;
            // each control changes one part of the plot's style
            let edit = |f: fn(&mut PlotStyle, Change)| {
                move |s: &mut PlotState, change: Change| {
                    let mut style = s.style.unwrap_or(own);
                    f(&mut style, change);
                    s.style = Some(style.normalized());
                }
            };
            let count = |id: ElementId,
                         label: &'static str,
                         value: usize,
                         range: [usize; 2],
                         f: fn(&mut PlotStyle, Change)| {
                let spec = SliderSpec::new(range[0] as f64, range[1] as f64, |v| format!("{v:.0}"))
                    .step(1.0)
                    .strict();
                let change = edit(f);
                SliderRow::new(id, label, value as f64, spec)
                    .on_change(set(state, move |s, e: SliderEdit| {
                        change(s, Change::Number(e.value))
                    }))
                    .into_any_element()
            };
            let scale = |id: ElementId, label: &'static str, axis: usize| {
                under(
                    label,
                    Segmented::new(
                        id,
                        frame.scales[axis],
                        &[(AxisScale::Linear, "Linear"), (AxisScale::Log, "Log")],
                    )
                    .height(26.0)
                    .on_change(set(state, move |s, to| {
                        let a = if axis == 0 { &mut s.x } else { &mut s.y };
                        a.scale = Some(to);
                    })),
                    cx,
                )
                .into_any_element()
            };
            let text_size = {
                let spec = SliderSpec::new(TEXT_SIZES[0] as f64, TEXT_SIZES[1] as f64, |v| {
                    format!("{v:.0} pt")
                })
                .step(1.0)
                .strict();
                let change = edit(|s, c| s.text_size = c.number() as f32);
                SliderRow::new(
                    part(id, "style-text"),
                    "Text size",
                    style.text_size as f64,
                    spec,
                )
                .on_change(set(state, move |s, e: SliderEdit| {
                    change(s, Change::Number(e.value))
                }))
                .into_any_element()
            };
            let grid = edit(|s, c| s.grid = c.flag());
            let background = edit(|s, c| s.background = c.color());
            let grid_color = edit(|s, c| s.grid_color = c.color());
            let text_color = edit(|s, c| s.text_color = c.color());
            let rows = vec![
                scale(part(id, "style-x-scale"), "X axis", 0),
                scale(part(id, "style-y-scale"), "Y axis", 1),
                text_size,
                count(
                    part(id, "style-x-ticks"),
                    "X ticks",
                    style.x_ticks,
                    [2, MAX_TICKS],
                    |s, c| s.x_ticks = c.number() as usize,
                ),
                count(
                    part(id, "style-y-ticks"),
                    "Y ticks",
                    style.y_ticks,
                    [2, MAX_TICKS],
                    |s, c| s.y_ticks = c.number() as usize,
                ),
                count(
                    part(id, "style-steps"),
                    "Steps between ticks",
                    style.steps,
                    [1, MAX_STEPS],
                    |s, c| s.steps = c.number() as usize,
                ),
                switch_row(
                    part(id, "style-grid"),
                    "Grid",
                    style.grid,
                    set(state, move |s, on| grid(s, Change::Flag(on))),
                    cx,
                )
                .into_any_element(),
                color_row(
                    part(id, "style-background"),
                    "Background",
                    style.background.unwrap_or_else(|| rgb_bytes(p.glass_rgb)),
                    set(state, move |s, rgb| background(s, Change::Color(rgb))),
                    cx,
                )
                .into_any_element(),
                color_row(
                    part(id, "style-grid-color"),
                    "Grid lines",
                    style.grid_color.unwrap_or_else(|| rgb_bytes(p.pure_white)),
                    set(state, move |s, rgb| grid_color(s, Change::Color(rgb))),
                    cx,
                )
                .into_any_element(),
                color_row(
                    part(id, "style-text-color"),
                    "Labels",
                    style.text_color.unwrap_or_else(|| rgb_bytes(p.muted)),
                    set(state, move |s, rgb| text_color(s, Change::Color(rgb))),
                    cx,
                )
                .into_any_element(),
                foot(widgets::chip_button(
                    part(id, "style-reset"),
                    "Reset style",
                    {
                        let state = state.clone();
                        move |_, cx| {
                            state.update(cx, |s, cx| {
                                s.style = None;
                                cx.notify();
                            })
                        }
                    },
                    cx,
                ))
                .into_any_element(),
            ];
            ("Plot style".into(), rows)
        }
    };

    let close = {
        let state = state.clone();
        widgets::icon_button(
            part(id, "editor-close"),
            Icon::new(IconName::Close),
            22.0,
            ButtonLook::Chip,
            move |_, cx| {
                state.update(cx, |s, cx| {
                    s.live.editor = None;
                    cx.notify();
                })
            },
            cx,
        )
    };
    let head = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .text_size(pt(theme::TEXT_BODY, cx))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .truncate()
                .child(title),
        )
        .child(close);
    let panel = dialog_backing(
        glass(theme::R_CARD, cx)
            .w(px(264.0))
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(head)
            .children(rows),
        cx,
    )
    .id(part(id, "editor"))
    .debug_selector(|| PLOT_EDITOR.to_string())
    .occlude()
    // a press inside is the panel's, not the plot's under it
    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
    .on_scroll(|_, _, cx| cx.stop_propagation());
    Some(panel.into_any_element())
}

/// The last row of a panel: a button at its start.
fn foot(button: impl IntoElement) -> Div {
    div().flex().pt(px(2.0)).child(button)
}

/// A value as it reads in a text box: no more digits than it has.
fn number_text(value: f64) -> String {
    let text = format!("{value:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-" || text == "-0" {
        "0".to_string()
    } else {
        text.to_string()
    }
}

/// What a control hands a style: one of these, read back by the part of
/// the style it is for.
enum Change {
    Color([u8; 3]),
    Number(f64),
    Line(LineType),
    Kind(SeriesKind),
    Text(String),
    Flag(bool),
}

impl Change {
    fn color(&self) -> Option<[u8; 3]> {
        match self {
            Change::Color(rgb) => Some(*rgb),
            _ => None,
        }
    }

    fn number(&self) -> f64 {
        match self {
            Change::Number(v) => *v,
            _ => 0.0,
        }
    }

    fn line(&self) -> LineType {
        match self {
            Change::Line(l) => *l,
            _ => LineType::Solid,
        }
    }

    fn kind(&self) -> SeriesKind {
        match self {
            Change::Kind(k) => *k,
            _ => SeriesKind::Line,
        }
    }

    fn text(&self) -> String {
        match self {
            Change::Text(t) => t.clone(),
            _ => String::new(),
        }
    }

    fn flag(&self) -> bool {
        matches!(self, Change::Flag(true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    #[test]
    fn numbers_read_plainly_in_a_text_box() {
        assert_eq!(number_text(1000.0), "1000");
        assert_eq!(number_text(-3.0), "-3");
        assert_eq!(number_text(0.25), "0.25");
        assert_eq!(number_text(0.0), "0");
        assert_eq!(number_text(-0.0000001), "0");
        assert_eq!(number_text(1.0 / 3.0), "0.333333");
    }
}
