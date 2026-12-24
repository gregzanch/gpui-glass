//! The user guide in `docs/`: every page is in the table of contents,
//! every sample is compiled, and no link leads nowhere.
//!
//! ```text
//! cargo test -p gpui-glass --test guide
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

/// A page's path under `docs/src`, with `/` on every platform, and its text.
type Pages = BTreeMap<String, String>;

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/src")
}

fn pages() -> Pages {
    fn collect(dir: &Path, under: &str, pages: &mut Pages) {
        for entry in std::fs::read_dir(dir).expect("the guide's folder can be read") {
            let path = entry.expect("its entries can be read").path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let name = format!("{under}{name}");
            if path.is_dir() {
                collect(&path, &format!("{name}/"), pages);
            } else if name.ends_with(".md") {
                pages.insert(
                    name,
                    std::fs::read_to_string(&path).expect("a page is text"),
                );
            }
        }
    }
    let mut pages = Pages::new();
    collect(&source(), "", &mut pages);
    pages
}

/// The lines of `page` outside its fenced code blocks.
fn prose(page: &str) -> impl Iterator<Item = &str> {
    let mut in_code = false;
    page.lines().filter(move |line| {
        let fence = line.trim_start().starts_with("```");
        in_code ^= fence;
        !in_code && !fence
    })
}

/// Where the inline links and pictures of `page` lead.
fn links(page: &str) -> Vec<&str> {
    prose(page)
        .flat_map(|line| line.split("](").skip(1))
        .filter_map(|rest| rest.split(')').next())
        .collect()
}

/// The anchors mdBook gives the headings of `page`.
fn anchors(page: &str) -> BTreeSet<String> {
    prose(page)
        .filter(|line| line.starts_with('#'))
        .map(|line| {
            line.trim_start_matches('#')
                .trim()
                .chars()
                .filter_map(|c| match c {
                    ' ' => Some('-'),
                    c if c.is_alphanumeric() || c == '-' || c == '_' => {
                        Some(c.to_ascii_lowercase())
                    }
                    _ => None,
                })
                .collect()
        })
        .collect()
}

/// `link` as written in the page `from`, as a path under `docs/src`.
/// `None` when it leaves that folder.
fn resolved(from: &str, link: &str) -> Option<String> {
    let mut parts: Vec<String> = from.split('/').map(String::from).collect();
    parts.pop();
    for part in Path::new(link).components() {
        match part {
            Component::Normal(name) => parts.push(name.to_string_lossy().into_owned()),
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(parts.join("/"))
}

#[test]
fn every_page_is_in_the_table_of_contents() {
    let mut pages = pages();
    let summary = pages.remove("SUMMARY.md").expect("the guide has a summary");
    let listed: BTreeSet<&str> = links(&summary).into_iter().collect();
    let written: BTreeSet<&str> = pages.keys().map(String::as_str).collect();
    assert_eq!(listed, written, "docs/src/SUMMARY.md and the pages differ");
}

#[test]
fn every_page_with_a_sample_is_compiled() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let library = std::fs::read_to_string(root.join("src/lib.rs")).expect("the library is text");
    let (_, listed) = library
        .split_once("pages! {")
        .expect("lib.rs lists the pages");
    let missing: Vec<String> = pages()
        .into_iter()
        .filter(|(_, page)| page.contains("```rust"))
        .map(|(name, _)| name)
        .filter(|name| !listed.contains(&format!("\"{name}\"")))
        .collect();
    assert!(
        missing.is_empty(),
        "add to `mod guide` in src/lib.rs: {missing:?}"
    );
}

#[test]
fn every_link_leads_somewhere() {
    let pages = pages();
    let mut broken = Vec::new();
    for (name, page) in &pages {
        for link in links(page) {
            if link.starts_with("https://") {
                continue;
            }
            let (file, anchor) = link.split_once('#').unwrap_or((link, ""));
            let target = if file.is_empty() {
                Some(name.clone())
            } else {
                resolved(name, file)
            };
            let good = target.is_some_and(|target| match pages.get(&target) {
                Some(page) => anchor.is_empty() || anchors(page).contains(anchor),
                None => anchor.is_empty() && source().join(&target).is_file(),
            });
            if !good {
                broken.push(format!("{name}: {link}"));
            }
        }
    }
    assert!(broken.is_empty(), "broken links: {broken:#?}");
}
