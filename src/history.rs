//! Undo and redo: the changes made to an app's state, oldest first, to
//! step back and forth through.
//!
//! [`History`] keeps whole states, not commands. After anything that may
//! have changed the state, the app hands it the state as it is now
//! ([`History::record`]); a state that differs from the last becomes a
//! new entry with a name. Undo, redo and a jump to any entry hand back
//! the state to restore. This suits state that is cheap to clone and
//! compare: a form's values, a scene's parameters, a layout.
//!
//! Quick changes of the same name are one entry, so a slider dragged
//! through a hundred values is one undo.
//!
//! ```
//! use gpui_glass::history::History;
//! use std::time::Instant;
//!
//! let mut history = History::new("Opened");
//! let now = Instant::now();
//! history.record(1.0_f64, |_| "Gain".into(), now);
//! history.record(2.5, |_| "Gain".into(), now + std::time::Duration::from_secs(5));
//! assert_eq!(history.undo(), Some(&1.0));
//! assert_eq!(history.redo(), Some(&2.5));
//! let names: Vec<&str> = history.entries().iter().map(|e| e.label.as_str()).collect();
//! assert_eq!(names, ["Opened", "Gain"]);
//! ```

use std::time::{Duration, Instant};

/// Changes of the same name made closer together than this are one
/// change, unless told otherwise: a value being scrubbed or typed.
pub const MERGE_WINDOW: Duration = Duration::from_millis(1000);
/// The most changes kept unless told otherwise; the oldest go first.
pub const MOST_ENTRIES: usize = 200;

/// The state as one change left it.
#[derive(Clone, Debug)]
pub struct Entry<S> {
    /// What the change was, for a list of them: "Gain", "Moved source".
    pub label: String,
    /// The state after the change.
    pub state: S,
    /// When the change was made, or last added to.
    pub when: Instant,
}

/// The changes made to a state of type `S`, and which of them the app is
/// at. See the [module](self).
#[derive(Clone, Debug)]
pub struct History<S> {
    entries: Vec<Entry<S>>,
    /// The entry the state is at; those after it were undone.
    at: usize,
    /// What the first entry is called.
    start: String,
    merge_window: Duration,
    most: usize,
}

impl<S: Clone + PartialEq> History<S> {
    /// An empty history. The first state recorded is where it starts, and
    /// is called `start` ("Opened plan.json", "New file").
    pub fn new(start: impl Into<String>) -> Self {
        Self {
            entries: Vec::new(),
            at: 0,
            start: start.into(),
            merge_window: MERGE_WINDOW,
            most: MOST_ENTRIES,
        }
    }

    /// Changes of the same name closer together than `window` are one
    /// entry. [`MERGE_WINDOW`] unless told; zero keeps every change apart.
    pub fn merge_window(mut self, window: Duration) -> Self {
        self.merge_window = window;
        self
    }

    /// Keep at most `most` entries (at least 2: where it started and one
    /// change). [`MOST_ENTRIES`] unless told.
    pub fn capacity(mut self, most: usize) -> Self {
        self.most = most.max(2);
        self
    }

    /// Forgets every change; the next state recorded is where the history
    /// starts, called `start`.
    pub fn clear(&mut self, start: impl Into<String>) {
        self.entries.clear();
        self.at = 0;
        self.start = start.into();
    }

    /// Every entry, oldest first.
    pub fn entries(&self) -> &[Entry<S>] {
        &self.entries
    }

    /// The index of the entry the state is at.
    pub fn at(&self) -> usize {
        self.at
    }

    /// Whether there is a change to step back from.
    pub fn can_undo(&self) -> bool {
        self.at > 0
    }

    /// Whether a change was undone and can be made again.
    pub fn can_redo(&self) -> bool {
        self.at + 1 < self.entries.len()
    }

    /// Takes note of the state as it is at `now`. A state that differs
    /// from the entry the history is at becomes a new entry after it,
    /// named by `label` from the state before, and what was undone is
    /// dropped. Returns whether anything changed.
    pub fn record(&mut self, state: S, label: impl FnOnce(&S) -> String, now: Instant) -> bool {
        let Some(current) = self.entries.get(self.at) else {
            self.entries = vec![Entry {
                label: self.start.clone(),
                state,
                when: now,
            }];
            self.at = 0;
            return true;
        };
        if current.state == state {
            return false;
        }
        let label = label(&current.state);
        // the first entry is where the history starts and is never added to
        let continued = self.at > 0
            && current.label == label
            && now.saturating_duration_since(current.when) < self.merge_window;
        self.entries.truncate(self.at + 1);
        if continued {
            let entry = &mut self.entries[self.at];
            entry.state = state;
            entry.when = now;
            return true;
        }
        self.entries.push(Entry {
            label,
            state,
            when: now,
        });
        if self.entries.len() > self.most {
            self.entries.remove(0);
        }
        self.at = self.entries.len() - 1;
        true
    }

    /// Goes to entry `index` and gives the state to restore; `None` when
    /// the history is there already or there is no such entry.
    pub fn jump(&mut self, index: usize) -> Option<&S> {
        if index == self.at {
            return None;
        }
        let entry = self.entries.get(index)?;
        self.at = index;
        Some(&entry.state)
    }

    /// Steps back one change and gives the state to restore; `None` at
    /// the start.
    pub fn undo(&mut self) -> Option<&S> {
        self.jump(self.at.checked_sub(1)?)
    }

    /// Makes the change undone last again and gives the state to restore;
    /// `None` when nothing was undone.
    pub fn redo(&mut self) -> Option<&S> {
        self.jump(self.at + 1)
    }

