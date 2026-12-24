//! The variables as a list to edit: [`VariablesPanel`].

use std::rc::Rc;

use gpui_kit::component::Icon;
use gpui_kit::*;

use super::{change, draw_seed, get, Variable, VariableId, Variables};
use crate::expr;
use crate::icons::Glyph;
use crate::theme;
use crate::widgets::{self, ButtonLook, CellNumber, EditCell, Scrub};

/// The app's variables, one to a row: name, value and note, with a button
/// to remove each and one to add another. It edits the app's list
/// ([`get`], [`change`]) and needs nothing from the app but a place:
/// [`observe`](super::observe) is where to save what was changed.
///
/// - A double click on any cell opens it for typing, and so does Tab.
///   Enter keeps what was typed and Escape puts the old text back.
/// - A value that is a number drags sideways as a slider's does: Shift is
///   fine, Cmd/Ctrl coarse, Option/Alt stops at round numbers. The speed
///   goes by the size of the number, since a variable has no range.
/// - A value can be an expression, with or without a `=`; it then shows
///   what it comes to. Names are offered while it is typed. One that would
///   lead back to its own variable is refused.
///
/// ```no_run
/// # use gpui_kit::*;
/// use gpui_glass::variables::{self, VariablesPanel};
/// # fn start(cx: &mut App) {
/// variables::change(cx, |v| v.add("f", "32 Hz", "Drive frequency")).ok();
/// # }
/// # fn draw() -> impl IntoElement {
/// VariablesPanel::new("variables")
/// # }
/// ```
#[derive(IntoElement)]
pub struct VariablesPanel {
    id: ElementId,
}

impl VariablesPanel {
    /// The list, under an id of its own in the window.
    pub fn new(id: impl Into<ElementId>) -> Self {
        VariablesPanel { id: id.into() }
    }
}

/// Diameter of the button that removes a row, in design points.
const REMOVE: f32 = 22.0;

/// The row just added, whose name opens for typing.
#[derive(Default)]
struct Added(Option<VariableId>);

/// How a number with no range is dragged: a point moves its third digit,
/// so 32 goes by 0.1 and 0.005 by 0.00001.
fn scrub_for(number: f64) -> Scrub {
    let decade = if number == 0.0 {
        1.0
    } else {
        10f64.powf(number.abs().log10().floor())
    };
    Scrub::linear(decade / 100.0, f64::MIN, f64::MAX).tidied()
}

impl RenderOnce for VariablesPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let s = theme::sizes(cx);
        let known = get(cx);
        let added = window.use_keyed_state(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "added".into()),
            cx,
            |_, _| Added::default(),
        );
        let fresh = added.update(cx, |a, _| a.0.take());
        // the same columns in the heading and in every row
        let columns = |name: AnyElement, value: AnyElement, note: AnyElement, end: AnyElement| {
            let column = |share: f32, cell: AnyElement| {
                div()
                    .flex_basis(px(0.0))
                    .flex_grow(share)
                    .min_w_0()
                    .child(cell)
            };
            div()
                .flex()
                .items_center()
                .gap(s.space_xs)
                .child(column(3.0, name))
                .child(column(4.0, value))
                .child(column(5.0, note))
                .child(div().flex_none().w(theme::scaled(REMOVE, cx)).child(end))
        };
        let heading = |text: &'static str| {
            div()
                .px(s.space_xs)
                .child(widgets::eyebrow(text, cx))
                .into_any_element()
        };
        let mut rows = Vec::with_capacity(known.len());
        for variable in known.iter() {
            let id = variable.id();
            let remove = widgets::icon_button(
                self.part("remove", id),
                Icon::new(Glyph::Trash),
                REMOVE,
                ButtonLook::Chip,
                move |_, cx| change(cx, |v| v.remove(id)),
                cx,
            );
            rows.push(columns(
                self.name_cell(variable, fresh == Some(id))
                    .into_any_element(),
                self.value_cell(&known, variable).into_any_element(),
                self.note_cell(variable).into_any_element(),
                remove.into_any_element(),
            ));
        }
        let empty = rows.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(s.space_xs)
            .child(columns(
                heading("Name"),
                heading("Value"),
                heading("Note"),
                div().into_any_element(),
            ))
            .children(rows)
            .children(empty.then(|| {
                widgets::note(
                    "No variables yet. One added here can be used in any number \
                     field: with f set to 32 Hz, type =f*1000.",
                    cx,
                )
            }))
            .child(div().flex().mt(s.space_xs).child(widgets::chip_button(
                ElementId::NamedChild(std::sync::Arc::new(self.id), "add".into()),
                "Add variable",
                move |_, cx| {
                    let id = change(cx, Variables::add_new);
                    added.update(cx, |a, _| a.0 = Some(id));
                },
                cx,
            )))
    }
}

impl VariablesPanel {
    fn part(&self, what: &str, id: VariableId) -> ElementId {
        ElementId::NamedChild(
            std::sync::Arc::new(self.id.clone()),
            format!("{what}-{}", id.0).into(),
        )
    }

    fn name_cell(&self, variable: &Variable, open: bool) -> EditCell {
        let id = variable.id();
        EditCell {
            id: self.part("name", id),
            label: format!("{} name", variable.name()).into(),
            shown: variable.name().into(),
            edit_text: variable.name().into(),
            placeholder: "",
            commit: Rc::new(move |text, _, cx| {
                change(cx, |v| v.rename(id, text.trim())).map_err(|e| e.to_string())
            }),
            completer: None,
            number: None,
            error: None,
            tip: None,
            mono: true,
            open,
        }
    }

    fn value_cell(&self, known: &Rc<Variables>, variable: &Variable) -> EditCell {
        let id = variable.id();
        let value = known.value(id);
        let literal = known.literal(id);
        let shown = match (&value, &literal) {
            (Ok(value), Some(_)) => value.to_string(),
            (Ok(value), None) => format!("= {value}"),
            (Err(_), _) => variable.expression().into(),
        };
        let offered = known.clone();
        EditCell {
            id: self.part("value", id),
            label: format!("{} value", variable.name()).into(),
            shown,
            edit_text: variable.expression().into(),
            placeholder: "",
            commit: Rc::new(move |text, _, cx| {
                change(cx, |v| {
                    let text = expr::freeze(text, &v.units_with(None), draw_seed);
                    v.set_expression(id, &text)
                })
                .map_err(|e| e.to_string())
            }),
            completer: Some(Rc::new(move |typed| {
                expr::suggestions(typed, offered.offered(Some(id)))
            })),
            tip: literal
                .is_none()
                .then(|| format!("= {}", variable.expression())),
            number: literal.map(|q| {
                let number = q.shown_number();
                CellNumber {
                    value: number,
                    scrub: scrub_for(number),
                    on_scrub: Rc::new(move |v, _, cx| change(cx, |all| all.set_number(id, v))),
                    text: Rc::new(move |v| q.with_shown_number(v).edit_text()),
                }
            }),
            error: value.err(),
            mono: true,
            open: false,
        }
    }

    fn note_cell(&self, variable: &Variable) -> EditCell {
        let id = variable.id();
        EditCell {
            id: self.part("note", id),
            label: format!("{} note", variable.name()).into(),
            shown: variable.note().into(),
            edit_text: variable.note().into(),
            placeholder: "Add a note",
            commit: Rc::new(move |text, _, cx| {
                change(cx, |v| v.set_note(id, text.trim()));
                Ok(())
            }),
            completer: None,
            number: None,
            error: None,
            tip: (!variable.note().is_empty()).then(|| variable.note().into()),
            mono: false,
            open: false,
        }
    }
}
