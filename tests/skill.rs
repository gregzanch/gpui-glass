//! The coding skill in `skills/gpui-glass-code`: its samples compile and do
//! what it says, and the calls, pages and examples it names exist.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test skill
//! ```
//!
//! Every `rust` block of the skill is a file in `tests/skill`, compiled
//! here. To change a sample, change both.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: impl AsRef<Path>) -> String {
    let path = root().join(path);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The files of `dir` and below that end in `extension`, as text.
fn texts(dir: &str, extension: &str) -> Vec<(PathBuf, String)> {
    fn collect(dir: &Path, extension: &str, found: &mut Vec<(PathBuf, String)>) {
        for entry in std::fs::read_dir(dir).expect("the folder can be read") {
            let path = entry.expect("its entries can be read").path();
            if path.is_dir() {
                collect(&path, extension, found);
            } else if path.extension().is_some_and(|e| e == extension) {
                let text = read(&path);
                found.push((path, text));
            }
        }
    }
    let mut found = Vec::new();
    collect(&root().join(dir), extension, &mut found);
    found
}

#[allow(dead_code)]
#[path = "../skills/gpui-glass-code/templates/document.rs"]
mod document;
#[allow(dead_code)]
#[path = "../skills/gpui-glass-code/templates/floating.rs"]
mod floating;
/// The apps an agent starts from. Each has its own tests, which run here.
#[allow(dead_code)]
#[path = "../skills/gpui-glass-code/templates/tiled.rs"]
mod tiled;

const PAGES: [&str; 2] = [
    "skills/gpui-glass-code/SKILL.md",
    "skills/gpui-glass-code/REFERENCE.md",
];

// ---- the samples, as an app has them ----

/// The whole app of `SKILL.md`, with the test of `REFERENCE.md`.
#[allow(dead_code)]
mod app {
    include!("skill/app.rs");

    mod tests {
        use super::*;
        include!("skill/test.rs");
        use gpui_kit::test::TestWindowExt;
        include!("skill/look.rs");

        #[gpui_kit::test]
        fn the_button_and_the_segments_reach_the_view(cx: &mut TestAppContext) {
            cx.update(|cx| {
                gpui_kit::init(cx);
                gpui_glass::init(cx);
            });
            let (view, cx) = cx.add_window_view(|_, _| {
                let mut main = Main::new();
                main.cutoff = 50.0;
                main
            });
            cx.run_until_parked();
            press("Pulse", cx);
            press("Reset", cx);
            view.read_with(cx, |main, _| {
                assert!(main.wave == Wave::Pulse);
                assert_eq!(main.cutoff, 1000.0);
            });
        }
    }
}

/// A button whose action needs the context, and one in a panel's header.
mod buttons {
    use gpui_glass::prelude::*;
    use gpui_kit::test::TestWindowExt;

    include!("skill/press_with.rs");
    include!("skill/header.rs");

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Only;

    impl Pane for Only {
        const FIXED: &'static [Self] = &[Only];
        fn width(self) -> f32 {
            280.0
        }
        fn key(self) -> Option<&'static str> {
            Some("only")
        }
        fn default_groups() -> Vec<(Vec<Self>, PanelAnchor)> {
            vec![(vec![Only], PanelAnchor::Left(0))]
        }
    }

    impl Titled for Only {
        fn title(self) -> &'static str {
            "Only"
        }
    }

    struct Main {
        layout: Entity<PanelLayout<Only>>,
        added: Vec<Entity<u32>>,
        /// Whether the window handed over was the one on screen.
        in_window: bool,
    }

    impl Render for Main {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            app::root(cx).child(Panels::new(&self.layout).show(window, cx, |_, cx| {
                let add = press_with(cx, |main: &mut Main, window, cx| {
                    main.added.push(cx.new(|_| 1));
                    main.in_window = window.viewport_size().width > px(0.0);
                });
                pane(div().h(px(80.0)), add, cx)
            }))
        }
    }

    #[gpui_kit::test]
    fn a_header_button_acts_and_does_not_drag_its_panel(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
        });
        let (view, cx) = cx.add_window_view(|_, cx| Main {
            layout: cx.new(|_| PanelLayout::default()),
            added: Vec::new(),
            in_window: false,
        });
        cx.run_until_parked();
        let place = |cx: &mut VisualTestContext| {
            cx.update(|window, _| window.find("add").bounds().center())
        };

        let at = place(cx);
        cx.simulate_click(at, Modifiers::none());
        view.read_with(cx, |main, _| {
            assert_eq!(main.added.len(), 1);
            assert!(main.in_window);
        });

        // the same press, dragged well away: the panel stays
        let away = at + point(px(120.0), px(90.0));
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(away, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(away, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(place(cx), at);
    }
}

