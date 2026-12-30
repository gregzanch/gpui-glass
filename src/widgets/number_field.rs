//! [`NumberField`]: a number chip that scrubs and takes typed values.

use std::rc::Rc;

use gpui_kit::component::input::Input;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::Sizable;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{
    at_rest, editing_box, scrub_layer, set_nudge, tab_stop, ChangeHandler, ClickHandler,
    CommitHandler, EditHandler, Expressions, Nudge, Scrub, ScrubTarget, SliderEdit, SliderSpec,
    ValueEditor,
};
use crate::corners::{Skin, Skinned};
use crate::debug::{Mark, Marked};
use crate::focus::{self, DISABLED_OPACITY};
use crate::theme::{self, pal, pt};
use crate::transition::{probe, Kind, Look};
use crate::units::Unit;

/// Parses a typed plain number (not an `=expression`) in the field's unit.
pub type NumberParser = Rc<dyn Fn(&str) -> Option<f64>>;

/// A number chip: a rounded box showing an
/// optional prefix and the formatted value ("x 12.5 mm"), always outlined.
/// Drag sideways to scrub (Shift fine, Cmd/Ctrl coarse and on the snap
/// step), click to type a number or `=expression`.
#[derive(IntoElement)]
pub struct NumberField {
    id: ElementId,
    prefix: SharedString,
    /// Draw the prefix in this color, semibold (an axis letter).
    prefix_color: Option<Rgba>,
    value: f64,
    spec: SliderSpec,
    speed: Option<f64>,
    snap: Option<f64>,
    expressions: Expressions,
    number: Option<NumberParser>,
    on_change: Option<EditHandler>,
    disabled: bool,
}

impl NumberField {
    /// `prefix` is drawn inside the chip before the value (an axis such as
    /// "x", or empty); `format` writes the value. For a value with a unit
    /// see [`with_unit`](Self::with_unit).
    pub fn new(
        id: impl Into<ElementId>,
        prefix: impl Into<SharedString>,
        value: f64,
        format: impl Fn(f64) -> String + 'static,
    ) -> Self {
        NumberField {
            id: id.into(),
            prefix: prefix.into(),
            prefix_color: None,
            value,
            spec: SliderSpec::new(f64::MIN, f64::MAX, format),
            speed: None,
            snap: None,
            expressions: Expressions::default(),
            number: None,
            on_change: None,
            disabled: false,
        }
    }

    /// A chip over a value in `unit`: written by the unit ("12.5 mm") and
    /// read by it, so "12 cm" typed into a millimeter chip is 120.
    pub fn with_unit(
        id: impl Into<ElementId>,
        prefix: impl Into<SharedString>,
        value: f64,
        unit: Unit,
    ) -> Self {
        NumberField::new(id, prefix, value, |v| v.to_string()).unit(unit)
    }

    /// Write and read the value with `unit` (this replaces the format).
    /// The range, step and drag speed stay in the model's unit.
    pub fn unit(mut self, unit: Unit) -> Self {
        self.spec = self.spec.unit(unit);
        self
    }

    /// Color the prefix, as transform fields color their axis letters.
    pub fn prefix_color(mut self, color: Rgba) -> Self {
        self.prefix_color = Some(color);
        self
    }

