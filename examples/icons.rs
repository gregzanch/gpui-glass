//! Every shared icon, and an icon set of the app's own.
//!
//! ```text
//! cargo run --example icons
//! ```
//!
//! `Glyph` is the set gpui-glass draws with. `stroke_icons!` declares an
//! app's own set the same way: each icon is the drawing inside a 24-unit
//! SVG, stroked in white, which gpui tints with the text color. Hand every
//! set to `Assets` and its icons go wherever an `Icon` is taken. Click one
//! to see it large with its asset path.

mod common;

use std::fmt::Debug;

use gpui_glass::glass::GlassPanel;
use gpui_glass::icons::{self, Assets, Glyph, IconSet};
use gpui_glass::theme::{self, pal, pt};
use gpui_glass::widgets::{self, ButtonLook};
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::*;

gpui_glass::stroke_icons! {
    /// The example's own icons, served under `demo/`.
    pub enum DemoIcon("demo/") {
        Wave = "wave" => r#"<path d="M2 12C5 4 8 4 12 12S19 20 22 12"/>"#,
        Bolt = "bolt" => r#"<path d="M13 3L5 13.5H11L10 21L19 10H13Z"/>"#,
        Heart = "heart" =>
            r#"<path d="M12 20C4 14.5 3 10.5 3 8.5A4.5 4.5 0 0 1 12 7A4.5 4.5 0 0 1 21 8.5C21 10.5 20 14.5 12 20Z"/>"#,
        Flag = "flag" => r#"<path d="M6 21V4M6 5H18L15 9L18 13H6"/>"#,
    }
}

/// Icons in a row of the grid.
const COLUMNS: usize = 7;
/// Width of a grid cell: a button over the icon's name.
const CELL: f32 = 84.0;
/// Width of the grid panel's content.
const GRID_WIDTH: f32 = COLUMNS as f32 * CELL;

/// The icon shown large: its name, the path `Assets` serves it under and
/// the drawing inside its SVG.
#[derive(Clone)]
struct Picked {
    name: String,
    path: SharedString,
    body: &'static str,
}

impl Picked {
    fn of<I: IconSet + Debug>(icon: I) -> Picked {
        Picked {
            name: format!("{icon:?}"),
            path: icons::path(icon),
            body: icon.body(),
        }
    }
}

struct IconsDemo {
    picked: Picked,
    shot: common::Shot,
}

impl IconsDemo {
    /// One cell per icon of set `I`: a button over the icon's name.
    fn cells<I: IconSet + Debug>(&self, cx: &mut Context<Self>) -> Vec<Div> {
        I::ALL
            .iter()
            .map(|&icon| {
                let picked = Picked::of(icon);
                let chosen = picked.path == self.picked.path;
                let pick = cx.entity();
                div()
                    .w(px(CELL))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .child(widgets::icon_button(
                        picked.path.clone(),
                        Icon::default().path(picked.path.clone()),
                        36.0,
                        if chosen {
                            ButtonLook::Selected
                        } else {
                            ButtonLook::Chip
                        },
                        {
                            let picked = picked.clone();
                            move |_, cx| {
                                pick.update(cx, |demo, cx| {
                                    demo.picked = picked.clone();
                                    cx.notify();
                                })
                            }
                        },
                        cx,
                    ))
                    .child(widgets::caption(picked.name, cx))
            })
            .collect()
    }

    /// The cells in rows of [`COLUMNS`], spread over the panel's width.
    fn grid(cells: Vec<Div>) -> Div {
        let mut rows = div().flex().flex_col().gap(px(12.0));
        let mut cells = cells.into_iter().peekable();
        while cells.peek().is_some() {
            let row: Vec<Div> = cells.by_ref().take(COLUMNS).collect();
            // empty cells keep a short last row in the same columns
            let blanks = (row.len()..COLUMNS).map(|_| div().w(px(CELL)));
            rows = rows.child(
                div()
                    .flex()
                    .justify_between()
                    .children(row)
                    .children(blanks),
            );
        }
        rows
    }

    /// The picked icon at 72 points, its path and its drawing.
    fn detail(&self, cx: &App) -> Div {
        let p = pal(cx);
        let mono = |text: SharedString| {
            div()
                .font_family(theme::FONT_MONO)
                .text_size(pt(theme::TEXT_SMALL, cx))
                .text_color(p.ink_2)
                .child(text)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .h(px(120.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(theme::R_CARD))
                    .bg(p.plot_bg)
                    .child(
                        Icon::default()
                            .path(self.picked.path.clone())
                            .with_size(px(72.0))
                            .text_color(theme::accent(cx)),
                    ),
            )
            .child(widgets::eyebrow("Asset path", cx))
            .child(mono(self.picked.path.clone()))
            .child(widgets::eyebrow("Drawing", cx))
            .child(mono(self.picked.body.into()))
    }
}

impl Render for IconsDemo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        let glyphs = Self::grid(self.cells::<Glyph>(cx));
        let own = Self::grid(self.cells::<DemoIcon>(cx));
        let room = f32::from(window.viewport_size().height) - 2.0 * theme::EDGE;
        let body = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(widgets::eyebrow(
                format!("Glyph: {} shared icons", Glyph::ALL.len()),
                cx,
            ))
            .child(glyphs)
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("DemoIcon: declared by this example", cx))
            .child(own);
        let detail_x = theme::EDGE + GRID_WIDTH + 2.0 * theme::PANEL_PAD + theme::GAP;
        common::root(cx)
            .child(common::place(
                theme::EDGE,
                theme::EDGE,
                GlassPanel::<()>::new("icons", GRID_WIDTH, "Icons")
                    .max_height(room)
                    .body(body),
            ))
            .child(common::place(
                detail_x,
                theme::EDGE,
                GlassPanel::<()>::new("detail", 300.0, self.picked.name.clone())
                    .eyebrow("Selected")
                    .max_height(room)
                    .body(self.detail(cx)),
            ))
    }
}

fn main() {
    common::run(
        "gpui-glass: icons",
        [1040.0, 760.0],
        // the example's set is served beside the shared one
        Assets::new().with::<DemoIcon>(),
        |_| {},
        |_, _| IconsDemo {
            picked: Picked::of(Glyph::Orbit),
            shot: common::Shot::default(),
        },
    );
}
