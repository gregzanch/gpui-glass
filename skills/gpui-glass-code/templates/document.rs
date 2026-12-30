//! A document app: menus, a tree to choose from, a form over a table, work
//! in the background with a toast, undo and redo, a command runner.
//!
//! The document is a garden. Keep the shape, replace the garden: the
//! numbered comments say what goes where.

use std::rc::Rc;
use std::time::Instant;

use gpui_glass::command_runner;
use gpui_glass::feedback::Tone;
use gpui_glass::prelude::*;
use gpui_glass::table::Cell;

// 1. The domain: plain Rust, no gpui.

#[derive(Clone, PartialEq)]
struct Plant {
    name: String,
    height: f64, // cm
    healthy: bool,
}

/// What undo takes back is one struct that can be cloned and compared.
#[derive(Clone, PartialEq)]
struct Bed {
    id: String,
    keeper: String,
    water: f64, // liters a day
    plants: Rc<Vec<Plant>>,
}

fn garden() -> Vec<Bed> {
    let bed = |id: &str, names: &[&str]| Bed {
        id: id.to_string(),
        keeper: String::new(),
        water: 5.0,
        plants: Rc::new(
            (names.iter().enumerate())
                .map(|(i, name)| Plant {
                    name: name.to_string(),
                    height: 20.0 + 15.0 * i as f64,
                    healthy: i != 1,
                })
                .collect(),
        ),
    };
    vec![
        bed("Herbs", &["Basil", "Thyme", "Mint"]),
        bed("Roots", &["Carrot", "Beet"]),
    ]
}

/// Slow, so it runs in the background. It may fail.
fn read_catalog() -> Result<Vec<Plant>, String> {
    std::thread::sleep(std::time::Duration::from_millis(5));
    let plant = |i: u32| Plant {
        name: format!("Seedling {i}"),
        height: f64::from(i % 40),
        healthy: true,
    };
    Ok((1..=1000).map(plant).collect())
}

// 2. The commands. Menus, keys, buttons and the runner send the same ones.

actions!(garden, [Load, Undo, Redo, Clear, Quit]);

const CONTEXT: &str = "Garden";

/// Called once, in `main`.
fn bind_keys(cx: &mut App) {
    let mac = cfg!(target_os = "macos");
    cx.bind_keys([
        KeyBinding::new(if mac { "cmd-o" } else { "ctrl-o" }, Load, Some(CONTEXT)),
        KeyBinding::new(if mac { "cmd-z" } else { "ctrl-z" }, Undo, Some(CONTEXT)),
        KeyBinding::new(
            if mac { "cmd-shift-z" } else { "ctrl-shift-z" },
            Redo,
            Some(CONTEXT),
        ),
        KeyBinding::new(if mac { "cmd-q" } else { "ctrl-q" }, Quit, None),
    ]);
    // Cmd+Shift+P on a Mac, Ctrl+Shift+P elsewhere
    command_runner::bind_key(cx, command_runner::TOGGLE_KEY);
    cx.on_action(|_: &Quit, cx| cx.quit());
}

fn menus() -> [Menu; 3] {
    [
        // the first menu is the app's own
        Menu::new("Garden").items([MenuItem::action("Quit Garden", Quit)]),
        Menu::new("File").items([
            MenuItem::action("Load", Load),
            MenuItem::separator(),
            MenuItem::action("Clear", Clear),
        ]),
        Menu::new("Edit").items([
            MenuItem::action("Undo", Undo),
            MenuItem::action("Redo", Redo),
        ]),
    ]
}

// 3. The view: everything the window shows is a field here.

