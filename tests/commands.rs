//! The command runner, driven through the crate's public API with
//! simulated keys and pointer and a clock the test moves, in gpui's
//! headless windows.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test commands
//! ```

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_glass::command_runner::{
    self, Command, CommandRunner, CommandRunnerEvent, ToggleCommandRunner, TOGGLE_KEY,
};
use gpui_glass::theme::{self, Density};
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

actions!(test_app, [CollapseLayers, JoinBodies]);

type Log = Rc<RefCell<Vec<String>>>;

/// An app with a place for the keyboard, two actions it hears there and a
/// button under the runner.
struct Main {
    runner: Entity<CommandRunner>,
    focus: FocusHandle,
    log: Log,
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (collapsed, joined, pressed) = (self.log.clone(), self.log.clone(), self.log.clone());
        gpui_glass::app::root(cx)
            .track_focus(&self.focus)
            .key_context("Main")
            .on_action(move |_: &CollapseLayers, _, _| {
                collapsed.borrow_mut().push("collapse".into())
            })
            .on_action(move |_: &JoinBodies, _, _| joined.borrow_mut().push("join".into()))
            .child(
                div()
                    .id("under")
                    .debug_selector(|| "under".into())
                    .size_full()
                    .on_click(move |_, _, _| pressed.borrow_mut().push("under".into())),
            )
            .child(self.runner.clone())
    }
}

/// The commands the tests search.
fn commands(log: &Log) -> Vec<Command> {
    let log = log.clone();
    vec![
        Command::action("Collapse all layers", CollapseLayers)
            .description("Close every group in the layer list."),
        Command::action("Join bodies", JoinBodies)
            .description("Merge the selected bodies into one.")
            .keywords(["union"]),
        Command::new("grid", "Toggle grid", move |_, _| {
            log.borrow_mut().push("grid".into())
        })
        .shortcut("ctrl-alt-g"),
        Command::new("export", "Export layers", |_, _| {}).disabled(true),
    ]
}

/// The app in a window of 1000 by 700 points, with the keyboard in it.
fn open_app(
    cx: &mut TestAppContext,
    set_up: impl FnOnce(CommandRunner) -> CommandRunner + 'static,
) -> (Entity<Main>, &mut VisualTestContext, Log) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
        command_runner::bind_key(cx, TOGGLE_KEY);
        cx.bind_keys([
            KeyBinding::new("ctrl-shift-l", CollapseLayers, Some("Main")),
            // keys a text box needs, too
            KeyBinding::new("j", JoinBodies, Some("Main")),
            KeyBinding::new("shift-j", JoinBodies, Some("Main")),
            KeyBinding::new("backspace", JoinBodies, Some("Main")),
            KeyBinding::new("ctrl-z", JoinBodies, Some("Main")),
            KeyBinding::new("cmd-z", JoinBodies, Some("Main")),
            // the last one bound is the one shown
            KeyBinding::new("ctrl-k ctrl-j", JoinBodies, None),
        ]);
    });
    let log = Log::default();
    let (view, cx) = cx.add_window_view({
        let log = log.clone();
        move |window, cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            let commands = commands(&log);
            Main {
                runner: cx.new(|cx| set_up(CommandRunner::new(window, cx).commands(commands))),
                focus,
                log,
            }
        }
    });
    cx.simulate_resize(size(px(1000.0), px(700.0)));
    cx.run_until_parked();
    (view, cx, log)
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

/// Let `seconds` pass on the test's clock and draw again.
fn wait(cx: &mut VisualTestContext, seconds: f32) {
    cx.executor()
        .advance_clock(Duration::from_secs_f32(seconds));
    redraw(cx);
}

/// Press keys and let what they started come to rest.
fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    wait(cx, 1.0);
}

fn type_text(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    wait(cx, 1.0);
}