/// Work off the draw.
mod background {
    use std::rc::Rc;

    use gpui_glass::prelude::*;

    fn heavy(input: &[f64]) -> Vec<f64> {
        input.iter().map(|v| v * 2.0).collect()
    }

    include!("skill/background.rs");

    #[gpui_kit::test]
    fn the_result_arrives_in_the_view(cx: &mut TestAppContext) {
        let solver = cx.new(|_| Solver {
            result: None,
            running: None,
        });
        solver.update(cx, |solver, cx| solver.solve(vec![1.0, 2.0], cx));
        assert!(solver.read_with(cx, |s, _| s.running.is_some() && s.result.is_none()));
        cx.run_until_parked();
        solver.read_with(cx, |solver, _| {
            assert!(solver.running.is_none());
            assert_eq!(solver.result.as_deref(), Some(&vec![2.0, 4.0]));
        });
    }
}

/// The row and the plot, drawn once.
mod views {
    use std::rc::Rc;

    use gpui_glass::prelude::*;

    include!("skill/above.rs");
    include!("skill/readout.rs");
    include!("skill/plot.rs");

    impl Render for Response {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let count = readout("Points", self.points.len().to_string(), cx);
            app::root(cx).child(above(count, self.draw(), cx))
        }
    }

    #[gpui_kit::test]
    fn the_row_and_the_plot_draw(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
        });
        let (view, cx) = cx.add_window_view(|_, cx| Response::new("", cx));
        view.update(cx, |view, cx| {
            view.set(vec![[20.0, -3.0], [2000.0, 0.0]], cx)
        });
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |view, _| view.points.len()), 2);
    }
}

/// Cards of the app's own.
mod own {
    use gpui_glass::debug::{Mark, Marked};
    use gpui_glass::prelude::*;
    use gpui_kit::test::TestQueryExt;

    include!("skill/cards.rs");

    struct Main {
        swatches: Vec<Swatch>,
        chosen: Option<u64>,
    }

    impl Render for Main {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let grid = cards(&self.swatches, self.chosen, cx);
            app::root(cx).child(div().w(theme::scaled(330.0, cx)).h_full().child(grid))
        }
    }

    #[gpui_kit::test]
    fn the_cards_wrap_and_are_pressed(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
        });
        let swatch = |id: u64| Swatch {
            id,
            name: format!("Color {id}"),
            color: [40, 90, 160],
        };
        let (view, cx) = cx.add_window_view(|_, _| Main {
            swatches: (0..5).map(swatch).collect(),
            chosen: None,
        });
        cx.run_until_parked();
        let place = |label: &str, cx: &mut VisualTestContext| {
            cx.update(|window, _| window.find_by_label(label).bounds())
        };
        let (first, last) = (place("Color 0", cx), place("Color 4", cx));
        assert!(last.origin.y > first.origin.y, "the fifth is on a new line");
        cx.simulate_click(last.center(), Modifiers::none());
        assert_eq!(view.read_with(cx, |main, _| main.chosen), Some(4));

        view.update(cx, |main, cx| {
            main.swatches.clear();
            cx.notify();
        });
        cx.run_until_parked();
        let none = cx.update(|window, _| window.find_all_by_label("Color 0").len());
        assert_eq!(none, 0);
    }
}

/// A question over the window, work in parts, and a clock that runs.
mod recipes {
    use gpui_glass::prelude::*;
    use gpui_kit::test::TestQueryExt;

    include!("skill/ask.rs");
    include!("skill/progress.rs");
    include!("skill/frames.rs");

    fn slow(_part: u32) {}

    struct Main {
        parts: usize,
        asking: bool,
        done: f32,
        working: Option<Task<()>>,
        run: Entity<RunLoop>,
        ran: u32,
    }

    impl Main {
        fn new(cx: &mut Context<Self>) -> Self {
            Main {
                parts: 3,
                asking: false,
                done: 0.0,
                working: None,
                run: run::drive(20.0, cx, |main: &mut Main, steps, cx| {
                    main.ran += steps;
                    if main.ran >= 10 {
                        main.run.update(cx, |run, cx| run.pause(cx));
                    }
                }),
                ran: 0,
            }
        }
    }

