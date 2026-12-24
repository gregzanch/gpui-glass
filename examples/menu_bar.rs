//! The app's menus: the system's menu bar on a Mac, and a slim bar in the
//! window that works the same way everywhere else.
//!
//! ```text
//! cargo run --example menu_bar
//! ```
//!
//! - The menus are said once, in [`menus`]; each item shows the shortcut
//!   that [`bind_keys`] gave its action.
//! - Undo, Cut, Copy, Paste and Select All are the text box's own actions:
//!   they are dimmed until it has the keyboard.
//! - Show Grid carries a check mark, so the menus are set again when it
//!   changes.
//! - F10 opens the first menu from the keyboard.
//!
//! On a Mac, `GLASS_MENU_BAR=1` draws the bar in the window as well.

mod common;

use std::sync::Arc;

use gpui_glass::app;
use gpui_glass::app_layout::{Layout, Section};
use gpui_glass::bind::Bind;
use gpui_glass::icons::Assets;
use gpui_glass::menu_bar::{self, MenuBar};
use gpui_glass::settings::{self, InterfaceSettings, ZoomIn, ZoomOut, ZoomReset};
use gpui_glass::theme::{self, pal};
use gpui_glass::widgets;
use gpui_kit::component::input;
use gpui_kit::*;

actions!(
    menu_bar_example,
    [About, Quit, NewNote, Open, Save, SaveAs, ExportText, ExportPage, ShowGrid, Publish]
);

/// The app's menus. The first is the app's own, as on a Mac.
fn menus(grid: bool) -> Vec<Menu> {
    vec![
        Menu::new("Notes").items([
            MenuItem::action("About Notes", About),
            MenuItem::separator(),
            MenuItem::action("Quit Notes", Quit),
        ]),
        Menu::new("File").items([
            MenuItem::action("New Note", NewNote),
            MenuItem::action("Open\u{2026}", Open),
            MenuItem::separator(),
            MenuItem::action("Save", Save),
            MenuItem::action("Save As\u{2026}", SaveAs),
            MenuItem::submenu(Menu::new("Export").items([
                MenuItem::action("Plain Text", ExportText),
                MenuItem::action("Web Page", ExportPage),
            ])),
            MenuItem::separator(),
            // nothing answers this one, so it is dimmed
            MenuItem::action("Publish", Publish),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", input::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", input::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", input::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", input::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", input::Paste, OsAction::Paste),
            MenuItem::os_action("Select All", input::SelectAll, OsAction::SelectAll),
        ]),
        Menu::new("View").items([
            MenuItem::action("Show Grid", ShowGrid).checked(grid),
            MenuItem::separator(),
            MenuItem::action("Zoom In", ZoomIn),
            MenuItem::action("Zoom Out", ZoomOut),
            MenuItem::action("Actual Size", ZoomReset),
        ]),
    ]
}

/// `keys` with the key this platform's shortcuts hold.
macro_rules! shortcut {
    ($keys:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $keys)
        } else {
            concat!("ctrl-", $keys)
        }
    };
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(shortcut!("q"), Quit, None),
        KeyBinding::new(shortcut!("n"), NewNote, None),
        KeyBinding::new(shortcut!("o"), Open, None),
        KeyBinding::new(shortcut!("s"), Save, None),
        KeyBinding::new(shortcut!("shift-s"), SaveAs, None),
        KeyBinding::new(shortcut!("'"), ShowGrid, None),
    ]);
}

struct Notes {
    picture: Arc<RenderImage>,
    note: String,
    grid: bool,
    /// The last thing a menu or a shortcut asked for.
    last: SharedString,
    shot: common::Shot,
}

impl Notes {
    fn did(&mut self, what: &'static str, cx: &mut Context<Self>) {
        self.last = what.into();
        cx.notify();
    }

    fn show_grid(&mut self, _: &ShowGrid, _: &mut Window, cx: &mut Context<Self>) {
        self.grid = !self.grid;
        // a check mark is part of the menus: set them again
        cx.set_menus(menus(self.grid));
        self.did("Show Grid", cx);
    }
}

/// Lines across the scene.
fn grid(cx: &App) -> impl IntoElement {
    let line = pal(cx).hairline;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let step = px(40.0);
            let (mut x, mut y) = (bounds.left(), bounds.top());
            while x < bounds.right() {
                let at = Bounds::new(point(x, bounds.top()), size(px(1.0), bounds.size.height));
                window.paint_quad(fill(at, line));
                x += step;
            }
            while y < bounds.bottom() {
                let at = Bounds::new(point(bounds.left(), y), size(bounds.size.width, px(1.0)));
                window.paint_quad(fill(at, line));
                y += step;
            }
        },
    )
    .absolute()
    .inset_0()
}

impl Render for Notes {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        let note = widgets::text_area_row(
            "note",
            "Text",
            &self.note,
            8,
            cx.bind(|n, text| n.note = text),
        );
        let status = div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(widgets::eyebrow("Last command", cx))
            .child(widgets::caption(self.last.clone(), cx));
        app::root(cx)
            .on_action(cx.listener(|n, _: &About, _, cx| n.did("About Notes", cx)))
            .on_action(cx.listener(|n, _: &NewNote, _, cx| {
                n.note.clear();
                n.did("New Note", cx);
            }))
            .on_action(cx.listener(|n, _: &Open, _, cx| n.did("Open", cx)))
            .on_action(cx.listener(|n, _: &Save, _, cx| n.did("Save", cx)))
            .on_action(cx.listener(|n, _: &SaveAs, _, cx| n.did("Save As", cx)))
            .on_action(cx.listener(|n, _: &ExportText, _, cx| n.did("Export as plain text", cx)))
            .on_action(cx.listener(|n, _: &ExportPage, _, cx| n.did("Export as a web page", cx)))
            .on_action(cx.listener(Self::show_grid))
            .child(common::scene(self.picture.clone(), common::PICTURE))
            .children(self.grid.then(|| grid(cx)))
            // over the scene, which shows through it, and before the
            // layout, which starts below it
            .child(MenuBar::new("menus"))
            .child(
                Layout::row("app")
                    .below_menu_bar()
                    .child(Section::new("note").title("Note").size(300.0).content(note))
                    .child(Section::new("scene").plain())
                    .child(
                        Section::new("status")
                            .title("Status")
                            .size(200.0)
                            .content(status),
                    ),
            )
    }
}

fn main() {
    // what `GlassApp::menus` does in one call, spelled out because
    // `common::run` starts the examples
    common::run(
        "gpui-glass: menu bar",
        [900.0, 520.0],
        Assets::new(),
        |cx| {
            settings::init(cx, InterfaceSettings::default());
            menu_bar::show_on_macos(cx, std::env::var_os("GLASS_MENU_BAR").is_some());
            bind_keys(cx);
            cx.on_action(|_: &Quit, cx| cx.quit());
            // after the bindings: a Mac's menus read them when they are set
            cx.set_menus(menus(false));
        },
        |_, _| Notes {
            picture: common::backdrop(),
            note: "Every shortcut in the menus is read from the app's key bindings.".into(),
            grid: false,
            last: "None yet".into(),
            shot: common::Shot::default(),
        },
    );
}
