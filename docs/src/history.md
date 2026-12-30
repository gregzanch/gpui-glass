# Undo history

`History<S>` keeps whole states of your app and steps back and forth through them. It suits state that is cheap to clone and compare: a form's values, a scene's parameters, a layout.

```rust
use std::time::Instant;
use gpui_glass::history::History;

#[derive(Clone, PartialEq, Debug)]
struct State { gain: f64, muted: bool }

let mut state = State { gain: 0.5, muted: false };
let mut history = History::new("Opened");

// hand the state over after anything that may have changed it
history.record(state.clone(), |_| "Opened".into(), Instant::now());
state.muted = true;
history.record(state.clone(), |_| "Mute".into(), Instant::now());

if let Some(earlier) = history.undo() {
    state = earlier.clone();
}
assert!(!state.muted);
```

The first state you record is where the history starts. After that, a state equal to the last one is ignored, so it is fine to call `record` on every draw. The closure names the change, and gets the previous state to compare with.

- **A dragged slider is one undo.** Changes with the same name less than a second apart become one entry. `.merge_window(duration)` changes that. A drag with a longer pause in it becomes two, unless you record in the slider's [`on_change_end`](numbers.md#when-a-drag-ends).
- **It keeps 200 entries**, or as many as `.capacity(n)` says.
- `entries()` and `at()` are for a list of changes, `jump(index)` goes to one, and `history::ago(when, now)` writes how long ago it was.
- `can_undo()` and `can_redo()` say when to disable the buttons.

If restoring a state adjusts it, for example by clamping a value, call `settle(state)` with what it became. Otherwise the next `record` sees a difference and adds an entry.

[Variables](expressions.md#variables) can be part of the state: `Variables` is `Clone` and `PartialEq`. Put them back with `variables::change(cx, |v| *v = earlier)`.