    impl Render for Main {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let under = widgets::chip_button("ask", "Ask", cx.press(|main| main.asking = true), cx);
            let question = self.asking.then(|| question(cx));
            let row = controls::progress_row("done", "Reading", self.done);
            app::root(cx).child(under).child(row).children(question)
        }
    }

    fn open(cx: &mut TestAppContext) -> (Entity<Main>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
        });
        let (view, cx) = cx.add_window_view(|_, cx| Main::new(cx));
        cx.run_until_parked();
        (view, cx)
    }

    #[gpui_kit::test]
    fn the_question_covers_the_window_until_it_is_answered(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let press = |label: &str, cx: &mut VisualTestContext| {
            let at = cx.update(|window, _| window.find_by_label(label).bounds().center());
            cx.simulate_click(at, Modifiers::none());
            cx.run_until_parked();
        };
        let state =
            |cx: &mut VisualTestContext| view.read_with(cx, |main, _| (main.asking, main.parts));
        press("Ask", cx);
        assert_eq!(state(cx), (true, 3));
        press("Keep", cx);
        assert_eq!(state(cx), (false, 3));
        press("Ask", cx);
        press("Delete", cx);
        assert_eq!(state(cx), (false, 0));
    }

    #[gpui_kit::test]
    fn the_parts_add_up_and_the_task_ends(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        view.update(cx, work);
        assert!(view.read_with(cx, |main, _| main.working.is_some()));
        cx.run_until_parked();
        view.read_with(cx, |main, _| {
            assert_eq!(main.done, 1.0);
            assert!(main.working.is_none());
        });
    }

    #[gpui_kit::test]
    fn the_run_loop_runs_frame_by_frame_and_may_stop_itself(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let run = view.read_with(cx, |main, _| main.run.clone());
        cx.update(|window, cx| run.update(cx, |run, cx| run.play(window, cx)));
        play(4, cx);
        let ran = view.read_with(cx, |main, _| main.ran);
        assert!(
            (4..=8).contains(&ran),
            "{ran} steps in 0.4 s at 20 a second"
        );
        play(10, cx);
        assert!(!run.read_with(cx, |run, _| run.playing()));
    }
}

/// A drag that is one step to undo.
mod drag {
    use std::time::{Duration, Instant};

    use gpui_glass::prelude::*;
    use gpui_kit::test::TestQueryExt;

    include!("skill/drag.rs");

    impl Render for Main {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let spec = SliderSpec::new(0.0, 100.0, |v| format!("{v:.0}"));
            app::root(cx).child(watch_presses(cx)).child(
                SliderRow::new("gain", "Gain", self.gain, spec).on_change(
                    cx.bind_value(|main: &mut Main, v| main.edit("Gain", |main| main.gain = v)),
                ),
            )
        }
    }

    #[gpui_kit::test]
    fn a_drag_is_recorded_once_when_it_ends(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
        });
        // with no merging, each record is an entry: a drag with pauses in it
        let mut history = History::new("Opened").merge_window(Duration::ZERO);
        history.record(0.0, |_| "Opened".into(), Instant::now());
        let (view, cx) = cx.add_window_view(|_, _| Main {
            gain: 0.0,
            history,
            pressed: false,
            unrecorded: None,
        });
        cx.run_until_parked();
        let entries =
            |cx: &mut VisualTestContext| view.read_with(cx, |main, _| main.history.entries().len());
        let gain = |cx: &mut VisualTestContext| view.read_with(cx, |main, _| main.gain);
        let rail = cx.update(|window, _| window.find_by_label("Gain").bounds());
        let y = rail.center().y;
        let at = |part: f32| point(rail.left() + rail.size.width * part, y);

        for (from, to) in [(0.2, 0.6), (0.6, 0.9)] {
            let before = entries(cx);
            cx.simulate_mouse_down(at(from), MouseButton::Left, Modifiers::none());
            for step in 1..=8 {
                let part = from + (to - from) * step as f32 / 8.0;
                cx.simulate_mouse_move(at(part), MouseButton::Left, Modifiers::none());
            }
            assert_eq!(entries(cx), before, "nothing while it moves");
            // let go outside the window
            let out = point(px(-50.0), px(-50.0));
            cx.simulate_mouse_up(out, MouseButton::Left, Modifiers::none());
            assert_eq!(entries(cx), before + 1, "one when it ends");
        }
        assert!(gain(cx) > 80.0);
        view.update(cx, |main, _| main.undo());
        assert!(
            (50.0..70.0).contains(&gain(cx)),
            "the end of the first drag"
        );

        // without a press there is nothing to wait for
        view.update(cx, |main, _| main.edit("Gain", |main| main.gain = 5.0));
        view.read_with(cx, |main, _| assert!(main.unrecorded.is_none()));
    }
}

