//! The text box behind a value readout: [`ValueEditor`], its Tab stop, and the keys that nudge an open value.

use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{ChangeHandler, CommitHandler, Scrub, ScrubPace};

/// The text box behind a value readout, kept per field across frames.
pub struct ValueEditor {
    pub(super) input: Entity<InputState>,
    /// The closed field's stop in the tab order; see [`tab_stop`].
    tab_proxy: FocusHandle,
    pub(super) editing: bool,
    pub(super) error: Option<String>,
    pub(super) on_commit: Option<CommitHandler>,
    /// What Up and Down do while the box is open.
    nudge: Option<Nudge>,
    /// The text the box was opened with or last set to by a nudge;
    /// anything else in it was typed.
    opened_text: String,
    /// An arrow press waiting for typed text to reach the model first.
    pending_nudge: Option<(f64, ScrubPace)>,
    /// The box was closed with Enter or Escape and the keyboard is back on
    /// the field's tab stop, which for once does not open it again.
    resting: bool,
    _subscription: Subscription,
}

/// What the Up and Down keys do to an open value box: move the value as
/// a short drag on it would.
#[derive(Clone)]
pub(super) struct Nudge {
    /// The value the row was last drawn with.
    pub(super) value: f64,
    pub(super) scrub: Scrub,
    /// Points of drag one plain press stands for.
    pub(super) points: f64,
    /// Writes a value as the field opens it for typing (with its unit,
    /// if it has one), so the text a nudge leaves in the box reads back
    /// as the same value.
    pub(super) text: EditText,
    pub(super) on_change: Option<ChangeHandler<f64>>,
}

/// Writes a value as the text its field opens for typing.
pub(super) type EditText = Rc<dyn Fn(f64) -> String>;

impl ValueEditor {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this: &mut ValueEditor, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    this.commit(false, window, cx);
                    if !this.editing {
                        this.rest(window, cx);
                    }
                }
                InputEvent::Blur => this.commit(true, window, cx),
                _ => {}
            },
        );
        ValueEditor {
            input,
            tab_proxy: cx.focus_handle().tab_stop(true),
            editing: false,
            error: None,
            on_commit: None,
            nudge: None,
            opened_text: String::new(),
            pending_nudge: None,
            resting: false,
            _subscription: subscription,
        }
    }

    pub(super) fn begin(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = true;
        self.resting = false;
        self.error = None;
        self.pending_nudge = None;
        self.opened_text.clone_from(&text);
        self.input.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        cx.notify();
    }

    /// Apply the typed text. A bad value keeps the box open to be fixed,
    /// unless `leaving` (focus or the pointer went elsewhere): then the
    /// box closes and the readout shows the error color.
    fn commit(&mut self, leaving: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editing {
            return;
        }
        let text = self.input.read(cx).value().to_string();
        let result = match self.on_commit.clone() {
            Some(f) => f(&text, window, cx),
            None => Ok(()),
        };
        match result {
            Ok(()) => {
                self.editing = false;
                self.error = None;
            }
            Err(e) => {
                self.editing = !leaving;
                self.error = Some(e);
            }
        }
        cx.notify();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.editing = false;
        cx.notify();
    }

    /// The box has closed under the keyboard (Enter or Escape): keep the
    /// keyboard on this field, closed, so that Tab goes on from here. With
    /// the text box gone the focus would otherwise be on nothing, and no
    /// key would do anything until the next click.
    fn rest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.resting = true;
        self.tab_proxy.focus(window, cx);
        cx.notify();
    }

    /// Up (`dir` 1) or Down (-1) in the open box. Typed text is applied
    /// first, as Enter would (a value that will not parse stays to be
    /// fixed), and the nudge then starts from what the row shows next.
    fn nudge(&mut self, dir: f64, pace: ScrubPace, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editing {
            return;
        }
        let text = self.input.read(cx).value().to_string();
        if text == self.opened_text {
            return self.apply_nudge(dir, pace, window, cx);
        }
        let result = match self.on_commit.clone() {
            Some(f) => f(&text, window, cx),
            None => Ok(()),
        };
        self.error = result.err();
        if self.error.is_none() {
            self.opened_text = text;
            self.pending_nudge = Some((dir, pace));
            // the row is drawn again with the typed value, and nudges then
            window.refresh();
        }
        cx.notify();
    }

    /// Move the value one press and show it in the box, selected.
    fn apply_nudge(
        &mut self,
        dir: f64,
        pace: ScrubPace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self.editing;
        let Some(nudge) = self.nudge.as_mut().filter(|_| open || self.resting) else {
            return;
        };
        let next = nudge.scrub.nudged(nudge.value, dir, pace, nudge.points);
        if next == nudge.value {
            return;
        }
        // presses before the row is drawn again add up
        nudge.value = next;
        let (on_change, nudge) = (nudge.on_change.clone(), nudge.clone());
        self.error = None;
        if open {
            let text = (nudge.text)(next);
            self.opened_text.clone_from(&text);
            self.input.update(cx, |state, cx| {
                state.set_value(text, window, cx);
                state.select_all(window, cx);
            });
        }
        if let Some(f) = on_change {
            f(next, window, cx);
        }
        cx.notify();
    }
}