/// The names listed, top to bottom, and the chosen one in brackets.
fn listed(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| {
        let mut rows: Vec<_> = window
            .elements()
            .into_iter()
            .filter(|e| e.role() == Some(Role::ListBoxOption))
            .collect();
        rows.sort_by(|a, b| a.bounds().top().partial_cmp(&b.bounds().top()).unwrap());
        rows.iter()
            .map(|row| {
                let name = row.label().unwrap_or_default();
                if row.selected() == Some(true) {
                    format!("[{name}]")
                } else {
                    name.to_string()
                }
            })
            .collect()
    })
}

/// What the suggestion `name` says beside its name: description and
/// shortcut.
fn shown(cx: &mut VisualTestContext, name: &str) -> String {
    cx.update(|window, _| {
        let row = window
            .elements()
            .into_iter()
            .find(|e| e.role() == Some(Role::ListBoxOption) && e.label() == Some(name))
            .unwrap_or_else(|| panic!("no row {name}"));
        row.value().unwrap_or_default().to_string()
    })
}

/// The runner's bounds inside its 1 point border, while it is drawn.
fn panel(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.update(|window, _| {
        window
            .elements()
            .into_iter()
            .find(|e| e.role() == Some(Role::Dialog))
            .map(|e| e.bounds())
    })
}

fn is_open(view: &Entity<Main>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |main, cx| main.runner.read(cx).is_open())
}

#[gpui_kit::test]
fn the_key_opens_a_bar_alone_and_closes_it(cx: &mut TestAppContext) {
    let (view, cx, _) = open_app(cx, |r| r);
    assert!(panel(cx).is_none(), "closed, it draws nothing");
    keys(cx, TOGGLE_KEY);
    assert!(is_open(&view, cx));
    let bar = panel(cx).expect("the bar");
    assert_eq!(bar.size.width, px(638.0), "640 with its border");
    assert!(bar.size.height < px(60.0), "a bar and no list: {bar:?}");
    assert_eq!(bar.center().x, px(500.0));
    assert!(listed(cx).is_empty());
    keys(cx, TOGGLE_KEY);
    assert!(!is_open(&view, cx));
    assert!(panel(cx).is_none());
}

#[gpui_kit::test]
fn typing_suggests_and_enter_runs_the_action_where_the_keyboard_was(cx: &mut TestAppContext) {
    let (view, cx, log) = open_app(cx, |r| r);
    keys(cx, TOGGLE_KEY);
    type_text(cx, "coll");
    assert_eq!(listed(cx), ["[Collapse all layers]"]);
    keys(cx, "enter");
    assert_eq!(*log.borrow(), ["collapse"]);
    assert!(!is_open(&view, cx));
    let back = cx.update(|window, cx| view.read(cx).focus.is_focused(window));
    assert!(back, "the keyboard is back in the app");
    // the next time the bar is empty again
    keys(cx, TOGGLE_KEY);
    assert!(listed(cx).is_empty());
}

#[gpui_kit::test]
fn a_suggestion_shows_its_description_and_shortcut(cx: &mut TestAppContext) {
    let (_, cx, _) = open_app(cx, |r| r.show_all(true));
    keys(cx, TOGGLE_KEY);
    let mac = cfg!(target_os = "macos");
    // bound in the app's context, so it is looked up from where the
    // keyboard was
    assert_eq!(
        shown(cx, "Collapse all layers"),
        if mac {
            "Close every group in the layer list. (⌃⇧L)"
        } else {
            "Close every group in the layer list. (Ctrl+Shift+L)"
        }
    );
    // two keystrokes
    assert_eq!(
        shown(cx, "Join bodies"),
        if mac {
            "Merge the selected bodies into one. (⌃K ⌃J)"
        } else {
            "Merge the selected bodies into one. (Ctrl+K Ctrl+J)"
        }
    );
    // told by the app, with no description
    assert_eq!(
        shown(cx, "Toggle grid"),
        if mac { "⌃⌥G" } else { "Ctrl+Alt+G" }
    );
    // neither
    assert_eq!(shown(cx, "Export layers"), "");
}

