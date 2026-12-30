struct Main {
    gain: f64,
    history: History<f64>,
    /// A mouse button is down, so more changes may follow.
    pressed: bool,
    /// The name of a change that is not in the history yet.
    unrecorded: Option<&'static str>,
}

impl Main {
    /// Every change that can be undone goes through here. A typed value or
    /// an arrow key is recorded at once, a drag when it ends.
    fn edit(&mut self, name: &'static str, change: impl FnOnce(&mut Self)) {
        if self.unrecorded.is_some_and(|other| other != name) {
            self.record();
        }
        change(self);
        self.unrecorded = Some(name);
        if !self.pressed {
            self.record();
        }
    }

    fn record(&mut self) {
        if let Some(name) = self.unrecorded.take() {
            self.history
                .record(self.gain, |_| name.to_string(), Instant::now());
        }
    }

    fn undo(&mut self) {
        self.record();
        if let Some(gain) = self.history.undo() {
            self.gain = *gain;
        }
    }
}

/// Draws nothing. Tells the view when a mouse button goes down or up,
/// wherever the pointer is. Make it a child of the root.
fn watch_presses(cx: &Context<Main>) -> impl IntoElement + use<> {
    let main = cx.entity();
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let down = main.clone();
            window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    down.update(cx, |main, _| main.pressed = true);
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    main.update(cx, |main, cx| {
                        main.pressed = false;
                        main.record();
                        cx.notify();
                    });
                }
            });
        },
    )
    .absolute()
    .size_0()
}
