//! What to offer while an expression is typed.

use std::ops::Range;

use super::functions::{CONSTANTS, FUNCTIONS};
use super::number_text;
use super::parse::{in_name, starts_name};

/// What a [`Suggestion`] is the name of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuggestionKind {
    /// One of the app's variables.
    Variable,
    /// A function of the language.
    Function,
    /// A constant of the language.
    Constant,
}

/// A name to offer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    /// What it names.
    pub kind: SuggestionKind,
    /// The name.
    pub name: String,
    /// What it stands for: a value, or how a function is called.
    pub detail: String,
    /// More about it; empty if there is nothing more.
    pub note: String,
}

impl Suggestion {
    /// What goes into the text in place of the word: a function opens its
    /// parenthesis.
    pub fn insert(&self) -> String {
        match self.kind {
            SuggestionKind::Function => format!("{}(", self.name),
            _ => self.name.clone(),
        }
    }
}

/// The name being typed where the caret is, as bytes of `text`: `None`
/// between names and in the unit of a number, where nothing is offered.
pub fn word_at(text: &str, caret: usize) -> Option<Range<usize>> {
    let before = text.get(..caret)?;
    let start = before
        .char_indices()
        .rev()
        .take_while(|(_, c)| in_name(*c))
        .last()
        .map(|(i, _)| i)?;
    if !before[start..].starts_with(starts_name) {
        return None;
    }
    // "32 h": the word is the unit of the number before it
    let lead = before[..start].trim_end();
    let last = lead
        .rsplit(|c: char| !(in_name(c) || c == '.'))
        .next()
        .unwrap_or("");
    if last.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let end = text[caret..]
        .find(|c| !in_name(c))
        .map_or(text.len(), |n| caret + n);
    Some(start..end)
}

/// What to offer for the first letters `typed`: `variables` that start
/// with them, then those that hold them, then functions and constants.
/// The case of the letters does not matter.
pub fn suggestions(
    typed: &str,
    variables: impl IntoIterator<Item = Suggestion>,
) -> Vec<Suggestion> {
    let typed = typed.to_ascii_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let place = |s: &Suggestion| s.name.to_ascii_lowercase().find(&typed);
    let (mut found, mut inside): (Vec<_>, Vec<_>) = variables
        .into_iter()
        .filter(|s| place(s).is_some())
        .partition(|s| place(s) == Some(0));
    // the name typed in full comes first
    found.sort_by_key(|s| s.name.len() != typed.len());
    found.append(&mut inside);
    let functions = FUNCTIONS.iter().map(|f| Suggestion {
        kind: SuggestionKind::Function,
        name: f.name.into(),
        detail: f.usage.into(),
        note: f.about.into(),
    });
    let constants = CONSTANTS.iter().map(|(name, value, about)| Suggestion {
        kind: SuggestionKind::Constant,
        name: (*name).into(),
        detail: number_text(*value),
        note: (*about).into(),
    });
    found.extend(functions.chain(constants).filter(|s| place(s) == Some(0)));
    found
}