#[gpui_kit::test]
fn the_arrows_go_round_what_can_be_chosen(cx: &mut TestAppContext) {
    let (_, cx, log) = open_app(cx, |r| r);
    keys(cx, TOGGLE_KEY);
    // Down in an empty bar lists everything, the disabled one last
    keys(cx, "down");
    let all = [
        "[Collapse all layers]",
        "Join bodies",
        "Toggle grid",
        "Export layers",
    ];
    assert_eq!(listed(cx), all);
    keys(cx, "down down");
    assert_eq!(listed(cx)[2], "[Toggle grid]");
    keys(cx, "down");
    assert_eq!(listed(cx), all, "past the last is the first");
    keys(cx, "up");
    assert_eq!(listed(cx)[2], "[Toggle grid]");
    keys(cx, "pageup");
    assert_eq!(listed(cx), all);
    keys(cx, "pagedown shift-tab tab");
    assert_eq!(listed(cx)[2], "[Toggle grid]");
    keys(cx, "enter");
    assert_eq!(*log.borrow(), ["grid"]);
}

#[gpui_kit::test]
fn a_disabled_command_or_none_at_all_does_not_run(cx: &mut TestAppContext) {
    let (view, cx, log) = open_app(cx, |r| r);
    keys(cx, TOGGLE_KEY);
    type_text(cx, "export");
    assert_eq!(listed(cx), ["Export layers"]);
    keys(cx, "enter");
    assert!(is_open(&view, cx), "nothing to run");
    type_text(cx, "xyzzy");
    assert!(listed(cx).is_empty());
    let with_a_word = panel(cx).unwrap().size.height;
    assert!(with_a_word > px(80.0), "it says that nothing matches");
    keys(cx, "enter down up");
    assert!(is_open(&view, cx));
    assert!(log.borrow().is_empty());
}

#[gpui_kit::test]
fn escape_and_a_press_beside_it_close_without_running(cx: &mut TestAppContext) {
    let (view, cx, log) = open_app(cx, |r| r);
    keys(cx, TOGGLE_KEY);
    type_text(cx, "coll");
    keys(cx, "escape");
    assert!(!is_open(&view, cx));

    keys(cx, TOGGLE_KEY);
    // a press on the bar is not one beside it
    let bar = panel(cx).unwrap();
    cx.simulate_click(bar.origin + point(px(12.0), px(12.0)), Modifiers::none());
    assert!(is_open(&view, cx));
    type_text(cx, "coll");
    assert_eq!(listed(cx).len(), 1, "the bar still has the keyboard");
    cx.simulate_click(point(px(20.0), px(600.0)), Modifiers::none());
    assert!(!is_open(&view, cx));
    assert!(
        log.borrow().is_empty(),
        "the press that closes it does not reach the app: {:?}",
        log.borrow()
    );
    // and while it is on its way out it is no longer in the way
    cx.simulate_click(point(px(20.0), px(600.0)), Modifiers::none());
    assert_eq!(*log.borrow(), ["under"]);
    let back = cx.update(|window, cx| view.read(cx).focus.is_focused(window));
    assert!(back);
}

#[gpui_kit::test]
fn what_is_typed_does_not_reach_the_apps_shortcuts(cx: &mut TestAppContext) {
    let (view, cx, log) = open_app(cx, |r| r);
    keys(cx, "j backspace ctrl-z");
    assert_eq!(*log.borrow(), ["join"; 3], "closed, they are the app's");
    log.borrow_mut().clear();
    keys(cx, TOGGLE_KEY);
    // a keystroke and not `simulate_input`, which passes the bindings by
    keys(cx, "j shift-j backspace o");
    assert_eq!(listed(cx), ["[Join bodies]"], "they are typed");
    // more of them than there are letters: an empty box passes them on
    keys(cx, "backspace backspace backspace backspace delete");
    keys(cx, "ctrl-z ctrl-z ctrl-z ctrl-z cmd-z cmd-z cmd-z cmd-z");
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    assert!(is_open(&view, cx));
    keys(cx, "escape j");
    assert_eq!(*log.borrow(), ["join"], "and the app's again");
}