/// Hand a value editor this frame's [`Nudge`], and run an arrow press that
/// was waiting for typed text to be applied.
pub(super) fn set_nudge(
    editor: &Entity<ValueEditor>,
    nudge: Nudge,
    window: &mut Window,
    cx: &mut App,
) {
    let pending = editor.update(cx, |ed, _| {
        ed.nudge = Some(nudge);
        ed.pending_nudge.take()
    });
    if let Some((dir, pace)) = pending {
        let editor = editor.clone();
        window.defer(cx, move |window, cx| {
            editor.update(cx, |ed, cx| ed.apply_nudge(dir, pace, window, cx))
        });
    }
}

/// A closed value field's stop in the tab order. Tab (or Shift-Tab) from
/// the field before it lands here, and that opens this field for typing
/// with `text`, as a click on it would; the field it came from commits as
/// focus leaves it. The stop is a point out of the layout flow, so only
/// the keyboard reaches it: a press on the readout still scrubs or opens
/// it as before. An open field has no stop of its own (its text box is
/// one), so Shift-Tab from it goes to the field before.
///
/// After Enter or Escape closes the box the keyboard rests here with the
/// field closed ([`ValueEditor::rest`]): Tab moves on, Enter opens the box
/// again and Up and Down nudge the value as they do in the open box.
pub(super) fn tab_stop(
    editor: &Entity<ValueEditor>,
    text: &str,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let (proxy, resting) = {
        let ed = editor.read(cx);
        (ed.tab_proxy.clone(), ed.resting)
    };
    let focused = proxy.is_focused(window);
    if resting && !focused {
        // the keyboard has moved on: the next visit opens the field again
        editor.update(cx, |ed, _| ed.resting = false);
    }
    if focused && !resting {
        let (editor, text) = (editor.clone(), text.to_string());
        // open it once this frame is drawn, not while it is being built
        window.defer(cx, move |window, cx| {
            editor.update(cx, |ed, cx| {
                if !ed.editing {
                    ed.begin(text, window, cx)
                }
            })
        });
        return None;
    }
    let (keys, text) = (editor.clone(), text.to_string());
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .size(px(1.0))
            .track_focus(&proxy)
            .when(focused, |d| {
                d.on_key_down(
                    move |e: &KeyDownEvent, window, cx| match e.keystroke.key.as_str() {
                        "enter" => {
                            cx.stop_propagation();
                            let text = text.clone();
                            keys.update(cx, |ed, cx| ed.begin(text, window, cx));
                        }
                        key @ ("up" | "down") => {
                            cx.stop_propagation();
                            let dir = if key == "up" { 1.0 } else { -1.0 };
                            let pace = ScrubPace::from_modifiers(&e.keystroke.modifiers);
                            keys.update(cx, |ed, cx| ed.apply_nudge(dir, pace, window, cx));
                        }
                        _ => {}
                    },
                )
            })
            .into_any_element(),
    )
}

