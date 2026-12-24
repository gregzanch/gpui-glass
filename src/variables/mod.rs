//! Workspace variables: named values that every number field of the app
//! can use in an expression, as parameters in a CAD program are.
//!
//! With `f` set to `32 Hz`, typing `=f*1000` into a frequency field gives
//! 32000 Hz, and the field follows `f` from then on
//! (`SliderRow::formula`, `NumberField::formula`). A variable can use
//! others: `period` set to `1/f`.
//!
//! [`Variables`] is the list. The app's one is a gpui global: read it with
//! [`get`], change it with [`change`], hear of changes with [`observe`],
//! and show it for editing with [`VariablesPanel`].
//!
//! ```
//! use gpui_glass::variables::Variables;
//!
//! let mut variables = Variables::new();
//! variables.add("f", "32 Hz", "Drive frequency").unwrap();
//! let period = variables.add("period", "1 / f", "").unwrap();
//! assert_eq!(variables.value(period).unwrap().to_string(), "31.25 ms");
//!
//! // a loop is found, however long
//! let f = variables.find("f").unwrap().id();
//! assert!(variables.set_expression(f, "1 / period").is_err());
//!
//! // one line of text to save
//! let saved = variables.to_pref();
//! assert_eq!(Variables::from_pref(&saved), Some(variables));
//! ```
//!
//! # Saving and undo
//!
//! [`Variables::to_pref`] is one line of text for the app to store.
//! [`Variables`] is `Clone` and `PartialEq`, so it can be part of the
//! state a [`History`](crate::history::History) keeps; put it back with
//! `change(cx, |v| *v = earlier)`.

mod panel;

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use gpui_kit::{App, Global, Subscription};

use crate::expr::{self, Expr, ExprError, Quantity, Suggestion, SuggestionKind};
use crate::units::Unit;

pub use panel::VariablesPanel;

/// Which variable, whatever it is called now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VariableId(u64);

/// A named value: a number with or without a unit, or an expression.
#[derive(Clone, Debug, PartialEq)]
pub struct Variable {
    id: VariableId,
    name: String,
    expression: String,
    note: String,
}

impl Variable {
    /// Which one it is; it stays the same when the name changes.
    pub fn id(&self) -> VariableId {
        self.id
    }

    /// What expressions call it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it is set to, without a leading `=`: "32 Hz" or "1 / f".
    pub fn expression(&self) -> &str {
        &self.expression
    }

    /// What it is for, in the user's words; may be empty.
    pub fn note(&self) -> &str {
        &self.note
    }
}

/// Why a variable did not take a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VariableError {
    /// The name breaks the rules for names or is taken.
    Name(String),
    /// The value does not read as an expression.
    Expression(ExprError),
    /// The value would lead back to the variable itself; the names on the
    /// way, first and last the same.
    Circular(Vec<String>),
    /// There is no such variable any more.
    Gone,
}

impl fmt::Display for VariableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VariableError::Name(text) => f.write_str(text),
            VariableError::Expression(e) => e.fmt(f),
            VariableError::Circular(names) => f.write_str(&circular_text(names)),
            VariableError::Gone => f.write_str("the variable is gone"),
        }
    }
}

impl std::error::Error for VariableError {}

fn circular_text(names: &[String]) -> String {
    format!("circular: {}", names.join(" \u{2192} "))
}

/// A list of variables and what each comes to. See the [module](self).
#[derive(Clone, Debug, Default)]
pub struct Variables {
    list: Vec<Variable>,
    /// What each of `list` comes to, kept up to date by every change.
    values: Vec<Result<Quantity, String>>,
    units: Vec<Unit>,
    /// Names that were changed, for the fields that still say the old one.
    renamed: Vec<(String, String)>,
    next: u64,
}

/// Two lists are equal if they hold the same variables in the same order.
impl PartialEq for Variables {
    fn eq(&self, other: &Self) -> bool {
        self.list == other.list && self.units == other.units
    }
}

impl Variables {
    /// An empty list.
    pub fn new() -> Self {
        Variables::default()
    }

    /// Also read these units of the app's own (`Unit::new("px")`) in every
    /// expression. A field's own unit is always read in that field.
    pub fn with_units(mut self, units: impl IntoIterator<Item = Unit>) -> Self {
        self.units = units.into_iter().collect();
        self.work_out();
        self
    }