#[gpui_kit::test]
fn a_click_runs_a_suggestion_and_the_pointer_chooses(cx: &mut TestAppContext) {
    let (view, cx, log) = open_app(cx, |r| r.show_all(true));
    keys(cx, TOGGLE_KEY);
    let row = cx.update(|window, _| window.find("grid").bounds());
    cx.simulate_mouse_move(row.center(), None, Modifiers::none());
    redraw(cx);
    assert_eq!(listed(cx)[2], "[Toggle grid]");
    cx.simulate_click(row.center(), Modifiers::none());
    wait(cx, 1.0);
    assert_eq!(*log.borrow(), ["grid"]);
    assert!(!is_open(&view, cx));
}

#[gpui_kit::test]
fn it_comes_in_and_leaves_over_a_moment(cx: &mut TestAppContext) {
    let (view, cx, _) = open_app(cx, |r| r);
    cx.simulate_keystrokes(TOGGLE_KEY);
    redraw(cx);
    let first = panel(cx).expect("the first frame");
    wait(cx, 0.05);
    let mid = panel(cx).unwrap();
    wait(cx, 1.0);
    let settled = panel(cx).unwrap();
    assert!(first.size.width < mid.size.width && mid.size.width < settled.size.width);
    assert!(first.top() < mid.top() && mid.top() < settled.top());
    // about its middle, to the whole point its edge is put at
    assert!((first.center().x - settled.center().x).abs() <= px(0.5));

    // the list grows under the bar
    cx.simulate_input("lay");
    redraw(cx);
    wait(cx, 0.05);
    let growing = panel(cx).unwrap().size.height;
    wait(cx, 1.0);
    let grown = panel(cx).unwrap().size.height;
    assert!(settled.size.height < growing && growing < grown);

    // on the way out it still shows, though it is closed
    cx.simulate_keystrokes("escape");
    redraw(cx);
    wait(cx, 0.05);
    assert!(!is_open(&view, cx));
    let leaving = panel(cx).expect("on its way out");
    assert!(
        shown(cx, "Collapse all layers").ends_with("L)"),
        "its shortcut leaves with it"
    );
    assert!(leaving.size.width < settled.size.width);
    assert_eq!(leaving.size.height, grown, "the list leaves with it");
    wait(cx, 1.0);
    assert!(panel(cx).is_none());
}

#[gpui_kit::test]
fn what_ran_last_is_offered_first_and_can_be_saved(cx: &mut TestAppContext) {
    let (view, cx, _) = open_app(cx, |r| r.with_recent(["gone", "grid"]));
    let heard: Rc<RefCell<Vec<CommandRunnerEvent>>> = Rc::default();
    let runner = view.read_with(cx, |main, _| main.runner.clone());
    cx.update({
        let (heard, runner) = (heard.clone(), runner.clone());
        move |_, cx| {
            cx.subscribe(&runner, move |_, event, _| {
                heard.borrow_mut().push(event.clone())
            })
            .detach();
        }
    });
    keys(cx, TOGGLE_KEY);
    keys(cx, "down");
    assert_eq!(listed(cx)[0], "[Toggle grid]");
    type_text(cx, "union");
    assert_eq!(listed(cx), ["[Join bodies]"]);
    keys(cx, "enter");
    let id = JoinBodies.name();
    assert_eq!(
        *heard.borrow(),
        [
            CommandRunnerEvent::Opened,
            CommandRunnerEvent::Closed,
            CommandRunnerEvent::Ran(id.into()),
        ]
    );
    let recent = runner.read_with(cx, |r, _| r.recent().to_vec());
    assert_eq!(recent, [id, "gone", "grid"]);
    keys(cx, TOGGLE_KEY);
    keys(cx, "down");
    assert_eq!(listed(cx)[..2], ["[Join bodies]", "Toggle grid"]);
}