    /// Clamp typed and dragged values to `min..max`.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.spec.min = min;
        self.spec.max = max;
        self.spec = self.spec.strict();
        self
    }

    /// Round typed and dragged values to multiples of `step`; also the
    /// default drag speed.
    pub fn step(mut self, step: f64) -> Self {
        self.spec.step = Some(step);
        self
    }

    /// Value change per point dragged (default: the step, else 1).
    pub fn drag_speed(mut self, speed: f64) -> Self {
        self.speed = Some(speed);
        self
    }

    /// What a coarse (Cmd/Ctrl) drag also rounds to.
    pub fn snap(mut self, snap: f64) -> Self {
        self.snap = Some(snap);
        self
    }

    /// Read typed plain numbers with `parse` (e.g. SI prefixes) instead of
    /// ignoring any unit.
    pub fn number_parser(mut self, parse: impl Fn(&str) -> Option<f64> + 'static) -> Self {
        self.number = Some(Rc::new(parse));
        self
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

    /// Called with every typed or dragged change.
    pub fn on_change(mut self, f: impl Fn(SliderEdit, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Dim the chip and take no input: the value shows but cannot be
    /// dragged or typed, and Tab passes it by.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for NumberField {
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
        let p = pal(cx);
        // a chip is the metrics' `field_h` tall, padded by `field_pad`
        let s = theme::sizes(cx);
        let value_text = (self.spec.format)(self.value);
        // a colored prefix is drawn on its own, before the rest
        let lead = match (&self.prefix_color, self.prefix.is_empty()) {
            (Some(c), false) => Some((self.prefix.clone(), *c)),
            _ => None,
        };
        let prefix = if lead.is_some() {
            ""
        } else {
            self.prefix.as_ref()
        };
        let shown = match (prefix.is_empty(), locked) {
            (true, false) => value_text,
            (true, true) => format!("= {value_text}"),
            (false, false) => format!("{prefix} {value_text}"),
            (false, true) => format!("{prefix} = {value_text}"),
        };
        let radius = s.r_control;
        let look = {
            let look = Look::own(Kind::Body, theme::corner_radius(radius, cx).into(), p.chip)
                .edged(p.hairline);
            move |bounds| vec![(bounds, look)]
        };
        // named by its prefix ("x"), or by its id when it has none
        let mark = Mark::new(
            Role::SpinButton,
            if self.prefix.is_empty() {
                SharedString::from(self.id.to_string())
            } else {
                self.prefix.clone()
            },
        )
        .id(self.id.clone())
        .value(shown.clone())
        .numeric(self.value)
        .disabled(self.disabled);
        if self.disabled {
            // the same chip with nothing to press: no editor, no tab stop
            let chip = div()
                .w_full()
                .h(s.field_h)
                .px(s.field_pad)
                .skin(Skin::new(radius).fill(p.chip).edge(px(1.0), p.hairline), cx)
                .opacity(DISABLED_OPACITY)
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .text_size(pt(theme::TEXT_BODY, cx))
                .text_color(p.ink)
                .gap(theme::scaled(5.0, cx))
                .children(lead.map(|(text, c)| {
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c)
                        .child(text.to_uppercase())
                }))
                .child(div().truncate().child(shown))
                .mark(mark);
            return probe(chip, look);
        }
        let edit_text = formula
            .current()
            .map_or_else(|| self.spec.edit_text(self.value), str::to_string);
        let commit = {
            let spec = self.spec.clone();
            let shown = self.value;
            let (formula, number, f) =
                (formula.clone(), self.number.clone(), self.on_change.clone());
            Rc::new(move |text: &str, window: &mut Window, cx: &mut App| {
                let edit = match &number {
                    Some(number) if !text.trim().starts_with('=') => SliderEdit {
                        value: spec.typed_value(number(text).ok_or("expected a number")?),
                        expression: formula.current().map(|_| None),
                    },
                    _ => formula.commit(text, &spec, shown)?,
                };
                if let Some(f) = &f {
                    f(edit, window, cx);
                }
                Ok(())
            }) as CommitHandler
        };
        let editor = window.use_keyed_state(self.id.clone(), cx, ValueEditor::new);
        editor.update(cx, |e, _| {
            e.on_commit = Some(commit);
            e.completer.clone_from(&formula.completer);
        });
        let on_scrub = self.on_change.clone().filter(|_| !locked).map(|f| {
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
        let speed = self.speed.or(self.spec.step).unwrap_or(1.0);
        let scrub = Scrub::linear(speed, self.spec.min, self.spec.max)
            .with_step(self.spec.step)
            .with_coarse_snap(self.snap);
        // an arrow press moves what a point of drag does
        let nudge = Nudge {
            value: self.value,
            scrub,
            points: 1.0,
            text: {
                let spec = self.spec.clone();
                Rc::new(move |v| spec.edit_text(v))
            },
            on_change: on_scrub.clone(),
        };
        set_nudge(&editor, (!locked).then_some(nudge), window, cx);
        let (editing, error, input) = {
            let e = editor.read(cx);
            (e.editing, e.error.clone(), e.input.clone())
        };
        if editing {
            return editing_box(
                editor,
                // `Input::h` is multi-line only; the frame height is `Styled::h`
                Styled::h(Input::new(&input).small(), s.field_h)
                    .rounded(theme::corner_radius(radius, cx))
                    .px(s.field_pad),
                cx,
            )
            .w_full()
            .h(s.field_h)
            .into_any_element();
        }

        let stop = tab_stop(&editor, &edit_text, window, cx);
        let resting = at_rest(&editor, window, cx);
        let open: ClickHandler = Rc::new(move |window, cx| {
            let text = edit_text.clone();
            editor.update(cx, |ed, cx| ed.begin(text, window, cx));
        });
        let layer = scrub_layer(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "drag".into()),
            ScrubTarget {
                value: self.value,
                scrub,
                on_scrub,
                on_scrub_end: None,
                on_click: Some(open),
                text: None,
                locked,
                double: false,
            },
            window,
            cx,
        );
        // a quiet box with a hairline edge; the accent is kept for editing
        let error = error.or_else(|| formula.error.clone());
        let tip = error.clone().map(SharedString::from).or(formula.tip());
        let chip = div()
            .id(self.id)
            .relative()
            .when_some(tip, |d, tip| {
                d.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            })
            .w_full()
            .h(s.field_h)
            .px(s.field_pad)
            .skin(
                Skin::new(radius)
                    .fill(p.chip)
                    .hover(p.chip_hover)
                    // the keyboard rests on this chip
                    .edge(
                        px(1.0),
                        if resting {
                            focus::ring_color(cx)
                        } else {
                            p.hairline
                        },
                    ),
                cx,
            )
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .text_size(pt(theme::TEXT_BODY, cx))
            .text_color(if error.is_some() { p.danger } else { p.ink })
            .children(stop)
            .gap(theme::scaled(5.0, cx))
            .children(lead.map(|(text, c)| {
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c)
                    .child(text.to_uppercase())
            }))
            .child(div().truncate().child(shown))
            .child(layer)
            .mark(mark);
        probe(chip, look)
    }
}
