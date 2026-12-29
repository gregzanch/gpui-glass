# Split button

Use a `SplitButton` when one command is common and a few related commands belong close by. Press **Merge** to run the default action. Press the arrow to see the alternatives. Choosing **Rebase and merge** runs it once. The next press of **Merge** still runs the default action.

![Merge with its menu of three alternative actions open](images/split-button.webp)

```rust,no_run
use gpui_glass::prelude::*;

# struct Main { last: &'static str, busy: bool }
# impl Main {
# fn button(&self, cx: &mut Context<Self>) -> impl IntoElement {
SplitButton::new("merge", "Merge", cx.press(|app| app.last = "Merge"))
    .item("Merge and delete branch", cx.press(|app| app.last = "Merge and delete branch"))
    .item("Rebase and merge", cx.press(|app| app.last = "Rebase and merge"))
    .item("Squash and merge", cx.press(|app| app.last = "Squash and merge"))
    .disabled(self.busy)
# }}
```

Each `.item` adds one command in display order. With no items the control is a [primary button](controls.md#buttons). Use `.menu_icon(icon)` to replace the chevron and `.menu_label("Merge options")` to name the icon button for screen readers and tests. Its default name is “More options for Merge”.

Tab stops on each half. Enter or Space presses it. In the menu, use Up or Down to move, Enter to choose, or Escape to cancel. Clicking outside also closes the menu. `.disabled(true)` turns off both halves.

Run `cargo run --example widgets` to try it in **Choices**. The example displays the last action beside the button and leaves your repository untouched.