/// The same with the slider's own call for the end of a drag.
mod drag_end {
    use std::time::{Duration, Instant};

    use gpui_glass::prelude::*;
    use gpui_kit::test::TestQueryExt;

    include!("skill/drag_end.rs");

    impl Render for Main {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            app::root(cx).child(self.row(cx))
        }
    }

    #[gpui_kit::test]
    fn the_slider_says_when_a_drag_has_ended(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
        });
        let mut history = History::new("Opened").merge_window(Duration::ZERO);
        history.record(0.0, |_| "Opened".into(), Instant::now());
        let (view, cx) = cx.add_window_view(|_, _| Main { gain: 0.0, history });
        cx.run_until_parked();
        let entries =
            |cx: &mut VisualTestContext| view.read_with(cx, |main, _| main.history.entries().len());
        let rail = cx.update(|window, _| window.find_by_label("Gain").bounds());
        let at = |part: f32| point(rail.left() + rail.size.width * part, rail.center().y);

        cx.simulate_mouse_down(at(0.2), MouseButton::Left, Modifiers::none());
        for step in 1..=8 {
            let part = 0.2 + 0.05 * step as f32;
            cx.simulate_mouse_move(at(part), MouseButton::Left, Modifiers::none());
        }
        assert_eq!(entries(cx), 1, "nothing while it moves");
        cx.simulate_mouse_up(at(0.6), MouseButton::Left, Modifiers::none());
        assert_eq!(entries(cx), 2, "one when it ends");
        view.read_with(cx, |main, _| {
            assert_ne!(main.gain, 0.0);
            assert_eq!(main.history.entries()[1].state, main.gain);
        });
    }
}

/// What `REFERENCE.md` says of labels and presses.
mod labels {
    use gpui_glass::prelude::*;
    use gpui_kit::test::TestQueryExt;

    #[derive(Default)]
    struct Main {
        level: f64,
        kind: usize,
        name: String,
    }

    impl Render for Main {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let kinds = ["Low", "High"].map(String::from);
            let spec = SliderSpec::new(0.0, 10.0, |v| format!("{v:.1}"));
            app::root(cx)
                .flex()
                .flex_col()
                .child(
                    SliderRow::new("level", "Level", self.level, spec)
                        .on_change(cx.bind_value(|main, v| main.level = v)),
                )
                .child(widgets::choice_row(
                    "kind",
                    "Kind",
                    self.kind,
                    &kinds,
                    cx.bind(|main, i| main.kind = i),
                    cx,
                ))
                .child(
                    widgets::text_row("name", "Name", &self.name, cx.bind(|main, t| main.name = t))
                        .placeholder("Untitled"),
                )
        }
    }

    #[gpui_kit::test]
    fn each_control_is_named_and_pressed_as_the_table_says(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
        });
        let (view, cx) = cx.add_window_view(|_, _| Main::default());
        cx.run_until_parked();
        let press = |label: &str, cx: &mut VisualTestContext| {
            let at = cx.update(|window, _| window.find_by_label(label).bounds().center());
            cx.simulate_click(at, Modifiers::none());
            cx.run_until_parked();
        };

        press("Level", cx);
        let level = view.read_with(cx, |main, _| main.level);
        assert!(
            (level - 5.0).abs() < 0.2,
            "the middle of the range: {level}"
        );

        press("Kind", cx);
        press("High", cx);
        assert_eq!(view.read_with(cx, |main, _| main.kind), 1);

        let named = |label: &str, cx: &mut VisualTestContext| {
            cx.update(|window, _| window.find_all_by_label(label).len())
        };
        assert_eq!(named("Name", cx), 0);
        assert_eq!(named("Untitled", cx), 1);
        press("Untitled", cx);
        cx.simulate_input("Hall");
        assert_eq!(view.read_with(cx, |main, _| main.name.clone()), "Hall");
    }
}

/// Shortcuts of the app.
mod keys {
    use gpui_glass::prelude::*;

    include!("skill/keys.rs");

    #[gpui_kit::test]
    fn a_bound_key_and_a_tool_key_reach_the_root(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
            bind_keys(cx);
        });
        let (view, cx) = cx.add_window_view(Editor::new);
        cx.run_until_parked();
        cx.simulate_keystrokes("g backspace");
        view.read_with(cx, |editor, _| {
            assert!(editor.tool == Tool::Move);
            assert_eq!(editor.parts, 2);
        });
    }
}

