actions!(editor, [Delete, Export]);

const CONTEXT: &str = "Editor";

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Move,
}

const TOOLS: &[(Tool, &str)] = &[(Tool::Select, "V"), (Tool::Move, "G")];

struct Editor {
    focus: FocusHandle,
    tool: Tool,
    parts: usize,
}

/// Call this in `GlassApp::setup`.
fn bind_keys(cx: &mut App) {
    let export = if cfg!(target_os = "macos") {
        "cmd-e"
    } else {
        "ctrl-e"
    };
    cx.bind_keys([
        KeyBinding::new("backspace", Delete, Some(CONTEXT)),
        KeyBinding::new(export, Export, Some(CONTEXT)),
    ]);
}

impl Editor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Editor {
            focus,
            tool: Tool::Select,
            parts: 3,
        }
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx)
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|editor, _: &Delete, _, cx| {
                editor.parts = editor.parts.saturating_sub(1);
                cx.notify();
            }))
            .on_action(cx.listener(|_, _: &Export, _, _| { /* write the file */ }))
            .on_key_down(cx.listener(|editor, e: &KeyDownEvent, window, cx| {
                if !editor.focus.is_focused(window) {
                    return;
                }
                if let Some(tool) = tool_for_key(&e.keystroke, TOOLS) {
                    editor.tool = tool;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(widgets::caption(format!("{} parts", self.parts), cx))
    }
}
