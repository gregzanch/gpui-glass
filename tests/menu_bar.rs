//! The menu bar, driven through the crate's public API with a simulated
//! pointer and keyboard in gpui's headless windows.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test menu_bar
//! ```
//!
//! The bar is asked for on macOS as well (`show_on_macos`), so the same
//! tests run there.

use gpui_glass::app;
use gpui_glass::app_layout::{Layout, Section};
use gpui_glass::menu_bar::{self, MenuBar};
use gpui_glass::theme::{self, Density};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

actions!(
    menu_bar_test,
    [About, Save, SaveAll, Copy, Clear, Grid, Orphan]
);

/// A window with a bar and a text box stand-in below it, which has a
/// binding and an answer of its own.
struct Main {
    /// What the app was told to do, in order.
    done: Vec<&'static str>,
    editor: FocusHandle,
    /// Whether the editor is drawn.
    shows_editor: bool,
}

impl Main {
    fn editor(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .key_context("Editor")
            .track_focus(&self.editor)
            // answered only while the editor has the keyboard
            .on_action(cx.listener(|main, _: &Copy, _, _| main.done.push("copy")))
    }
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx)
            // answered by the root view, whatever has the keyboard
            .on_action(cx.listener(|main, _: &Save, _, _| main.done.push("save")))
            .on_action(cx.listener(|main, _: &SaveAll, _, _| main.done.push("save all")))
            .on_action(cx.listener(|main, _: &Clear, _, _| main.done.push("clear")))
            .on_action(cx.listener(|main, _: &Grid, _, _| main.done.push("grid")))
            .child(MenuBar::new("menus"))
            .child(
                Layout::row("app").below_menu_bar().child(
                    Section::new("editor").content(
                        div()
                            .size(px(200.0))
                            .children(self.shows_editor.then(|| self.editor(cx))),
                    ),
                ),
            )
    }
}

fn menus(grid: bool) -> Vec<Menu> {
    vec![
        Menu::new("Notes").items([MenuItem::action("About Notes", About)]),
        Menu::new("File").items([
            MenuItem::action("Save", Save),
            MenuItem::submenu(Menu::new("More").items([
                MenuItem::action("Save All", SaveAll),
                MenuItem::action("Nested Orphan", Orphan),
            ])),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::action("Nobody Answers", Orphan),
            MenuItem::action("Switched Off", Clear).disabled(true),
        ]),
        Menu::new("Off")
            .items([MenuItem::action("Unreachable", Save)])
            .disabled(true),
        Menu::new("Edit").items([
            MenuItem::action("Copy", Copy),
            MenuItem::action("Show Grid", Grid).checked(grid),
        ]),
    ]
}

fn window(cx: &mut TestAppContext) -> (Entity<Main>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
        menu_bar::show_on_macos(cx, true);
        cx.bind_keys([
            KeyBinding::new("ctrl-s", Save, None),
            // a second way to save: the first is the one shown
            KeyBinding::new("shift-f2", Save, None),
            KeyBinding::new("ctrl-k ctrl-s", SaveAll, None),
            KeyBinding::new("ctrl-c", Copy, Some("Editor")),
        ]);
        cx.set_menus(menus(true));
    });
    let (view, cx) = cx.add_window_view(|_, cx| Main {
        done: Vec::new(),
        editor: cx.focus_handle(),
        shows_editor: true,
    });
    cx.simulate_resize(size(px(800.0), px(600.0)));
    redraw(cx);
    (view, cx)
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    // twice: a popup is placed by what was drawn the frame before
    for _ in 0..2 {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    }
}

fn place(cx: &mut VisualTestContext, selector: String) -> Option<Bounds<Pixels>> {
    // `debug_bounds` takes names that live as long as the test does
    cx.debug_bounds(selector.leak())
}

fn title(cx: &mut VisualTestContext, name: &str) -> Point<Pixels> {
    place(cx, MenuBar::selector(name))
        .unwrap_or_else(|| panic!("no menu {name}"))
        .center()
}

fn shown(cx: &mut VisualTestContext, item: &str) -> bool {
    place(cx, MenuBar::item_selector(item)).is_some()
}

fn item(cx: &mut VisualTestContext, name: &str) -> Point<Pixels> {
    place(cx, MenuBar::item_selector(name))
        .unwrap_or_else(|| panic!("no item {name}"))
        .center()
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    hover(cx, at);
    cx.simulate_click(at, Modifiers::none());
    redraw(cx);
}

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    redraw(cx);
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    redraw(cx);
}