/// How the last load went.
enum Catalog {
    Never,
    Running(#[allow(dead_code)] Task<()>), // dropping the task cancels it
    Done,
    Failed(String),
}

struct Main {
    focus: FocusHandle,
    beds: Vec<Bed>,
    chosen: usize, // in `beds`
    row: Option<usize>,
    history: History<Vec<Bed>>,
    /// A mouse button is down, so more changes may follow.
    pressed: bool,
    /// The name of a change that is not in the history yet.
    unrecorded: Option<&'static str>,
    catalog: Catalog,
    toasts: Entity<ToastStack>,
    runner: Entity<CommandRunner>,
}

impl Main {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let beds = garden();
        let mut history = History::new("Opened");
        // the first record is where undo stops
        history.record(beds.clone(), |_| "Opened".into(), Instant::now());
        let commands = [
            Command::action("Load", Load).description("Read the catalog into the bed."),
            Command::action("Undo", Undo),
            Command::action("Redo", Redo),
            Command::action("Clear", Clear).keywords(["empty", "remove"]),
        ];
        Main {
            focus,
            beds,
            chosen: 0,
            row: None,
            history,
            pressed: false,
            unrecorded: None,
            catalog: Catalog::Never,
            toasts: cx.new(|_| ToastStack::default()),
            runner: cx.new(|cx| CommandRunner::new(window, cx).commands(commands)),
        }
    }

    /// Every change to the document goes through here, so it can be undone.
    /// A slider reports each move of a drag, and the drag is one step: it is
    /// recorded when the button goes up. All else is recorded at once, where
    /// changes with one name less than a second apart (typing) are one step.
    fn edit(&mut self, name: &'static str, change: impl FnOnce(&mut Bed)) {
        if self.unrecorded.is_some_and(|other| other != name) {
            self.record();
        }
        change(&mut self.beds[self.chosen]);
        self.unrecorded = Some(name);
        if !self.pressed {
            self.record();
        }
    }

    fn record(&mut self) {
        if let Some(name) = self.unrecorded.take() {
            self.history
                .record(self.beds.clone(), |_| name.to_string(), Instant::now());
        }
    }

    fn undo(&mut self) {
        self.record();
        if let Some(beds) = self.history.undo() {
            self.beds = beds.clone();
        }
    }

    fn redo(&mut self) {
        if let Some(beds) = self.history.redo() {
            self.beds = beds.clone();
        }
    }

    // 4. Work that takes time: started here, done elsewhere, stored here.

