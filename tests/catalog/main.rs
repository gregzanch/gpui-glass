//! The catalog: every widget of the crate in one file, `assets/widgets.json`,
//! that says its name, its properties, its variants and the Rust that makes
//! it. It is what `gpui_glass::catalog::JSON` holds.
//!
//! Almost all of it is read from the source, so a new setter or a changed
//! doc comment is in the catalog once the file is written again:
//!
//! ```text
//! GLASS_WRITE_CATALOG=1 cargo test --features test-support --test catalog
//! ```
//!
//! `entries.rs` has what the source cannot say, `examples.rs` a use of each
//! widget, and the tests below fail when a widget is missing from either or
//! when the file is behind the code.

mod entries;
mod examples;
mod export;
mod source;

use std::collections::BTreeSet;

use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

use source::{root_dir, Source};

/// Set to write the file instead of comparing it.
const WRITE: &str = "GLASS_WRITE_CATALOG";

fn ids() -> Vec<&'static str> {
    entries::all().map(|(_, entry)| entry.id).collect()
}

#[test]
fn the_file_is_what_the_source_says() {
    let written = export::json(&export::catalog(&Source::read()));
    let file = root_dir().join("assets/widgets.json");
    if std::env::var_os(WRITE).is_some() {
        std::fs::write(&file, written).expect("the catalog can be written");
        return;
    }
    let kept = std::fs::read_to_string(&file).expect("assets/widgets.json can be read");
    // a checkout on Windows may have changed the line ends
    let kept = kept.replace("\r\n", "\n");
    if let Some((n, (kept, now))) = kept
        .lines()
        .zip(written.lines())
        .enumerate()
        .find(|(_, (kept, now))| kept != now)
    {
        panic!(
            "assets/widgets.json is behind the source at line {}:\n  file:   {kept}\n  source: {now}\n\
             write it again with {WRITE}=1 cargo test --features test-support --test catalog",
            n + 1
        );
    }
    assert_eq!(kept.len(), written.len(), "one of the two ends early");
}