fn done(view: &Entity<Main>, cx: &mut VisualTestContext) -> Vec<&'static str> {
    view.read_with(cx, |main, _| main.done.clone())
}

/// Give the keyboard to the editor.
fn edit(view: &Entity<Main>, cx: &mut VisualTestContext) {
    view.update_in(cx, |main, window, cx| main.editor.focus(window, cx));
    redraw(cx);
}

fn editing(view: &Entity<Main>, cx: &mut VisualTestContext) -> bool {
    view.update_in(cx, |main, window, _| main.editor.is_focused(window))
}

/// `ctrl-s` as this platform writes it.
fn ctrl(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("⌃{key}")
    } else {
        format!("Ctrl+{key}")
    }
}

#[gpui_kit::test]
fn a_menu_opens_and_an_item_does_its_action(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    assert!(!shown(cx, "Save"), "closed to begin with");
    let file = title(cx, "File");
    click(cx, file);
    let save = item(cx, "Save");
    assert!(save.y > file.y, "the menu hangs under its title");
    click(cx, save);
    assert_eq!(done(&view, cx), ["save"]);
    assert!(!shown(cx, "Save"), "choosing closes the menu");
}

#[gpui_kit::test]
fn a_second_press_a_press_outside_and_escape_close_the_menu(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let file = title(cx, "File");
    click(cx, file);
    assert!(shown(cx, "Save"));
    click(cx, file);
    assert!(!shown(cx, "Save"), "a second press on the title");
    click(cx, file);
    click(cx, point(px(700.0), px(500.0)));
    assert!(!shown(cx, "Save"), "a press elsewhere");
    click(cx, file);
    keys(cx, "escape");
    assert!(!shown(cx, "Save"), "escape");
    assert!(done(&view, cx).is_empty());
}

#[gpui_kit::test]
fn items_show_their_shortcuts_and_only_those_that_have_one(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let file = title(cx, "File");
    click(cx, file);
    let keys = place(cx, MenuBar::shortcut_selector("Save", &ctrl("S"))).expect("a shortcut");
    let name = place(cx, MenuBar::item_selector("Save")).expect("the item");
    assert!(
        (keys.right() - name.right()).abs() < px(1.0),
        "at the item's far end"
    );
    // bound only while the editor has the keyboard, and shown all the same
    let edit = title(cx, "Edit");
    hover(cx, edit);
    assert!(place(cx, MenuBar::shortcut_selector("Copy", &ctrl("C"))).is_some());
    // a sequence is written whole
    hover(cx, file);
    let more = place(cx, MenuBar::selector("File"))
        .expect("the menu")
        .left();
    let below = item(cx, "Save").y + px(24.0);
    hover(cx, point(more + px(40.0), below));
    let sequence = format!("{} {}", ctrl("K"), ctrl("S"));
    assert!(place(cx, MenuBar::shortcut_selector("Save All", &sequence)).is_some());
}

#[gpui_kit::test]
fn a_shortcut_bound_later_shows_the_next_time_the_menu_opens(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let edit = title(cx, "Edit");
    let shortcut = MenuBar::shortcut_selector("Show Grid", &ctrl("G"));
    click(cx, edit);
    assert!(place(cx, shortcut.clone()).is_none());
    click(cx, edit);
    cx.update(|_, cx| cx.bind_keys([KeyBinding::new("ctrl-g", Grid, None)]));
    click(cx, edit);
    assert!(place(cx, shortcut).is_some());
}

#[gpui_kit::test]
fn an_action_goes_to_what_had_the_keyboard_and_gives_it_back(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let menu = title(cx, "Edit");
    // nothing has the keyboard, so nothing answers Copy
    click(cx, menu);
    let copy = item(cx, "Copy");
    click(cx, copy);
    assert!(done(&view, cx).is_empty(), "dimmed without the editor");
    keys(cx, "escape");

    edit(&view, cx);
    click(cx, menu);
    assert!(!editing(&view, cx), "the menu has the keyboard");
    let copy = item(cx, "Copy");
    click(cx, copy);
    assert_eq!(done(&view, cx), ["copy"]);
    assert!(editing(&view, cx), "the editor has it back");
    // and after a menu that was only looked at
    click(cx, menu);
    keys(cx, "escape");
    assert!(editing(&view, cx));
}

