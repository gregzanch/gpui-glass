//! Help on a property: a tooltip that says what the property controls and,
//! when the app has a user guide, ends in a `?` button that opens the
//! property's part of it.
//!
//! The tooltip is hoverable: it stays up while the pointer is over it, so
//! the button can be reached and pressed.
//!
//! The guide's address is set once at startup with [`set_docs_base`]; every
//! help link is that address plus a [`Help::page`]. Without one the
//! tooltips show their text and no button.

use std::sync::{PoisonError, RwLock};

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::*;

use super::icons::Glyph;
use super::theme::{self, pal, pt};

/// Where the app's user guide is published, ending in a slash.
static DOCS_BASE: RwLock<Option<String>> = RwLock::new(None);

/// Width of a help tooltip's text, points.
const TIP_WIDTH: f32 = 248.0;

/// The debug selector of the tooltip's documentation button, for tests.
pub const DOCS_BUTTON: &str = "help-docs";

/// What a property's name explains on hover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Help {
    /// The property's name, as its row shows it.
    pub label: &'static str,
    /// What the property controls, in a sentence or two.
    pub text: &'static str,
    /// The page and heading of the user guide that covers it, relative to
    /// the guide's root: `link/water.html#seabed`.
    pub page: &'static str,
}

impl Help {
    /// The address of this property's part of the user guide, when the app
    /// has set one ([`set_docs_base`]).
    pub fn url(&self) -> Option<String> {
        docs_url(self.page)
    }

    /// The debug selector of this property's hover target, for tests.
    pub fn selector(&self) -> String {
        format!("help:{}:{}", self.label, self.page)
    }
}

/// Say where the app's user guide is published (`https://example.org/guide`,
/// with or without the trailing slash). An empty address takes it away
/// again, and with it the tooltips' `?` button.
pub fn set_docs_base(base: &str) {
    let base = base.trim();
    *DOCS_BASE.write().unwrap_or_else(PoisonError::into_inner) =
        (!base.is_empty()).then(|| join_base(base));
}

/// The user guide's root address, ending in a slash, if one is set.
pub fn docs_base() -> Option<String> {
    DOCS_BASE
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// `base` with exactly one trailing slash.
fn join_base(base: &str) -> String {
    format!("{}/", base.trim_end_matches('/'))
}

/// The address of `page` (a path relative to the guide's root), if the
/// guide's address is set.
pub fn docs_url(page: &str) -> Option<String> {
    docs_base().map(|base| format!("{base}{}", page.trim_start_matches('/')))
}

/// Builds the help tooltip: the property's name, what it controls, and
/// (when the guide's address is set) at the end a `?` button that opens
/// the user guide at that property.
pub fn help_tooltip(help: Help) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        Tooltip::element(move |_, cx| {
            let p = pal(cx);
            div()
                .w(theme::scaled(TIP_WIDTH, cx))
                .py(theme::scaled(5.0, cx))
                .flex()
                .flex_col()
                .gap(theme::scaled(3.0, cx))
                .font_family(theme::FONT)
                .child(
                    div()
                        .text_size(pt(theme::TEXT_SMALL, cx))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(help.label),
                )
                .child(
                    div()
                        .text_size(pt(theme::TEXT_SMALL, cx))
                        .line_height(pt(17.0, cx))
                        .text_color(p.ink_2)
                        .child(help.text),
                )
                // the way to the guide, when the app has one
                .children(
                    help.url()
                        .map(|url| div().flex().justify_end().child(docs_button(url, cx))),
                )
        })
        // a few lines of text read badly over what shows through glass
        .bg(pal(cx).glass_rgb)
        .build(window, cx)
    }
}

/// The round `?` at the end of a help tooltip. A press opens the guide in
/// the browser.
fn docs_button(url: String, cx: &App) -> impl IntoElement {
    let p = pal(cx);
    div()
        .id(DOCS_BUTTON)
        .debug_selector(|| DOCS_BUTTON.to_string())
        .size(theme::scaled(22.0, cx))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(p.chip)
        .hover(|s| s.bg(p.chip_hover))
        .cursor_pointer()
        .child(
            Icon::from(Glyph::Help)
                .with_size(theme::scaled(14.0, cx))
                .text_color(p.ink),
        )
        // on the press, not the click: the tooltip may be taken down between
        // the two when the pointer leaves it
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            cx.stop_propagation();
            cx.open_url(&url);
        })
}

/// Gives an element a help tooltip.
pub trait HelpExt: StatefulInteractiveElement + Sized {
    /// Show `help` when the pointer rests on this element.
    fn help(self, help: Help) -> Self {
        self.debug_selector(move || help.selector())
            .hoverable_tooltip(help_tooltip(help))
    }
}

impl<E: StatefulInteractiveElement + Sized> HelpExt for E {}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob import brings its own `test` macro; use the built-in one
    use core::prelude::v1::test;

    #[test]
    fn a_page_joins_the_base_with_one_slash() {
        assert_eq!(
            join_base("https://docs.example/guide"),
            "https://docs.example/guide/"
        );
        assert_eq!(
            join_base("https://docs.example/guide//"),
            "https://docs.example/guide/"
        );
    }

    #[test]
    fn links_need_the_guides_address() {
        // one test for the shared address, so no other test sees it change
        set_docs_base("");
        assert_eq!(docs_base(), None);
        assert_eq!(docs_url("link/water.html#seabed"), None);
        set_docs_base(" https://docs.example/guide ");
        assert_eq!(docs_base().as_deref(), Some("https://docs.example/guide/"));
        let help = Help {
            label: "Seabed",
            text: "What the bottom is made of.",
            page: "/link/water.html#seabed",
        };
        assert_eq!(
            help.url().as_deref(),
            Some("https://docs.example/guide/link/water.html#seabed")
        );
        set_docs_base("");
        assert_eq!(help.url(), None);
    }
}