    /// The variables, in the order they are listed.
    pub fn iter(&self) -> std::slice::Iter<'_, Variable> {
        self.list.iter()
    }

    /// How many there are.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The variable called `name`.
    pub fn find(&self, name: &str) -> Option<&Variable> {
        self.list.iter().find(|v| v.name == name)
    }

    /// The variable with this id.
    pub fn variable(&self, id: VariableId) -> Option<&Variable> {
        self.place(id).map(|i| &self.list[i])
    }

    /// What a variable comes to.
    ///
    /// # Errors
    ///
    /// Why it has no value, in words: an unknown name, units that do not
    /// go together, a circle of references.
    pub fn value(&self, id: VariableId) -> Result<&Quantity, String> {
        match self.place(id) {
            Some(i) => self.values[i].as_ref().map_err(String::clone),
            None => Err(VariableError::Gone.to_string()),
        }
    }

    fn place(&self, id: VariableId) -> Option<usize> {
        self.list.iter().position(|v| v.id == id)
    }

    /// Add a variable at the end.
    ///
    /// # Errors
    ///
    /// If the name breaks the rules ([`expr::check_name`]) or is taken, or
    /// the value does not read as an expression or leads back to itself.
    pub fn add(
        &mut self,
        name: &str,
        expression: &str,
        note: &str,
    ) -> Result<VariableId, VariableError> {
        let id = VariableId(self.next);
        self.check_name(id, name)?;
        self.check_expression(name, expression)?;
        self.next += 1;
        self.list.push(Variable {
            id,
            name: name.into(),
            expression: bare(expression).into(),
            note: note.into(),
        });
        self.work_out();
        Ok(id)
    }

    /// Add a variable of 0 under a name that is free ("var1").
    pub fn add_new(&mut self) -> VariableId {
        let mut n = 1;
        while self.find(&format!("var{n}")).is_some() {
            n += 1;
        }
        let id = VariableId(self.next);
        self.next += 1;
        self.list.push(Variable {
            id,
            name: format!("var{n}"),
            expression: "0".into(),
            note: String::new(),
        });
        self.work_out();
        id
    }

    /// Remove a variable. What refers to it has an error until the name
    /// is back.
    pub fn remove(&mut self, id: VariableId) {
        self.list.retain(|v| v.id != id);
        self.work_out();
    }

    /// Call a variable `name`, here and in every expression that uses it.
    /// A field that keeps an expression changes its own when it is drawn.
    ///
    /// # Errors
    ///
    /// If the name breaks the rules or is taken.
    pub fn rename(&mut self, id: VariableId, name: &str) -> Result<(), VariableError> {
        let i = self.place(id).ok_or(VariableError::Gone)?;
        let old = self.list[i].name.clone();
        if old == name {
            return Ok(());
        }
        self.check_name(id, name)?;
        for v in &mut self.list {
            v.expression = expr::rename(&v.expression, &self.units, &old, name);
        }
        self.list[i].name = name.into();
        // the name now in use stands for this variable and no earlier one
        self.renamed
            .retain(|(from, _)| from != name && *from != old);
        self.renamed.push((old, name.into()));
        self.work_out();
        Ok(())
    }

    /// Set a variable to a value or an expression, with or without a
    /// leading `=`. It may name variables that are not there yet.
    ///
    /// # Errors
    ///
    /// If it does not read as an expression or leads back to the variable.
    /// The variable then stays as it was.
    pub fn set_expression(
        &mut self,
        id: VariableId,
        expression: &str,
    ) -> Result<(), VariableError> {
        let i = self.place(id).ok_or(VariableError::Gone)?;
        self.check_expression(&self.list[i].name, expression)?;
        self.list[i].expression = bare(expression).into();
        self.work_out();
        Ok(())
    }

    /// Set the number of a variable that is only a number, in the unit it
    /// is written in: what dragging it does. Does nothing to one that is
    /// an expression.
    pub fn set_number(&mut self, id: VariableId, number: f64) {
        if let (Some(i), Some(now)) = (self.place(id), self.literal(id)) {
            self.list[i].expression = now.with_shown_number(number).edit_text();
            self.work_out();
        }
    }

    /// The value of a variable that is only a number, with or without a
    /// unit: one that can be dragged.
    pub fn literal(&self, id: VariableId) -> Option<Quantity> {
        let v = self.variable(id)?;
        Expr::parse(&v.expression, &self.units).ok()?.literal()
    }

    /// Say what a variable is for.
    pub fn set_note(&mut self, id: VariableId, note: &str) {
        if let Some(i) = self.place(id) {
            self.list[i].note = note.into();
        }
    }

    fn check_name(&self, id: VariableId, name: &str) -> Result<(), VariableError> {
        expr::check_name(name).map_err(VariableError::Name)?;
        match self.find(name) {
            Some(v) if v.id != id => Err(VariableError::Name(format!("{name} is taken"))),
            _ => Ok(()),
        }
    }

    /// Whether the variable called `name` can be set to `expression`.
    fn check_expression(&self, name: &str, expression: &str) -> Result<(), VariableError> {
        let parsed = Expr::parse(expression, &self.units).map_err(VariableError::Expression)?;
        let uses = |v: &String| -> Vec<String> {
            let named = |e: &Expr| e.names().iter().map(|(n, _)| n.to_string()).collect();
            if v == name {
                return named(&parsed);
            }
            self.find(v)
                .and_then(|v| Expr::parse(&v.expression, &self.units).ok())
                .map_or_else(Vec::new, |e| named(&e))
        };
        match loop_through(name.to_string(), uses) {
            Some(names) => Err(VariableError::Circular(names)),
            None => Ok(()),
        }
    }

    /// Work every variable out, each after those it uses.
    fn work_out(&mut self) {
        let places: HashMap<&str, usize> = self
            .list
            .iter()
            .enumerate()
            .map(|(i, v)| (v.name.as_str(), i))
            .collect();
        let parsed: Vec<Result<Expr, String>> = self
            .list
            .iter()
            .map(|v| Expr::parse(&v.expression, &self.units).map_err(String::from))
            .collect();
        let uses: Vec<Vec<usize>> = parsed
            .iter()
            .map(|e| match e {
                Ok(e) => e
                    .names()
                    .iter()
                    .filter_map(|(name, _)| places.get(name).copied())
                    .collect(),
                Err(_) => Vec::new(),
            })
            .collect();

        // how many of its uses each still waits for, and who waits for it
        let mut waits: Vec<usize> = uses.iter().map(Vec::len).collect();
        let mut used_by = vec![Vec::new(); uses.len()];
        for (i, uses) in uses.iter().enumerate() {
            for &j in uses {
                used_by[j].push(i);
            }
        }
        let mut values: Vec<Option<Result<Quantity, String>>> = vec![None; uses.len()];
        let mut ready: Vec<usize> = (0..uses.len()).filter(|&i| waits[i] == 0).collect();
        while let Some(i) = ready.pop() {
            let value = parsed[i].as_ref().map_err(String::clone).and_then(|e| {
                e.eval(&|name| values[*places.get(name)?].clone())
                    .map_err(String::from)
            });
            values[i] = Some(value);
            for &j in &used_by[i] {
                waits[j] -= 1;
                if waits[j] == 0 {
                    ready.push(j);
                }
            }
        }
        // what never got ready is in a circle or uses something that is
        self.values = values
            .into_iter()
            .enumerate()
            .map(|(i, value)| {
                value.unwrap_or_else(|| {
                    Err(match loop_through(i, |&i| uses[i].clone()) {
                        Some(at) => {
                            let names: Vec<String> =
                                at.iter().map(|&i| self.list[i].name.clone()).collect();
                            circular_text(&names)
                        }
                        None => "it uses a variable that is circular".into(),
                    })
                })
            })
            .collect();
    }

    /// Work out an expression with these variables.
    ///
    /// # Errors
    ///
    /// As [`expr::eval`].
    pub fn eval(&self, text: &str) -> Result<Quantity, ExprError> {
        expr::eval(text, &self.units, &|name| self.lookup(name))
    }

    /// Work out an expression into the number a field holds, whose unit
    /// is `unit` if it has one.
    ///
    /// # Errors
    ///
    /// What to tell the user: the expression has an error, or its result
    /// is not what the field measures.
    pub fn eval_in(&self, text: &str, unit: Option<&Unit>) -> Result<f64, String> {
        let units = self.units_with(unit);
        let value = expr::eval(text, &units, &|name| self.lookup(name))?;
        value
            .in_unit(unit.unwrap_or(&Unit::NUMBER))
            .map_err(|e| e.to_string())
    }

    fn lookup(&self, name: &str) -> Option<Result<Quantity, String>> {
        let i = self.list.iter().position(|v| v.name == name)?;
        Some(self.values[i].clone())
    }

    pub(crate) fn units_with(&self, unit: Option<&Unit>) -> Vec<Unit> {
        self.units.iter().chain(unit).copied().collect()
    }

    /// `text` with the names that variables had before they were renamed
    /// brought up to date. For an expression an app keeps outside of a
    /// field; a field does this to its own.
    pub fn follow_renames(&self, text: &str) -> String {
        let mut text = text.to_string();
        for (from, to) in &self.renamed {
            if self.find(from).is_none() {
                text = expr::rename(&text, &self.units, from, to);
            }
        }
        text
    }

    /// Every variable but `except`, as something to offer while typing.
    pub(crate) fn offered(&self, except: Option<VariableId>) -> Vec<Suggestion> {
        self.list
            .iter()
            .zip(&self.values)
            .filter(|(v, _)| Some(v.id) != except)
            .map(|(v, value)| Suggestion {
                kind: SuggestionKind::Variable,
                name: v.name.clone(),
                detail: match value {
                    Ok(value) => value.to_string(),
                    Err(_) => "error".into(),
                },
                note: v.note.clone(),
            })
            .collect()
    }

    /// The list as one line of text to save.
    pub fn to_pref(&self) -> String {
        let parts: Vec<String> = self
            .list
            .iter()
            .map(|v| format!("{}={}#{}", v.name, escaped(&v.expression), escaped(&v.note)))
            .collect();
        parts.join(";")
    }

    /// The list a saved line holds, with none of the app's own units (add
    /// them with [`with_units`](Self::with_units)). `None` for a line that
    /// is damaged. A variable that has an error is kept with its error.
    pub fn from_pref(line: &str) -> Option<Self> {
        let mut out = Variables::new();
        for part in line.split(';').filter(|_| !line.is_empty()) {
            let (name, rest) = part.split_once('=')?;
            let (expression, note) = rest.split_once('#')?;
            let id = VariableId(out.next);
            out.check_name(id, name).ok()?;
            out.next += 1;
            out.list.push(Variable {
                id,
                name: name.into(),
                expression: unescaped(expression)?,
                note: unescaped(note)?,
            });
        }
        out.work_out();
        Some(out)
    }
}

