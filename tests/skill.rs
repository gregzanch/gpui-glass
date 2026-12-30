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

#[test]
fn the_calls_in_the_tables_are_the_sources() {
    let sources = texts("src", "rs");
    let page = read(PAGES[1]);
    let mut checked = 0;
    for row in page.lines().filter(|line| line.starts_with("| `")) {
        let cell = row.split('|').nth(1).unwrap_or_default();
        let mut owner = None;
        // the code spans of the row's first cell
        for span in cell.split('`').skip(1).step_by(2) {
            let Some((path, arguments)) = span.split_once('(') else {
                continue;
            };
            let arguments = arguments.trim_end_matches(')');
            if arguments == ".." || arguments.contains('(') {
                continue;
            }
            let written: Vec<&str> = arguments.split(',').map(str::trim).collect();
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
        checked > 40,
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