    fn load(&mut self, cx: &mut Context<Self>) {
        if matches!(self.catalog, Catalog::Running(_)) {
            return;
        }
        self.catalog = Catalog::Running(cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move { read_catalog() })
                .await;
            // the view may be gone by now
            let _ = this.update(cx, |main, cx| {
                let toast = match read {
                    Ok(plants) => {
                        main.catalog = Catalog::Done;
                        main.edit("Load", |bed| bed.plants = Rc::new(plants));
                        Toast::new("Catalog loaded", Tone::Good)
                    }
                    Err(e) => {
                        main.catalog = Catalog::Failed(e.clone());
                        Toast::new(format!("Not loaded: {e}"), Tone::Danger)
                    }
                };
                // a toast goes away by itself
                main.toasts.update(cx, |toasts, cx| {
                    toasts.push(toast, cx);
                });
                cx.notify();
            });
        }));
        cx.notify();
    }

    // 5. One method for each part of the window. It returns its own type.

    fn tree(&self, cx: &mut Context<Self>) -> Tree {
        let beds = self.beds.iter().map(|bed| {
            let id = SharedString::from(bed.id.clone());
            TreeItem::new(id.clone(), id)
        });
        let garden = TreeItem::new("garden", "Garden")
            .expanded(true)
            .children(beds);
        Tree::new("beds", vec![garden])
            .selected(Some(SharedString::from(self.beds[self.chosen].id.clone())))
            .on_select(cx.bind(|main, id: SharedString| {
                // the garden itself is not a bed
                if let Some(i) = main.beds.iter().position(|bed| bed.id == *id) {
                    main.chosen = i;
                    main.row = None;
                }
            }))
            .fill()
    }

    fn form(&self, cx: &mut Context<Self>) -> Div {
        let bed = &self.beds[self.chosen];
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(
                widgets::text_row(
                    "keeper",
                    "Keeper",
                    &bed.keeper,
                    cx.bind(|main, text| main.edit("Keeper", |bed| bed.keeper = text)),
                )
                .placeholder("Nobody yet"),
            )
            .child(
                // a unit that is not in the list of `Unit` is made like this
                SliderRow::new(
                    "water",
                    "Water",
                    bed.water,
                    SliderSpec::with_unit(0.0, 20.0, Unit::new("L").up_to(1)),
                )
                .on_change(cx.bind_value(|main, v| {
                    main.edit("Water", |bed| bed.water = v);
                })),
            )
    }

    fn table(&self, cx: &mut Context<Self>) -> Table {
        let plants = self.beds[self.chosen].plants.clone();
        let (good, bad) = (pal(cx).live, pal(cx).danger_ink);
        Table::new("plants")
            .column(Column::new("Plant").sortable())
            .column(Column::new("Height").right().sortable())
            .column(Column::new("State"))
            .rows(plants.len(), move |row, col| {
                let plant = &plants[row];
                match col {
                    0 => Cell::text(plant.name.clone()),
                    // sorted by the number, shown as the text
                    1 => Cell::number(plant.height, format!("{:.0} cm", plant.height)),
                    _ if plant.healthy => Cell::text("Healthy").color(good),
                    _ => Cell::text("Weak").color(bad),
                }
            })
            .selected(self.row)
            .on_select(cx.bind(|main, row| main.row = row))
            .empty_text("No plants in this bed")
            .fill()
    }

    fn side(&self, cx: &mut Context<Self>) -> Div {
        let (word, tone) = match &self.catalog {
            Catalog::Never => ("Not loaded".to_string(), Tone::Neutral),
            Catalog::Running(_) => ("Loading".to_string(), Tone::Accent),
            Catalog::Done => ("Loaded".to_string(), Tone::Good),
            Catalog::Failed(e) => (e.clone(), Tone::Danger),
        };
        let running = matches!(self.catalog, Catalog::Running(_));
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(div().flex().child(feedback::badge(word, tone, cx)))
            .child(
                // `load` needs the context, so this is `bind_with`
                widgets::primary_button("load", "Load catalog", press_with(cx, Main::load), cx)
                    .disabled(running),
            )
            // a loader keeps the window drawing: only while the work runs
            .children(running.then(|| feedback::loading_row("busy", "Reading", cx)))
            .child(
                widgets::chip_button("undo", "Undo", cx.press(Main::undo), cx)
                    .disabled(!self.history.can_undo()),
            )
            .child(
                widgets::chip_button("redo", "Redo", cx.press(Main::redo), cx)
                    .disabled(!self.history.can_redo()),
            )
    }
}

/// `cx.press` for an action that also needs the context.
fn press_with<V: 'static>(
    cx: &Context<V>,
    act: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> gpui_glass::bind::PressHandler {
    let run = cx.bind_with(move |view, (), _, cx| act(view, cx));
    Box::new(move |window, cx| run((), window, cx))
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

/// `rows` at their own height, and `rest` in all that is left.
fn above(rows: Div, rest: impl IntoElement, cx: &App) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(theme::sizes(cx).space_l)
        .child(rows.flex_none())
        .child(div().flex_1().min_h_0().child(rest))
}