/// The keyboard can be left with something the window no longer draws.
#[gpui_kit::test]
fn items_stay_live_when_what_had_the_keyboard_is_gone(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    edit(&view, cx);
    view.update(cx, |main, cx| {
        main.shows_editor = false;
        cx.notify();
    });
    redraw(cx);
    let file = title(cx, "File");
    click(cx, file);
    let save = item(cx, "Save");
    click(cx, save);
    assert_eq!(done(&view, cx), ["save"]);
}

#[gpui_kit::test]
fn items_nothing_answers_and_disabled_ones_cannot_be_chosen(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let file = title(cx, "File");
    click(cx, file);
    for name in ["Nobody Answers", "Switched Off"] {
        let at = item(cx, name);
        click(cx, at);
        assert!(shown(cx, name), "{name} leaves the menu open");
    }
    assert!(
        !shown(cx, "Services"),
        "the system's own submenu is left out"
    );
    let off = title(cx, "Off");
    keys(cx, "escape");
    click(cx, off);
    assert!(!shown(cx, "Unreachable"), "a disabled menu does not open");
    assert!(done(&view, cx).is_empty());
}

#[gpui_kit::test]
fn an_item_for_a_global_action_is_live(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let heard = std::rc::Rc::new(std::cell::Cell::new(0));
    let notes = title(cx, "Notes");
    click(cx, notes);
    let about = item(cx, "About Notes");
    click(cx, about);
    assert!(shown(cx, "About Notes"), "nothing answers it yet");
    keys(cx, "escape");
    cx.update(|_, cx| {
        let heard = heard.clone();
        cx.on_action(move |_: &About, _| heard.set(heard.get() + 1));
    });
    click(cx, notes);
    click(cx, about);
    assert_eq!(heard.get(), 1);
}

#[gpui_kit::test]
fn the_pointer_moves_between_menus_only_while_one_is_open(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let (file, edit, off) = (title(cx, "File"), title(cx, "Edit"), title(cx, "Off"));
    hover(cx, file);
    hover(cx, edit);
    assert!(!shown(cx, "Copy"), "nothing is open");
    click(cx, file);
    hover(cx, edit);
    assert!(shown(cx, "Copy") && !shown(cx, "Save"));
    hover(cx, off);
    assert!(shown(cx, "Copy"), "a disabled menu does not take over");
    hover(cx, file);
    assert!(shown(cx, "Save") && !shown(cx, "Copy"));
}

#[gpui_kit::test]
fn letting_go_over_an_item_chooses_it(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let file = title(cx, "File");
    let press = |cx: &mut VisualTestContext| {
        hover(cx, file);
        cx.simulate_mouse_down(file, MouseButton::Left, Modifiers::none());
        redraw(cx);
    };
    let drag = |cx: &mut VisualTestContext, to: Point<Pixels>| {
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        redraw(cx);
    };
    let release = |cx: &mut VisualTestContext, at: Point<Pixels>| {
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        redraw(cx);
    };
    press(cx);
    let save = item(cx, "Save");
    drag(cx, save);
    release(cx, save);
    assert_eq!(done(&view, cx), ["save"]);
    assert!(!shown(cx, "Save"));

    // into a submenu
    press(cx);
    let below = item(cx, "Save") + point(px(0.0), px(24.0));
    drag(cx, below);
    let all = item(cx, "Save All");
    drag(cx, all);
    release(cx, all);
    assert_eq!(done(&view, cx), ["save", "save all"]);

    // on a dimmed item nothing happens
    press(cx);
    let nobody = item(cx, "Nobody Answers");
    drag(cx, nobody);
    release(cx, nobody);
    assert_eq!(done(&view, cx).len(), 2);
    keys(cx, "escape");

    // a click opened the menu: a release that began nowhere is no choice
    click(cx, file);
    drag(cx, save);
    release(cx, save);
    assert_eq!(done(&view, cx).len(), 2);
    assert!(shown(cx, "Save"));
}