/// An expression without the `=` in front.
fn bare(expression: &str) -> &str {
    let text = expression.trim();
    text.strip_prefix('=').unwrap_or(text).trim()
}

/// The shortest way from `start` back to itself along what each uses.
fn loop_through<T: Clone + Eq + std::hash::Hash>(
    start: T,
    uses: impl Fn(&T) -> Vec<T>,
) -> Option<Vec<T>> {
    let mut from: HashMap<T, T> = HashMap::new();
    let mut queue = std::collections::VecDeque::from([start.clone()]);
    while let Some(at) = queue.pop_front() {
        for next in uses(&at) {
            if next == start {
                let mut way = vec![start.clone(), at.clone()];
                while let Some(before) = from.get(way.last()?) {
                    way.push(before.clone());
                }
                way.reverse();
                return Some(way);
            }
            if !from.contains_key(&next) {
                from.insert(next.clone(), at.clone());
                queue.push_back(next);
            }
        }
    }
    None
}

/// `text` without the characters a saved line gives a meaning.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '%' | ';' | '#' | '\n' | '\r' => out.push_str(&format!("%{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn unescaped(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut out = parts.next()?.to_string();
    for part in parts {
        let code = u8::from_str_radix(part.get(..2)?, 16).ok()?;
        out.push(char::from(code));
        out.push_str(&part[2..]);
    }
    Some(out)
}