#[test]
fn every_public_element_is_in_the_catalog_or_left_out_by_name() {
    let source = Source::read();
    let made: BTreeSet<String> = entries::all()
        .flat_map(|(_, entry)| entry.makes)
        .flat_map(|path| {
            // the function itself, the type it belongs to, the one it returns
            let mut names = vec![path.to_string()];
            names.extend(path.rsplit_once("::").map(|(of, _)| of.to_string()));
            names.extend(export::made_type(&source, path));
            names
        })
        .collect();
    let left_out: BTreeSet<&str> = entries::LEFT_OUT.iter().map(|(path, _)| *path).collect();
    let public: BTreeSet<String> = source
        .elements()
        .iter()
        .map(|item| format!("{}::{}", item.module, item.name))
        .collect();
    let missing: Vec<&String> = public
        .iter()
        .filter(|path| !made.contains(*path) && !left_out.contains(path.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "no entry in tests/catalog/entries.rs makes {missing:?}: add one, or name it in LEFT_OUT"
    );
    let stale: Vec<&&str> = left_out
        .iter()
        .filter(|path| !public.contains(**path))
        .collect();
    assert!(stale.is_empty(), "LEFT_OUT names {stale:?}, which are gone");
}

/// Files made by other tools hold these ids, so one that was given out is
/// never renamed or taken away, and never given to another widget.
#[test]
fn ids_are_kept_for_good() {
    let known = std::fs::read_to_string(root_dir().join("tests/catalog/ids.txt"))
        .expect("the ids can be read");
    let known: Vec<&str> = known
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let now = ids();
    for id in &known {
        assert!(
            now.contains(id),
            "the id {id} is gone: give it back to its widget"
        );
    }
    for id in &now {
        assert!(
            known.contains(id),
            "{id} is new: add it to tests/catalog/ids.txt"
        );
        assert!(
            id.starts_with(|c: char| c.is_ascii_lowercase())
                && id.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
            "{id} is not in lower case with dashes"
        );
    }
    assert_eq!(now.iter().collect::<BTreeSet<_>>().len(), now.len());
}

#[test]
fn the_descriptions_are_whole() {
    let source = Source::read();
    let catalog = export::catalog(&source);
    let ids = ids();
    for widget in &catalog.widgets {
        let id = widget.id;
        assert!(!widget.summary.is_empty(), "{id} has no doc comment");
        // a panel without tabs says so with `()`
        let example = widget.example.replace("::<()>", "");
        assert!(
            widget
                .make
                .iter()
                .any(|make| example.contains(&format!("{}(", make.called()))),
            "the example of {id} does not make one"
        );
        for of in &widget.part_of {
            assert!(ids.contains(of), "{id} is part of {of}, which is no id");
        }
        for prop in &widget.props {
            assert!(
                prop.method.is_none() || !prop.summary.is_empty() || !prop.argument_of.is_empty(),
                "{id}: .{} has no doc comment",
                prop.name
            );
        }
        let page = widget.rust.guide.rsplit('/').next().unwrap_or_default();
        let page = page.replace(".html", ".md");
        assert!(
            root_dir().join("docs/src").join(&page).exists(),
            "{id}: the guide has no page {page}"
        );
    }
}

/// The split button, read the way another tool would: from the JSON alone.
#[test]
fn a_reader_finds_the_call_from_the_id() {
    let catalog: serde_json::Value =
        serde_json::from_str(gpui_glass::catalog::JSON).expect("the catalog is JSON");
    assert_eq!(catalog["format"], export::FORMAT);
    let widgets = catalog["widgets"].as_array().expect("a list of widgets");
    let split = widgets
        .iter()
        .find(|w| w["id"] == "split-button")
        .expect("the split button");
    assert_eq!(split["rust"]["path"], "gpui_glass::widgets::SplitButton");
    assert_eq!(
        split["make"][0]["code"],
        "SplitButton::new(id, label, on_click)"
    );
    let prop = |name: &str| {
        let props = split["props"].as_array().expect("its properties");
        props
            .iter()
            .find(|p| p["name"] == name)
            .unwrap_or_else(|| panic!("no property {name}"))
    };
    assert_eq!(prop("label")["kind"], "text");
    assert_eq!(prop("label")["required"], true);
    assert_eq!(prop("item")["repeats"], true);
    assert_eq!(prop("item")["args"][1]["kind"], "action");
    assert_eq!(prop("disabled")["default"], false);
    let disabled = &split["variants"][0];
    assert_eq!(disabled["name"], "disabled");
    assert_eq!(disabled["values"][1]["code"], ".disabled(true)");
    assert_eq!(split["states"][2], "open");

    // a choice comes with the names the code uses
    let icon = widgets
        .iter()
        .find(|w| w["id"] == "icon-button")
        .expect("the icon button");
    let look = &icon["variants"][0];
    assert_eq!(look["name"], "look");
    assert_eq!(look["values"][1]["code"], "ButtonLook::Selected");
}

/// A window that holds one example.
struct Stage(usize);

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (_, draw) = examples::DRAWN[self.0];
        div().size_full().relative().child(draw(window, cx))
    }
}

#[gpui_kit::test]
fn every_example_draws(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
    for (at, (name, _)) in examples::DRAWN.iter().enumerate() {
        // names the one that fails
        println!("drawing {name}");
        let (_, window) = cx.add_window_view(|_, _| Stage(at));
        window.run_until_parked();
    }
    let drawn: BTreeSet<String> = examples::DRAWN
        .iter()
        .map(|(name, _)| name.replace('_', "-"))
        .collect();
    for id in ids() {
        let without_math = id == "math" && !cfg!(feature = "math");
        assert!(
            drawn.contains(id) || without_math,
            "DRAWN in tests/catalog/examples.rs leaves out {id}"
        );
    }
}
