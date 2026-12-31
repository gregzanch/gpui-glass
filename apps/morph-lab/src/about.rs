//! The panels of the Help menu: what the app is, and its keys.

use std::sync::{Arc, LazyLock};

use gpui_glass::menu_bar::shortcut_text;
use gpui_glass::panels::PaneContent;
use gpui_glass::prelude::*;
use gpui_glass::widgets;

/// The app's name, as its windows and menus say it.
pub const NAME: &str = "Morph Lab";
/// Where the library's guide is.
pub const GUIDE: &str = "https://gregzanch.github.io/gpui-glass/";
/// The guide's page on the app.
pub const PAGE: &str = "morph-lab.html";
pub const SOURCE: &str = "https://github.com/gregzanch/gpui-glass";
pub const ISSUES: &str = "https://github.com/gregzanch/gpui-glass/issues/new";

static ICON: LazyLock<Arc<Image>> = LazyLock::new(|| {
    let png = include_bytes!("../assets/icon-256.png");
    Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec()))
});

/// The name, the version and where to read more.
pub fn about(cx: &App) -> PaneContent {
    let gap = sizes(cx).space_m;
    let link = |id: &'static str, label: &'static str, url: String| {
        widgets::chip_button(id, label, move |_, cx| cx.open_url(&url), cx)
    };
    PaneContent::new(
        div()
            .flex()
            .flex_col()
            .gap(gap)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(gap)
                    .child(img(ICON.clone()).size(theme::scaled(72.0, cx)).flex_none())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(widgets::field_label(NAME, cx))
                            .child(widgets::caption(
                                format!("Version {}", env!("CARGO_PKG_VERSION")),
                                cx,
                            )),
                    ),
            )
            .child(widgets::note(
                "A bench for tuning the morphs of gpui-glass. The backdrop is the Hopf \
                 fibration: the circles that fill a sphere in four dimensions.",
                cx,
            ))
            .child(
                div()
                    .flex()
                    .gap(gap)
                    .child(link("guide", "Guide", format!("{GUIDE}{PAGE}")))
                    .child(link("source", "Source code", SOURCE.into())),
            ),
    )
}

/// Every item of the menus that has a key, as the menus say them, so that
/// the list is never behind.
pub fn keys(cx: &App) -> PaneContent {
    let gap = sizes(cx).space_s;
    let mut list = div().flex().flex_col().gap(gap);
    for menu in cx.get_menus().unwrap_or_default() {
        let rows: Vec<_> = menu
            .items
            .iter()
            .filter_map(|item| {
                let OwnedMenuItem::Action { name, action, .. } = item else {
                    return None;
                };
                let keymap = cx.key_bindings();
                let keymap = keymap.borrow();
                let made = keymap.bindings_for_action(action.as_ref()).next()?;
                Some((name.clone(), shortcut_text(made)))
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        list = list.child(widgets::eyebrow(menu.name.to_string(), cx));
        list = list.children(rows.into_iter().map(|(name, keys)| {
            div()
                .flex()
                .justify_between()
                .gap(gap)
                .child(widgets::caption(name, cx).text_color(pal(cx).ink_2))
                .child(
                    widgets::caption(keys, cx)
                        .text_color(pal(cx).ink)
                        .flex_none(),
                )
        }));
    }
    PaneContent::new(list)
}