// ---- what the pages say ----

/// The fenced `rust` blocks of `page`.
fn rust_blocks(page: &str) -> Vec<String> {
    page.split("```rust\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn every_sample_is_one_that_is_compiled() {
    let mut files = texts("tests/skill", "rs");
    for page in PAGES {
        for block in rust_blocks(&read(page)) {
            let at = files.iter().position(|(_, text)| *text == block);
            let at = at.unwrap_or_else(|| {
                panic!("a sample of {page} is not a file in tests/skill:\n{block}")
            });
            files.remove(at);
        }
    }
    let left: Vec<_> = files.iter().map(|(path, _)| path).collect();
    assert!(left.is_empty(), "samples no page shows: {left:?}");
}

/// The names of the parameters of `declaration`, which starts after its
/// opening parenthesis.
fn parameters(declaration: &str) -> Vec<String> {
    let text = declaration.replace("->", "  ");
    let (mut depth, mut from, mut parts) = (0, 0, Vec::new());
    for (at, c) in text.char_indices() {
        match c {
            '(' | '<' | '[' => depth += 1,
            ')' if depth == 0 => {
                parts.push(&text[from..at]);
                break;
            }
            ')' | '>' | ']' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&text[from..at]);
                from = at + 1;
            }
            _ => {}
        }
    }
    parts
        .into_iter()
        .filter_map(|part| part.split_once(':'))
        .map(|(name, _)| name.trim().trim_start_matches("mut ").to_string())
        .collect()
}

/// The parameters of a free function, or of `owner`'s method, in `src`.
fn declared(sources: &[(PathBuf, String)], owner: Option<&str>, name: &str) -> Option<Vec<String>> {
    // the first `sign` in `text` that is the whole name, and what follows it
    let after = |text: &str, sign: &str| {
        text.match_indices(sign).find_map(|(at, _)| {
            let rest = &text[at + sign.len()..];
            // past the type parameters, if there are any
            let open = rest.starts_with(['(', '<']).then(|| rest.find('('))??;
            Some(parameters(&rest[open + 1..]))
        })
    };
    sources.iter().find_map(|(_, text)| match owner {
        None => after(text, &format!("\npub fn {name}")),
        Some(owner) => text
            .split("\nimpl")
            .skip(1)
            .filter(|block| {
                let head = block.split('{').next().unwrap_or_default();
                let of = head.trim().rsplit(' ').next().unwrap_or_default();
                !head.contains(" for ") && of.split('<').next() == Some(owner)
            })
            .find_map(|block| after(block.split("\n}").next()?, &format!("pub fn {name}"))),
    })
}

/// Runs the skill's `glass`. `None` where there is no Python to run it.
fn glass(arguments: &[&str]) -> Option<std::process::Output> {
    let script = root().join("skills/gpui-glass-code/scripts/glass");
    let python = || std::process::Command::new("python3");
    // Windows may have a `python3` that only offers to install one
    let there = python().arg("--version").output();
    if !there.is_ok_and(|run| run.status.success()) {
        eprintln!("skipped: there is no python3");
        return None;
    }
    let run = python()
        .arg(script)
        .args(arguments)
        .env("PYTHONIOENCODING", "utf-8")
        .current_dir(root())
        .output();
    Some(run.expect("python3 runs"))
}

fn printed(run: &std::process::Output) -> String {
    String::from_utf8_lossy(&run.stdout).replace("\r\n", "\n")
}

/// After a change to the crate's calls, write the page again:
/// `python3 skills/gpui-glass-code/scripts/glass api . > skills/gpui-glass-code/API.md`
#[test]
fn the_page_of_calls_is_the_source() {
    let Some(run) = glass(&["api", "."]) else {
        return;
    };
    assert!(run.status.success());
    assert!(
        printed(&run) == read("skills/gpui-glass-code/API.md"),
        "API.md is behind the source: write it again with `glass api`"
    );
}