// 6. The window, in this order: menus, layout, toasts, command runner.

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // for the debug dump, which does not name the density itself
        gpui_glass::debug::record(cx, "density", settings::get(cx).density.key());
        let bed = &self.beds[self.chosen];
        app::root(cx)
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|main, _: &Load, _, cx| main.load(cx)))
            .on_action(cx.listener(|main, _: &Undo, _, cx| {
                main.undo();
                cx.notify();
            }))
            .on_action(cx.listener(|main, _: &Redo, _, cx| {
                main.redo();
                cx.notify();
            }))
            .on_action(cx.listener(|main, _: &Clear, _, cx| {
                main.edit("Clear", |bed| bed.plants = Rc::new(Vec::new()));
                main.row = None;
                cx.notify();
            }))
            .child(watch_presses(cx))
            .child(MenuBar::new("menus"))
            .child(
                Layout::row("app")
                    .below_menu_bar()
                    .child(
                        Section::new("beds")
                            .title("Beds")
                            .size(220.0)
                            .no_scroll() // the tree scrolls itself
                            .content(self.tree(cx)),
                    )
                    .child(
                        Section::new("bed")
                            .title(bed.id.clone())
                            .no_scroll() // the table scrolls itself
                            .content(above(self.form(cx), self.table(cx), cx)),
                    )
                    .child(
                        Section::new("side")
                            .title("Catalog")
                            .size(240.0)
                            .content(self.side(cx)),
                    ),
            )
            .child(self.toasts.clone())
            .child(self.runner.clone())
    }
}

/// The look at the start. Set the variable to check the app at another scale
/// and density: `GLASS_SETTINGS="1|scale=1.25 density=compact" cargo run`.
/// An app that saves the look falls back on its saved line instead.
fn look() -> InterfaceSettings {
    std::env::var("GLASS_SETTINGS")
        .ok()
        .and_then(|line| InterfaceSettings::from_pref(&line))
        .unwrap_or_default()
}

fn main() {
    GlassApp::new("Garden")
        .size(1100.0, 700.0)
        .setup(|cx| {
            settings::init(cx, look());
            bind_keys(cx);
        })
        .menus(menus())
        .run(Main::new);
}

// 7. The tests press the controls in a window that is never shown.
// Run them with `cargo test --features test-support`.

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use gpui_kit::test::TestQueryExt;

    fn open(cx: &mut TestAppContext) -> (Entity<Main>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
            bind_keys(cx);
        });
        let (view, cx) = cx.add_window_view(Main::new);
        cx.run_until_parked();
        (view, cx)
    }

    /// Press the middle of what has this label.
    fn press(label: &str, cx: &mut VisualTestContext) {
        let at = cx.update(|window, _| window.find_by_label(label).bounds().center());
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn the_catalog_is_loaded_and_can_be_undone(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let plants = |cx: &mut VisualTestContext| {
            view.read_with(cx, |main, _| main.beds[main.chosen].plants.len())
        };
        press("Load catalog", cx); // waits for the background work too
        assert_eq!(plants(cx), 1000);
        press("Undo", cx);
        assert_eq!(plants(cx), 3);
        press("Redo", cx);
        assert_eq!(plants(cx), 1000);
    }

    #[gpui_kit::test]
    fn a_drag_is_one_step_to_undo(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let water = |cx: &mut VisualTestContext| view.read_with(cx, |main, _| main.beds[0].water);
        let can_undo =
            |cx: &mut VisualTestContext| view.read_with(cx, |main, _| main.history.can_undo());
        let at = cx.update(|window, _| window.find_by_label("Water").bounds().center());
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        for step in 1..=5 {
            let to = at + point(px(10.0 * step as f32), px(0.0));
            cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        }
        assert!(water(cx) > 10.0);
        assert!(!can_undo(cx), "nothing is recorded while it moves");
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        assert!(can_undo(cx));
        press("Undo", cx);
        assert_eq!(water(cx), 5.0);
        assert!(!can_undo(cx), "the drag was one step");
    }

    #[gpui_kit::test]
    fn a_bed_is_chosen_and_its_keeper_typed(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        press("Roots", cx);
        press("Nobody yet", cx); // a text box goes by its placeholder
        cx.simulate_input("Ada");
        view.read_with(cx, |main, _| {
            assert_eq!(main.chosen, 1);
            assert_eq!(main.beds[1].keeper, "Ada");
        });
    }
}
