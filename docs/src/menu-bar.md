# Menu bar

Give your menus once. On macOS they appear in the system's menu bar. On every other platform `MenuBar` draws them along the top of the window, and on a Mac it draws nothing and takes no room.

![A notes app with its menus along the top of the window](images/menu-bar.webp)

```rust,no_run
use gpui_glass::prelude::*;

actions!(notes, [Save, Quit]);

struct Main;

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx)
            .child(MenuBar::new("menus"))
            .child(
                Layout::row("app")
                    .below_menu_bar()
                    .child(Section::new("notes").title("Notes")),
            )
    }
}

fn main() {
    GlassApp::new("Notes")
        .setup(|cx| {
            cx.bind_keys([KeyBinding::new("ctrl-s", Save, None)]);
            cx.on_action(|_: &Save, _| { /* write the file */ });
            cx.on_action(|_: &Quit, cx| cx.quit());
        })
        .menus([
            Menu::new("Notes").items([MenuItem::action("Quit Notes", Quit)]),
            Menu::new("File").items([MenuItem::action("Save", Save)]),
        ])
        .run(|_, _| Main);
}
```

`Menu` and `MenuItem` are gpui's own. The first menu is the app's, and its name is drawn heavier.

## Items

- **Shortcuts** come from your key bindings each time a menu opens. You never type one into a menu.
- **An item is dimmed** when nothing would answer its action. The action is looked for from where the keyboard was, so Copy works while a text box is in use and is dimmed otherwise.
- **Submenus, separators, `checked` and `disabled`** are gpui's. To change one, call `cx.set_menus(..)` with all the menus again.

The keys are under [Mouse and keyboard](reference/input.md#menu-bar).

## Room for the bar

The bar is `menu_bar::height(cx)` points tall, which is 0 on a Mac. It follows the interface scale and density.

| You have | Do this |
| --- | --- |
| A tiled `Layout` | Call `.below_menu_bar()` on the outermost one |
| Floating panels | Add the height to the top of the layout's [`Insets`](floating-panels.md) |
| Something placed by hand, such as a toolbar at the top | Start it that much lower |

## See it on a Mac

`menu_bar::show_on_macos(cx, true)` draws the bar in the window as well, so you can check how the app looks on the other platforms. The `menu_bar` example does it with `GLASS_MENU_BAR=1`.
