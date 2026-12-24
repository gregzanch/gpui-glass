# Command runner

`CommandRunner` is a bar that opens over the window, takes a few letters and runs the command they mean, like macOS Spotlight or the command palette in VS Code.

![The command runner open over a small modeling app](images/commands.webp)

Keep one per window, and draw it as the last child of the root view:

```rust,no_run
use gpui_glass::command_runner;
use gpui_glass::prelude::*;

actions!(cad, [JoinBodies]);

struct Main {
    runner: Entity<CommandRunner>,
}

impl Main {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let main = cx.entity().downgrade();
        let commands = [
            Command::action("Join bodies", JoinBodies)
                .description("Merge the selected bodies into one.")
                .keywords(["union", "combine"]),
            Command::new("collapse", "Collapse all layers", move |_, cx| {
                main.update(cx, |main, cx| main.collapse_layers(cx)).ok();
            })
            .description("Close every group in the layer list."),
        ];
        Main { runner: cx.new(|cx| CommandRunner::new(window, cx).commands(commands)) }
    }

    fn collapse_layers(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx)
            .key_context("Cad")
            .on_action(cx.listener(|_, _: &JoinBodies, _, cx| cx.notify()))
            .child("the app")
            .child(self.runner.clone())
    }
}

fn main() {
    GlassApp::new("CAD")
        .setup(|cx| {
            command_runner::bind_key(cx, command_runner::TOGGLE_KEY);
            cx.bind_keys([KeyBinding::new("j", JoinBodies, Some("Cad"))]);
        })
        .run(Main::new);
}
```

`TOGGLE_KEY` is Cmd+Shift+P on macOS and Ctrl+Shift+P elsewhere. No key is bound until you call `bind_key`. `open`, `close` and `toggle` do the same from code, and a menu item can use the `ToggleCommandRunner` action.

## Commands

| Make one with | It runs | Its shortcut |
| --- | --- | --- |
| `Command::action(name, action)` | The action, sent to where the keyboard was | Looked up from your key bindings |
| `Command::new(id, name, closure)` | The closure | The one you give to `.shortcut("cmd-shift-l")`, for show only |

Both take `.description(..)`, `.keywords([..])` (searched, not shown), `.icon(..)` and `.disabled(..)`. A disabled command is listed last and dimmed.

When what can be done changes, hand the runner new commands with `set_commands`.

## What it finds

The bar opens empty. Suggestions come with the first letter, or with Down, which lists everything. `.show_all(true)` lists everything at once.

A command is found by the start of any word in its name, by initials ("cal" for "Collapse all layers"), by a keyword, or by a word of its description. When nothing fits, one wrong letter is forgiven. Among commands that match about as well, the one used last comes first.

`.placeholder(..)` changes the gray text in the empty bar, and `.max_rows(..)` how many suggestions show before the list scrolls (7 unless you say).

## Remember recent commands

Save `recent()` when a command runs, and hand it back at the next start with `.with_recent(..)`:

```rust,no_run
use gpui_glass::command_runner::CommandRunnerEvent;
use gpui_glass::prelude::*;
# struct Main;
# fn store(_: String) {}
# fn f(saved: &str, window: &mut Window, cx: &mut Context<Main>) {

let ids: Vec<String> = saved.split(',').map(str::to_string).collect();
let runner = cx.new(|cx| CommandRunner::new(window, cx).with_recent(ids));

cx.subscribe(&runner, |_, runner, event, cx| {
    if let CommandRunnerEvent::Ran(_) = event {
        store(runner.read(cx).recent().join(","));
    }
})
.detach();
# }
```

This needs ids without commas. An action's id is its name, so only the ids you choose matter.

## Keys and focus

When the runner closes, the keyboard goes back to where it was, and then the command runs. An action is heard as if its key had been pressed there. If nothing had the keyboard, only handlers added with `cx.on_action` hear it.

> [!IMPORTANT]
> Give your root view a `key_context` and bind the app's keys in it, as above. Then a letter you have bound is typed into the runner while it is open. gpui handles a binding with no context before any text box sees the key.

The runner's own keys are under [Mouse and keyboard](reference/input.md#command-runner).
