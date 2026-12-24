//! How a value field reads `=expressions`: with the app's own parser, or
//! with the crate's language and the workspace variables.

use std::rc::Rc;

use gpui_kit::*;

use super::{commit_text_beside, Completer, EditHandler, ExprParser, SliderEdit, SliderSpec};
use crate::expr;
use crate::units::Unit;
use crate::variables;

/// What a field was told about expressions.
#[derive(Clone, Default)]
pub(super) struct Expressions {
    /// The one kept, as typed.
    pub(super) current: Option<String>,
    /// The app's own language, in place of the crate's.
    pub(super) parse: Option<ExprParser>,
    /// The app keeps expressions; otherwise one gives its value once.
    pub(super) kept: bool,
}

/// The same, ready for this frame.
#[derive(Clone)]
pub(super) struct Formula {
    current: Option<String>,
    parse: ExprParser,
    pub(super) completer: Option<Completer>,
    kept: bool,
    /// Why the kept expression has no value now.
    pub(super) error: Option<String>,
}

/// What was last reported for a kept expression: the value it gave, the
/// one the app held and the text. An app that holds on to another value
/// (it clamps, say) is told once and not every frame.
#[derive(Default)]
struct Reported(Option<(u64, u64, String)>);

impl Expressions {
    /// Work out the kept expression, and report its value to the app if
    /// that is not the one it holds: a variable has changed.
    pub(super) fn ready(
        self,
        id: &ElementId,
        value: f64,
        spec: &SliderSpec,
        on_change: Option<&EditHandler>,
        window: &mut Window,
        cx: &mut App,
    ) -> Formula {
        if let Some(parse) = self.parse {
            return Formula {
                current: self.current,
                parse,
                completer: None,
                kept: true,
                error: None,
            };
        }
        let unit = spec.unit;
        let known = variables::get(cx);
        let parse: ExprParser = {
            let known = known.clone();
            Rc::new(move |text: &str| known.eval_in(text, unit.as_ref()))
        };
        let mut formula = Formula {
            current: self.current.filter(|_| self.kept),
            parse,
            completer: Some({
                let known = known.clone();
                Rc::new(move |typed: &str| expr::suggestions(typed, known.offered(None)))
            }),
            kept: self.kept,
            error: None,
        };
        let Some(text) = formula.current.clone() else {
            return formula;
        };
        let now = known.follow_renames(&text);
        match (formula.parse)(&now) {
            Err(e) => formula.error = Some(e),
            Ok(result) => {
                let result = spec.typed_value(result);
                let report = (result.to_bits(), value.to_bits(), now.clone());
                let stale = result != value || now != text;
                let last = window.use_keyed_state(
                    ElementId::NamedChild(std::sync::Arc::new(id.clone()), "formula".into()),
                    cx,
                    |_, _| Reported::default(),
                );
                if stale && last.read(cx).0.as_ref() != Some(&report) {
                    last.update(cx, |l, _| l.0 = Some(report));
                    if let Some(f) = on_change.cloned() {
                        let expression = (now != text).then(|| Some(now.clone()));
                        // once this frame is built, not while it is
                        window.defer(cx, move |window, cx| {
                            let value = result;
                            f(SliderEdit { value, expression }, window, cx)
                        });
                    }
                }
            }
        }
        formula.current = Some(now);
        formula
    }
}

impl Formula {
    /// The expression the field holds.
    pub(super) fn current(&self) -> Option<&str> {
        self.current.as_deref()
    }

    /// Turn typed text into an edit, for a field that shows `shown`.
    pub(super) fn commit(
        &self,
        text: &str,
        spec: &SliderSpec,
        shown: f64,
    ) -> Result<SliderEdit, String> {
        let built_in = self.completer.is_some();
        let text = if built_in && text.trim_start().starts_with('=') {
            let units: Vec<Unit> = spec.unit.into_iter().collect();
            // a random number is drawn now and kept in the text
            expr::freeze(text, &units, variables::draw_seed)
        } else {
            text.to_string()
        };
        let edit = commit_text_beside(&text, spec, shown, self.current(), Some(&self.parse))?;
        Ok(SliderEdit {
            expression: edit.expression.filter(|_| self.kept),
            ..edit
        })
    }

    /// What resting on the value says: what is wrong with the expression,
    /// or the expression.
    pub(super) fn tip(&self) -> Option<SharedString> {
        self.error
            .clone()
            .or_else(|| self.current.clone())
            .map(SharedString::from)
    }
}