#[gpui_kit::test]
fn new_commands_reach_an_open_runner_and_the_choice_stays(cx: &mut TestAppContext) {
    let (view, cx, log) = open_app(cx, |r| r.show_all(true));
    keys(cx, TOGGLE_KEY);
    keys(cx, "down down");
    assert_eq!(listed(cx)[2], "[Toggle grid]");
    let runner = view.read_with(cx, |main, _| main.runner.clone());
    runner.update(cx, |runner, cx| {
        runner.set_commands(commands(&log).into_iter().skip(1), cx)
    });
    wait(cx, 1.0);
    assert_eq!(
        listed(cx),
        ["Join bodies", "[Toggle grid]", "Export layers"]
    );
    // none at all is no trouble
    runner.update(cx, |runner, cx| runner.set_commands([], cx));
    wait(cx, 1.0);
    keys(cx, "down up pagedown enter");
    assert!(listed(cx).is_empty());
    assert!(is_open(&view, cx));
}

#[gpui_kit::test]
fn a_command_may_open_the_runner_again(cx: &mut TestAppContext) {
    let (view, cx, _) = open_app(cx, |r| r);
    let runner = view.read_with(cx, |main, _| main.runner.clone());
    let again = runner.downgrade();
    runner.update(cx, |runner, cx| {
        let command = Command::new("again", "Again", move |window, cx| {
            again
                .update(cx, |runner, cx| runner.open(window, cx))
                .unwrap();
        });
        runner.set_commands([command], cx)
    });
    keys(cx, TOGGLE_KEY);
    type_text(cx, "again");
    keys(cx, "enter");
    assert!(is_open(&view, cx));
    // the action, as a menu sends it, closes it
    cx.dispatch_action(ToggleCommandRunner);
    wait(cx, 1.0);
    assert!(!is_open(&view, cx));
}

#[gpui_kit::test]
fn a_long_list_scrolls_with_the_choice(cx: &mut TestAppContext) {
    let (view, cx, _) = open_app(cx, |r| r.max_rows(4));
    let runner = view.read_with(cx, |main, _| main.runner.clone());
    let many = (0..200).map(|i| {
        Command::new(format!("n{i}"), format!("Number {i}"), |_, _| {}).description("One of many.")
    });
    runner.update(cx, |runner, cx| runner.set_commands(many, cx));
    keys(cx, TOGGLE_KEY);
    type_text(cx, "number");
    let rows = listed(cx);
    assert!(rows.len() < 10, "only rows in view are drawn: {rows:?}");
    keys(cx, "up");
    let last = cx.update(|window, _| window.find("n199").bounds());
    let panel = panel(cx).unwrap();
    assert!(panel.contains(&last.center()), "{last:?} in {panel:?}");
    assert!(listed(cx).contains(&"[Number 199]".to_string()));
}

#[gpui_kit::test]
fn it_stays_inside_a_small_window_at_any_scale(cx: &mut TestAppContext) {
    let (_, cx, _) = open_app(cx, |r| r.show_all(true));
    for (scale, density) in [
        (0.75, Density::Compact),
        (1.0, Density::Comfortable),
        (2.0, Density::Comfortable),
    ] {
        cx.update(|_, cx| {
            theme::update(cx, |t| {
                t.text_scale = scale;
                t.metrics = density.metrics();
            })
        });
        cx.simulate_resize(size(px(420.0), px(420.0)));
        keys(cx, TOGGLE_KEY);
        let panel = panel(cx).unwrap();
        assert!(panel.left() > px(0.0) && panel.right() < px(420.0));
        assert!(panel.bottom() < px(420.0), "at {scale}: {panel:?}");
        assert!(!listed(cx).is_empty());
        keys(cx, "escape");
    }
}