/// The app's variables, as a gpui global.
struct Workspace(Rc<Variables>);

impl Global for Workspace {}

/// The app's variables as they are now.
pub fn get(cx: &App) -> Rc<Variables> {
    cx.try_global::<Workspace>()
        .map(|w| w.0.clone())
        .unwrap_or_default()
}

/// Change the app's variables. Every window is redrawn, and each field
/// drawn that uses one takes its new value and reports it to the app. A
/// change that leaves them as they were does nothing.
pub fn change<R>(cx: &mut App, f: impl FnOnce(&mut Variables) -> R) -> R {
    let before = get(cx);
    let mut after = (*before).clone();
    let result = f(&mut after);
    if after != *before {
        cx.set_global(Workspace(Rc::new(after)));
        cx.refresh_windows();
    }
    result
}

/// Call `f` after each change of the app's variables, to save them or to
/// work something out again. It is called for as long as the subscription
/// is kept.
pub fn observe(cx: &mut App, f: impl Fn(&Variables, &mut App) + 'static) -> Subscription {
    cx.observe_global::<Workspace>(move |cx| {
        let now = get(cx);
        f(&now, cx);
    })
}

/// A seed for a `random` in an expression just typed.
pub(crate) fn draw_seed() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    // the standard library's one source of randomness: each state has
    // keys of its own
    let hash = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    hash as u32
}

#[cfg(test)]
mod tests;