#[gpui_kit::test]
fn the_keyboard_opens_moves_and_chooses(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    keys(cx, "f10");
    assert!(shown(cx, "About Notes"), "F10 opens the first menu");
    keys(cx, "right");
    assert!(shown(cx, "Save"));
    keys(cx, "right");
    assert!(shown(cx, "Copy"), "past the disabled menu");
    keys(cx, "right");
    assert!(shown(cx, "About Notes"), "around the end");
    keys(cx, "left left");
    assert!(shown(cx, "Save"));
    keys(cx, "down enter");
    assert_eq!(done(&view, cx), ["save"]);
    // into the submenu and out of it, without leaving the menu
    keys(cx, "f10 right down down right");
    assert!(shown(cx, "Save All"));
    keys(cx, "left");
    assert!(shown(cx, "Save"), "back in the File menu");
    keys(cx, "right enter");
    assert_eq!(done(&view, cx), ["save", "save all"]);
    keys(cx, "f10 f10");
    assert!(!shown(cx, "About Notes"), "F10 closes it again");
}

#[gpui_kit::test]
fn an_app_that_binds_f10_keeps_it(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    edit(&view, cx);
    cx.update(|_, cx| cx.bind_keys([KeyBinding::new("f10", Clear, None)]));
    keys(cx, "f10");
    assert!(!shown(cx, "About Notes"));
    assert_eq!(done(&view, cx), ["clear"]);
}

#[gpui_kit::test]
fn menus_set_again_are_drawn_and_one_taken_away_closes(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    edit(&view, cx);
    let last = title(cx, "Edit");
    click(cx, last);
    assert!(shown(cx, "Copy"));
    cx.update(|_, cx| cx.set_menus([Menu::new("Only").items([MenuItem::action("Save", Save)])]));
    redraw(cx);
    assert!(!shown(cx, "Copy"));
    assert!(editing(&view, cx), "the keyboard is back in the editor");
    assert!(place(cx, MenuBar::selector("File")).is_none());
    let only = title(cx, "Only");
    click(cx, only);
    assert!(shown(cx, "Save"));
}

#[gpui_kit::test]
fn a_menu_stays_in_the_window_and_a_long_one_scrolls(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let names: Vec<SharedString> = (1..=18).map(|n| format!("Item {n}").into()).collect();
    let long = names
        .iter()
        .map(|name| MenuItem::action(name.clone(), Save));
    cx.update(|_, cx| cx.set_menus([Menu::new("Short"), Menu::new("Long").items(long)]));
    // too narrow for the menu beside its title and too short for its rows
    cx.simulate_resize(size(px(230.0), px(200.0)));
    redraw(cx);
    let at = title(cx, "Long");
    click(cx, at);
    let first = place(cx, MenuBar::item_selector("Item 1")).expect("an item");
    assert!(first.right() < px(230.0), "{first:?}");
    // the last item is reached by going up from the top
    keys(cx, "down up");
    let last = place(cx, MenuBar::item_selector("Item 18")).expect("the last item");
    assert!(last.bottom() < px(200.0), "{last:?}");
    assert!(last.top() > px(24.0), "below the bar: {last:?}");
}

#[gpui_kit::test]
fn the_bar_takes_its_height_and_the_layout_leaves_it(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let measure = |cx: &mut VisualTestContext| {
        redraw(cx);
        let bar = f32::from(
            place(cx, MenuBar::selector("File"))
                .expect("a title")
                .bottom(),
        );
        let card = place(cx, Section::selector("editor")).expect("the section");
        let height = cx.update(|_, cx| menu_bar::height(cx));
        // the title fills the bar down to its hairline
        assert!((height - bar - 1.0).abs() < 1.0, "{bar} in {height}");
        assert_eq!(f32::from(card.top()), height + theme::EDGE);
        assert_eq!(f32::from(card.bottom()), 600.0 - theme::EDGE);
        height
    };
    assert_eq!(measure(cx), 24.0);
    cx.update(|_, cx| theme::update(cx, |t| t.metrics = Density::Compact.metrics()));
    assert_eq!(measure(cx), 22.0);
    cx.update(|_, cx| theme::update(cx, |t| t.text_scale = 1.5));
    assert_eq!(measure(cx), 33.0);
}

/// Where the system has a menu bar the crate draws none and takes no room.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn on_a_mac_the_system_draws_the_menus(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    cx.update(|_, cx| menu_bar::show_on_macos(cx, false));
    redraw(cx);
    assert!(place(cx, MenuBar::selector("File")).is_none());
    assert_eq!(cx.update(|_, cx| menu_bar::height(cx)), 0.0);
    let card = place(cx, Section::selector("editor")).expect("the section");
    assert_eq!(f32::from(card.top()), theme::EDGE);
}