/// Whether the keyboard rests on a closed value field (see [`tab_stop`]),
/// which then shows the focus color.
pub(super) fn at_rest(editor: &Entity<ValueEditor>, window: &Window, cx: &App) -> bool {
    let ed = editor.read(cx);
    ed.resting && ed.tab_proxy.is_focused(window) && window.last_input_was_keyboard()
}

/// The open text box of a value editor: Escape cancels, Up and Down
/// nudge the value (Shift fine, Cmd/Ctrl coarse), and a press anywhere
/// outside it commits the value like Enter and lets go of the keyboard.
pub(super) fn editing_box(editor: Entity<ValueEditor>, input: Input) -> Div {
    let keys = editor.clone();
    let keys_for_mac = editor.clone();
    let boxed = div()
        .on_key_down(
            move |e: &KeyDownEvent, window, cx| match e.keystroke.key.as_str() {
                "escape" => keys.update(cx, |ed, cx| {
                    ed.cancel(cx);
                    ed.rest(window, cx);
                }),
                key @ ("up" | "down") => {
                    cx.stop_propagation();
                    let dir = if key == "up" { 1.0 } else { -1.0 };
                    let pace = ScrubPace::from_modifiers(&e.keystroke.modifiers);
                    keys.update(cx, |ed, cx| ed.nudge(dir, pace, window, cx));
                }
                // Tab commits like Enter, then moves on (Shift-Tab back) in
                // the order last drawn, where this box is still a stop; a
                // value that will not parse keeps the box and the keyboard
                "tab" => {
                    cx.stop_propagation();
                    let ok = keys.update(cx, |ed, cx| {
                        ed.commit(false, window, cx);
                        !ed.editing
                    });
                    if ok {
                        if e.keystroke.modifiers.shift {
                            window.focus_prev(cx)
                        } else {
                            window.focus_next(cx)
                        }
                    }
                }
                _ => {}
            },
        )
        .on_mouse_down_out(move |_, window, cx| {
            if editor.read(cx).editing {
                editor.update(cx, |ed, cx| ed.commit(true, window, cx));
                window.blur(cx);
            }
        })
        .child(input);
    mac_nudge_keys(boxed, keys_for_mac)
}

/// On macOS the text box binds Cmd+Up and Cmd+Down (to the start and the
/// end of the text) and their Shift forms (select to there). gpui runs a
/// bound key's action and never sends the key to `on_key_down`, so the
/// coarse nudge would be lost on a Mac alone. This takes the four actions
/// on their way down to the box and nudges instead: Cmd is coarse, and
/// Shift wins and is fine, as [`ScrubPace::from_modifiers`] has it. Other
/// platforms bind these actions to Home and End keys, which stay the
/// box's own.
#[cfg(target_os = "macos")]
fn mac_nudge_keys(boxed: Div, editor: Entity<ValueEditor>) -> Div {
    use gpui_kit::component::input::{MoveToEnd, MoveToStart, SelectToEnd, SelectToStart};

    fn nudge<A: Action>(
        boxed: Div,
        editor: &Entity<ValueEditor>,
        dir: f64,
        pace: ScrubPace,
    ) -> Div {
        let editor = editor.clone();
        boxed.capture_action(move |_: &A, window, cx| {
            cx.stop_propagation();
            editor.update(cx, |ed, cx| ed.nudge(dir, pace, window, cx));
        })
    }

    let boxed = nudge::<MoveToStart>(boxed, &editor, 1.0, ScrubPace::Coarse);
    let boxed = nudge::<MoveToEnd>(boxed, &editor, -1.0, ScrubPace::Coarse);
    let boxed = nudge::<SelectToStart>(boxed, &editor, 1.0, ScrubPace::Fine);
    nudge::<SelectToEnd>(boxed, &editor, -1.0, ScrubPace::Fine)
}

/// Only a Mac's text box takes the nudge keys for itself.
#[cfg(not(target_os = "macos"))]
fn mac_nudge_keys(boxed: Div, _editor: Entity<ValueEditor>) -> Div {
    boxed
}
