//! A cell of an editable list: text that a double click opens for typing,
//! and a number that also drags.

use std::rc::Rc;

use gpui_kit::component::input::Input;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::Sizable;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{
    at_rest, editing_box, scrub_layer, set_nudge, tab_stop, ChangeHandler, ClickHandler,
    CommitHandler, Completer, EditText, Nudge, Scrub, ScrubTarget, ValueEditor,
};
use crate::corners::{Skin, Skinned};
use crate::debug::{Mark, Marked};
use crate::focus;
use crate::theme::{self, pal, pt};

/// The number under a cell that drags.
pub(crate) struct CellNumber {
    pub(crate) value: f64,
    pub(crate) scrub: Scrub,
    pub(crate) on_scrub: ChangeHandler<f64>,
    /// Writes a value as the cell opens it for typing.
    pub(crate) text: EditText,
}

/// See the [module](self).
#[derive(IntoElement)]
pub(crate) struct EditCell {
    pub(crate) id: ElementId,
    /// What it is called to the tests and the driver.
    pub(crate) label: SharedString,
    pub(crate) shown: String,
    pub(crate) edit_text: String,
    /// Faint text in an empty cell.
    pub(crate) placeholder: &'static str,
    pub(crate) commit: CommitHandler,
    /// The text is an expression, and names are offered while it is typed.
    pub(crate) completer: Option<Completer>,
    pub(crate) number: Option<CellNumber>,
    /// What is wrong with the value.
    pub(crate) error: Option<String>,
    /// What resting on it says when nothing is wrong.
    pub(crate) tip: Option<String>,
    pub(crate) mono: bool,
    /// Open it now, for a row that was just added.
    pub(crate) open: bool,
}

impl RenderOnce for EditCell {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (p, s) = (pal(cx), theme::sizes(cx));
        let editor = window.use_keyed_state(self.id.clone(), cx, ValueEditor::new);
        editor.update(cx, |e, _| {
            e.on_commit = Some(self.commit);
            e.bare = self.completer.is_some();
            e.completer = self.completer;
        });
        let nudge = self.number.as_ref().map(|n| Nudge {
            value: n.value,
            scrub: n.scrub,
            // ten points of drag: the second digit
            points: 10.0,
            text: n.text.clone(),
            on_change: Some(n.on_scrub.clone()),
        });
        set_nudge(&editor, nudge, window, cx);
        if self.open {
            let (editor, text) = (editor.clone(), self.edit_text.clone());
            window.defer(cx, move |window, cx| {
                editor.update(cx, |ed, cx| ed.begin(text, window, cx))
            });
        }
        let (editing, typed_error, input) = {
            let e = editor.read(cx);
            (e.editing, e.error.clone(), e.input.clone())
        };
        if editing {
            return editing_box(
                editor,
                // `Input::h` is multi-line only; the frame height is `Styled::h`
                Styled::h(Input::new(&input).small(), s.field_h)
                    .rounded(theme::corner_radius(s.r_control, cx))
                    .when(self.mono, |i| i.font_family(theme::FONT_MONO))
                    .px(s.space_xs),
                cx,
            )
            .w_full()
            .h(s.field_h)
            .into_any_element();
        }

        let stop = tab_stop(&editor, &self.edit_text, window, cx);
        let resting = at_rest(&editor, window, cx);
        let numeric = self.number.as_ref().map(|n| n.value);
        let empty = self.shown.is_empty();
        let mut mark = Mark::new(
            if numeric.is_some() {
                Role::SpinButton
            } else {
                Role::TextInput
            },
            self.label,
        )
        .id(self.id.clone())
        .value(self.shown.clone());
        if let Some(v) = numeric {
            mark = mark.numeric(v);
        }
        let edit_text = self.edit_text;
        let open: ClickHandler = Rc::new(move |window, cx| {
            let text = edit_text.clone();
            editor.update(cx, |ed, cx| ed.begin(text, window, cx));
        });
        let locked = self.number.is_none();
        let (value, scrub, on_scrub) = match self.number {
            Some(n) => (n.value, n.scrub, Some(n.on_scrub)),
            None => (0.0, Scrub::linear(1.0, 0.0, 0.0), None),
        };
        let layer = scrub_layer(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "drag".into()),
            ScrubTarget {
                value,
                scrub,
                on_scrub,
                on_scrub_end: None,
                on_click: Some(open),
                text: None,
                locked,
                double: true,
            },
            window,
            cx,
        );
        let error = typed_error.or(self.error);
        let bad = error.is_some();
        let tip = error.or(self.tip).map(SharedString::from);
        div()
            .id(self.id)
            .relative()
            .w_full()
            .h(s.field_h)
            .px(s.space_xs)
            .skin(
                Skin::new(s.r_control).hover(p.chip_hover).edge(
                    px(1.0),
                    if resting {
                        focus::ring_color(cx).into()
                    } else {
                        transparent_black()
                    },
                ),
                cx,
            )
            .when_some(tip, |d, tip| {
                d.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            })
            .flex()
            .items_center()
            .overflow_hidden()
            .when(self.mono, |d| d.font_family(theme::FONT_MONO))
            .text_size(pt(theme::TEXT_BODY, cx))
            .text_color(if bad {
                p.danger
            } else if empty {
                p.faint
            } else {
                p.ink
            })
            .children(stop)
            .child(div().truncate().child(if empty {
                SharedString::from(self.placeholder)
            } else {
                self.shown.into()
            }))
            .child(layer)
            .mark(mark)
            .into_any_element()
    }
}