    /// Says what the state really is at the entry the history is at. A
    /// state is not always restored to the letter (a file it named may be
    /// gone); without this the difference would be recorded as a change
    /// of the user's.
    pub fn settle(&mut self, state: S) {
        if let Some(entry) = self.entries.get_mut(self.at) {
            entry.state = state;
        }
    }
}

/// How long ago `when` was at `now`, in a word or two: "now", "42 s",
/// "2 min", "3 h". For the list of changes.
pub fn ago(when: Instant, now: Instant) -> String {
    let seconds = now.saturating_duration_since(when).as_secs();
    match seconds {
        0..=4 => "now".into(),
        5..=59 => format!("{seconds} s"),
        60..=3599 => format!("{} min", seconds / 60),
        _ => format!("{} h", seconds / 3600),
    }
}

#[cfg(test)]
mod tests {
    use super::{ago, History, MERGE_WINDOW, MOST_ENTRIES};
    use std::time::{Duration, Instant};

    fn label(name: &'static str) -> impl FnOnce(&i32) -> String {
        move |_| name.to_string()
    }

    /// A history of the states 0, 1, 2, 3, each its own change.
    fn four(start: Instant) -> History<i32> {
        let mut history = History::new("Start");
        for (state, name) in [(0, "a"), (1, "b"), (2, "c"), (3, "d")] {
            let now = start + Duration::from_secs(10 * state as u64);
            history.record(state, label(name), now);
        }
        history
    }

    #[test]
    fn changes_are_kept_in_order_and_stepped_through() {
        let start = Instant::now();
        let mut history = four(start);
        let labels: Vec<&str> = history.entries().iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["Start", "b", "c", "d"]);
        assert_eq!(history.at(), 3);
        assert_eq!(history.undo().copied(), Some(2));
        assert_eq!(history.undo().copied(), Some(1));
        assert!(history.can_undo() && history.can_redo());
        assert_eq!(history.redo().copied(), Some(2));
        assert_eq!(history.jump(0).copied(), Some(0));
        assert_eq!(history.undo(), None);
        assert_eq!(history.jump(0), None);
        assert_eq!(history.jump(9), None);
        assert_eq!(history.at(), 0);
    }

    #[test]
    fn a_state_already_on_record_is_no_change() {
        let start = Instant::now();
        let mut history = four(start);
        assert!(!history.record(3, label("again"), start + Duration::from_secs(99)));
        assert_eq!(history.entries().len(), 4);
    }

    #[test]
    fn a_change_after_an_undo_drops_what_was_undone() {
        let start = Instant::now();
        let mut history = four(start);
        history.jump(1);
        assert!(history.record(7, label("new"), start + Duration::from_secs(99)));
        let states: Vec<i32> = history.entries().iter().map(|e| e.state).collect();
        assert_eq!(states, [0, 1, 7]);
        assert!(!history.can_redo());
    }

    #[test]
    fn quick_changes_of_one_kind_are_one_entry() {
        let start = Instant::now();
        let mut history = History::new("Start");
        history.record(0, label("x"), start);
        let step = MERGE_WINDOW / 4;
        for state in 1..=8 {
            history.record(state, label("Gain"), start + step * state as u32);
        }
        assert_eq!(history.entries().len(), 2);
        assert_eq!(history.entries()[1].state, 8);
        // another kind of change, or the same after a pause, is a new entry
        history.record(9, label("Depth"), start + step * 9);
        history.record(10, label("Depth"), start + step * 9 + MERGE_WINDOW * 2);
        assert_eq!(history.entries().len(), 4);
        // the first entry is never written over
        let mut fresh = History::new("Gain");
        fresh.record(0, label("Gain"), start);
        fresh.record(1, label("Gain"), start);
        assert_eq!(fresh.entries().len(), 2);
    }

    #[test]
    fn the_merge_window_is_the_apps_to_set() {
        let start = Instant::now();
        let mut apart = History::new("Start").merge_window(Duration::ZERO);
        for state in 0..4 {
            apart.record(state, label("Gain"), start);
        }
        assert_eq!(apart.entries().len(), 4);
    }

    #[test]
    fn the_oldest_changes_go_when_there_are_too_many() {
        let start = Instant::now();
        let mut history = History::new("Start");
        for state in 0..(MOST_ENTRIES as i32 + 10) {
            let now = start + Duration::from_secs(10 * state as u64);
            history.record(state, label("x"), now);
        }
        assert_eq!(history.entries().len(), MOST_ENTRIES);
        assert_eq!(history.at(), MOST_ENTRIES - 1);
        assert_eq!(history.entries()[0].state, 10);
        // a smaller history, and never one too small to undo in
        let mut small = History::new("Start").capacity(0);
        for state in 0..5 {
            small.record(
                state,
                label("x"),
                start + Duration::from_secs(10 * state as u64),
            );
        }
        let states: Vec<i32> = small.entries().iter().map(|e| e.state).collect();
        assert_eq!(states, [3, 4]);
    }

    #[test]
    fn clearing_starts_over_and_settling_corrects_the_entry() {
        let start = Instant::now();
        let mut history = four(start);
        history.settle(30);
        assert!(!history.record(30, label("x"), start));
        history.clear("Opened a.json");
        assert!(history.entries().is_empty() && !history.can_undo());
        history.record(5, label("x"), start);
        assert_eq!(history.entries()[0].label, "Opened a.json");
    }

    #[test]
    fn times_read_in_round_units() {
        let start = Instant::now();
        let after = |seconds: u64| ago(start, start + Duration::from_secs(seconds));
        assert_eq!(after(2), "now");
        assert_eq!(after(42), "42 s");
        assert_eq!(after(125), "2 min");
        assert_eq!(after(7300), "2 h");
        assert_eq!(ago(start + Duration::from_secs(5), start), "now");
    }
}