#[test]
fn the_checker_passes_the_templates_and_finds_each_mistake() {
    let templates = "skills/gpui-glass-code/templates";
    let Some(run) = glass(&["check", templates]) else {
        return;
    };
    assert!(run.status.success(), "{}", printed(&run));

    let bad = r##"use gpui_kit::*;
fn render(&mut self, cx: &mut Context<Self>) {
    let made = cx.new(|_| 1);
    let text = std::fs::read_to_string("a");
    div().p(px(12.0)).bg(rgb(0x112233)).border(px(0.0)); // px(9.0)
    SliderRow::new("a", "A", 1.0, spec);
    widgets::text_row("a", "px(3.0)", "", change);
    Section::new("t").content(Table::new("x").fill());
}
#[cfg(test)]
mod tests { fn t() { px(4.0); } }
"##;
    let file = std::env::temp_dir().join(format!("glass-check-{}.rs", std::process::id()));
    std::fs::write(&file, bad).unwrap();
    let run = glass(&["check", file.to_str().unwrap()]);
    std::fs::remove_file(&file).unwrap();
    let run = run.expect("it ran a moment ago");
    assert!(!run.status.success());
    let found = printed(&run);
    let lines: Vec<&str> = found
        .lines()
        .filter_map(|line| line.rsplit_once(".rs:")?.1.split(':').next())
        .collect();
    assert_eq!(lines, ["1", "3", "4", "5", "5", "6", "7", "8"], "{found}");
}

#[test]
fn a_new_app_has_all_its_files() {
    let folder = std::env::temp_dir().join(format!("Glass App {}", std::process::id()));
    for template in ["tiled", "floating", "document"] {
        let Some(run) = glass(&["new", folder.to_str().unwrap(), template]) else {
            return;
        };
        assert!(run.status.success());
        let made = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap();
        let written = read(format!("skills/gpui-glass-code/templates/{template}.rs"));
        assert!(made("src/main.rs").replace("\r\n", "\n") == written);
        assert!(made("Cargo.toml").contains("name = \"glass-app-"));
        assert_eq!(
            made("rust-toolchain.toml").lines().next(),
            Some("[toolchain]")
        );
        // it does not write over an app that is there
        let again = glass(&["new", folder.to_str().unwrap(), template]).unwrap();
        assert!(!again.status.success());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

#[test]
fn the_calls_in_the_tables_are_the_sources() {
    let sources = texts("src", "rs");
    let page = read(PAGES[0]);
    let table = page
        .split("## Which part to use")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("the table of parts");
    let mut checked = 0;
    for row in table.lines().filter(|line| line.starts_with("| ")) {
        let mut owner = None;
        for span in row.split('`').skip(1).step_by(2) {
            let Some((path, arguments)) = span.split_once('(') else {
                continue;
            };
            let arguments = arguments.trim_end_matches(')');
            if span.starts_with('&') || arguments == ".." || arguments.contains('(') {
                continue;
            }
            let written: Vec<&str> = arguments
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .collect();
            let (before, name) = path.rsplit_once(['.', ':']).unwrap_or(("", path));
            let before = before.trim_end_matches(':');
            if before.starts_with(|c: char| c.is_uppercase()) {
                owner = Some(before);
            }
            let found = declared(&sources, owner, name)
                .unwrap_or_else(|| panic!("`{span}` is not in the source"));
            assert_eq!(written, found, "the arguments of `{span}`");
            checked += 1;
        }
    }
    assert!(
        checked > 30,
        "only {checked} calls were found in the tables"
    );
}

#[test]
fn the_pages_and_examples_it_names_exist() {
    let page = read(PAGES[1]);
    let table = page
        .split("## Which page to read")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("the table of pages");
    let mut named = 0;
    for row in table.lines().skip(4) {
        // the first column is words
        let files = row.splitn(3, '|').nth(2).unwrap_or_default();
        for span in files.split('`').skip(1).step_by(2) {
            let file = if span.ends_with(".md") {
                format!("docs/src/{span}")
            } else {
                format!("examples/{span}.rs")
            };
            assert!(root().join(&file).is_file(), "{file} does not exist");
            named += 1;
        }
    }
    assert!(named > 40, "only {named} names were found in the table");
}

#[test]
fn every_skill_is_named_like_its_folder() {
    for (path, text) in texts("skills", "md") {
        if path.file_name().is_none_or(|name| name != "SKILL.md") {
            continue;
        }
        let folder = path.parent().and_then(Path::file_name).unwrap();
        let mut head = text.lines().skip(1);
        let name = head.next().and_then(|line| line.strip_prefix("name: "));
        assert_eq!(name, folder.to_str());
        let description = head
            .next()
            .and_then(|line| line.strip_prefix("description: "))
            .expect("a description on the third line");
        // agents refuse a longer one
        assert!(
            description.len() <= 1024,
            "{name:?} describes itself at length"
        );
    }
}
