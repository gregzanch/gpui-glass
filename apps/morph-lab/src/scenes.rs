//! The examples that fill the Morph Lab's window: a tile for each kind of
//! change, all in the style on show. The panels float over them and take
//! no room of theirs.

use gpui_glass::menu_bar;
use gpui_glass::prelude::*;
use gpui_glass::transition::{Droplet, Droplets, MorphFrame};
use gpui_glass::window_frame;
use gpui_kit::component::{Icon, Sizable};

use crate::lab::{Lab, Run};

/// The names of parts that turn into each other.
type Pair = (&'static [&'static str], &'static [&'static str]);

/// One kind of change: two views, and which parts of them belong together.
pub struct Scene {
    pub name: &'static str,
    morphs: &'static [Pair],
    /// Its first view, or its second.
    side: fn(&mut Lab, bool, &mut Context<Lab>) -> Div,
}

/// The changes that the clock runs, in the order of their tiles.
pub const SCENES: [Scene; 23] = [
    Scene {
        // the words of one tab turn into those of the next
        name: "Paragraph to paragraph",
        morphs: &[(&["rain"], &["sea"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(note("rain", RAIN, 1.0, cx)),
            true => page(lab, cx).child(note("sea", SEA, 1.0, cx)),
        },
    },
    Scene {
        // one part in both views, with other words in it
        name: "The same box, new words",
        morphs: &[],
        side: |lab, second, cx| {
            page(lab, cx).child(note("quote", if second { SEA } else { RAIN }, 1.0, cx))
        },
    },
    Scene {
        name: "Two notes into one",
        morphs: &[(&["left note", "right note"], &["note"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(
                row(cx)
                    .child(note("left note", "Two drops, side by side.", 0.5, cx))
                    .child(note("right note", "Each says half of it.", 0.5, cx)),
            ),
            true => page(lab, cx).child(note("note", RAIN, 1.0, cx)),
        },
    },
    Scene {
        name: "Button to article",
        morphs: &[(&["Read on"], &["article"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(chips(&["Read on"], cx)),
            true => page(lab, cx).child(note("article", SEA, 1.0, cx)),
        },
    },
    Scene {
        name: "Headline moves",
        morphs: &[(&["headline"], &["small headline"])],
        side: |lab, second, cx| {
            let line = |name, size: f32, cx: &App| {
                div()
                    .px(sizes(cx).space_l)
                    .py(sizes(cx).space_m)
                    .rounded(theme::scaled(14.0, cx))
                    .bg(pal(cx).chip)
                    .morph_box()
                    .text_size(theme::scaled(size, cx))
                    .text_color(pal(cx).ink)
                    .child(LiquidText::new("Liquid"))
                    .morph_part(name)
            };
            match second {
                false => page(lab, cx).child(row(cx).child(line("headline", 46.0, cx))),
                true => page(lab, cx).justify_start().child(div().flex().child(line(
                    "small headline",
                    20.0,
                    cx,
                ))),
            }
        },
    },
    Scene {
        name: "Two into one",
        morphs: &[(&["Copy", "Paste"], &["Send"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(chips(&["Copy", "Paste"], cx)),
            true => page(lab, cx)
                .child(row(cx).child(div().w(theme::scaled(130.0, cx)).child(primary("Send", cx)))),
        },
    },
    Scene {
        name: "Three into one",
        morphs: &[(&["Cut", "Copy", "Paste"], &["Share"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(chips(&["Cut", "Copy", "Paste"], cx)),
            true => page(lab, cx).child(primary("Share", cx)),
        },
    },
    Scene {
        name: "One into two",
        morphs: &[(&["Join a call"], &["Mute", "Leave"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(primary("Join a call", cx)),
            true => page(lab, cx).child(chips(&["Mute", "Leave"], cx)),
        },
    },
    Scene {
        name: "One into three",
        morphs: &[(&["more"], &["Photo", "File", "Place"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(row(cx).child(ball("more", Glyph::Plus, 46.0, true, cx))),
            true => page(lab, cx).child(chips(&["Photo", "File", "Place"], cx)),
        },
    },
    Scene {
        name: "Two into three",
        morphs: &[(&["Morning", "Evening"], &["One", "Two", "Three"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx)
                .child(card("Morning", 1, 62.0, cx))
                .child(card("Evening", 1, 62.0, cx)),
            true => page(lab, cx).child(chips(&["One", "Two", "Three"], cx)),
        },
    },
    Scene {
        name: "Burst",
        morphs: &[(&["burst"], &["1", "2", "3", "4", "5", "6"])],
        side: |lab, second, cx| {
            let dots = |names: [&'static str; 3], cx: &mut Context<Lab>| {
                let fill = pal(cx).blue;
                row(cx).children(names.map(|name| shape(name, [34.0, 34.0], 17.0, fill, cx)))
            };
            match second {
                false => page(lab, cx).child(row(cx).child(shape(
                    "burst",
                    [72.0, 72.0],
                    36.0,
                    pal(cx).blue,
                    cx,
                ))),
                true => page(lab, cx)
                    .child(dots(["1", "2", "3"], cx))
                    .child(dots(["4", "5", "6"], cx)),
            }
        },
    },
    Scene {
        name: "Button to card",
        morphs: &[(&["Details"], &["Everything there is to say"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(chips(&["Details"], cx)),
            true => page(lab, cx).child(card("Everything there is to say", 4, 136.0, cx)),
        },
    },
    Scene {
        name: "Icon to panel",
        morphs: &[(&["gear"], &["Settings"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(row(cx).justify_end().child(ball(
                "gear",
                Glyph::Gear,
                34.0,
                false,
                cx,
            ))),
            true => page(lab, cx)
                .child(card("Settings", 2, 96.0, cx))
                .child(chips(&["Reset", "Done"], cx)),
        },
    },
    Scene {
        name: "Icon to search field",
        morphs: &[(&["find"], &["field"])],
        side: |lab, second, cx| match second {
            false => {
                page(lab, cx).child(row(cx).child(ball("find", Glyph::Search, 36.0, false, cx)))
            }
            true => page(lab, cx).child(search_field(cx)),
        },
    },
    Scene {
        name: "Speed dial",
        morphs: &[(&["dial"], &["camera", "pen", "comment"])],
        side: |lab, second, cx| {
            let page = page(lab, cx).justify_end().items_end();
            match second {
                false => page.child(ball("dial", Glyph::Plus, 44.0, true, cx)),
                true => page
                    .child(ball("camera", Glyph::Camera, 40.0, false, cx))
                    .child(ball("pen", Glyph::Pen, 40.0, false, cx))
                    .child(ball("comment", Glyph::Comment, 40.0, false, cx)),
            }
        },
    },
    Scene {
        name: "Record to stop",
        morphs: &[(&["record"], &["stop"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(row(cx).child(shape(
                "record",
                [68.0, 68.0],
                34.0,
                pal(cx).danger,
                cx,
            ))),
            true => page(lab, cx).child(row(cx).child(shape(
                "stop",
                [42.0, 42.0],
                9.0,
                pal(cx).ink,
                cx,
            ))),
        },
    },
    Scene {
        name: "Pill to notice",
        morphs: &[(&["pill"], &["A message from Ada"])],
        side: |lab, second, cx| {
            let page = page(lab, cx).justify_start();
            match second {
                false => page.child(row(cx).child(shape(
                    "pill",
                    [84.0, 24.0],
                    12.0,
                    pal(cx).chip_hover,
                    cx,
                ))),
                // the buttons have no partner in the pill
                true => page
                    .child(card("A message from Ada", 2, 92.0, cx))
                    .child(chips(&["Reply", "Later"], cx)),
            }
        },
    },
    Scene {
        name: "Circles to rows",
        morphs: &[(&["a", "b", "c"], &["Ada", "Ben", "Cleo"])],
        side: |lab, second, cx| {
            let tints = [pal(cx).blue, accent(cx), pal(cx).live];
            match second {
                false => page(lab, cx).child(row(cx).children(["a", "b", "c"].map(|name| {
                    let tint = tints[usize::from(name.as_bytes()[0] - b'a')];
                    shape(name, [44.0, 44.0], 22.0, tint, cx)
                }))),
                true => page(lab, cx).children(["Ada", "Ben", "Cleo"].map(|name| line(name, cx))),
            }
        },
    },
    Scene {
        // the same names in both views: they move and do not fade
        name: "Change places",
        morphs: &[],
        side: |lab, second, cx| {
            let tiles = |names: [&'static str; 2], cx: &mut Context<Lab>| {
                row(cx).children(names.map(|name| letter(name, cx)))
            };
            match second {
                false => {
                    let all = ["A", "B", "C", "D"].map(|name| letter(name, cx));
                    page(lab, cx).child(row(cx).children(all))
                }
                true => page(lab, cx)
                    .child(tiles(["D", "B"], cx))
                    .child(tiles(["A", "C"], cx)),
            }
        },
    },
    Scene {
        // rows with no partner come and go the way the style says
        name: "Rows with no partner",
        morphs: &[],
        side: |lab, second, cx| {
            let names: &[&'static str] = match second {
                false => &["First", "Last"],
                true => &["First", "New", "Newer", "Last"],
            };
            page(lab, cx).children(names.iter().map(|name| line(name, cx)).collect::<Vec<_>>())
        },
    },
    Scene {
        name: "Button to progress",
        morphs: &[(&["Download"], &["progress"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(primary("Download", cx)),
            true => page(lab, cx).child(
                controls::progress_row("progress", "Downloading", 0.62).morph_part("progress"),
            ),
        },
    },
    Scene {
        name: "Slider to two",
        morphs: &[(&["Level"], &["Left", "Right"])],
        side: |lab, second, cx| match second {
            false => page(lab, cx).child(level("Level", lab.level, cx)),
            true => page(lab, cx)
                .child(level("Left", lab.left, cx))
                .child(level("Right", lab.right, cx)),
        },
    },
    Scene {
        name: "Mixed controls",
        morphs: &[
            (&["Cut", "Copy", "Paste"], &["Share"]),
            (&["Level"], &["Left", "Right"]),
        ],
        side: |lab, second, cx| match second {
            false => {
                let enabled = widgets::switch_row(
                    "on",
                    "Enabled",
                    lab.on,
                    cx.bind(|lab: &mut Lab, on| lab.on = on),
                    cx,
                );
                page(lab, cx)
                    .child(chips(&["Cut", "Copy", "Paste"], cx))
                    .child(level("Level", lab.level, cx))
                    .child(enabled.into_any_element().morph_part("on"))
            }
            true => page(lab, cx)
                .child(primary("Share", cx))
                .child(level("Left", lab.left, cx))
                .child(level("Right", lab.right, cx)),
        },
    },
];

/// The tiles after those of the clock: tabs that change by themselves, and
/// drops to drag.
const LIVE: usize = SCENES.len();
const BY_HAND: usize = LIVE + 1;
const LIVE_NAME: &str = "Tabs, live";
const BY_HAND_NAME: &str = "Drag the drops";

/// Whether a tile is called `name`.
#[cfg(test)]
pub fn is_tile(name: &str) -> bool {
    [LIVE_NAME, BY_HAND_NAME].contains(&name) || SCENES.iter().any(|s| s.name == name)
}
const TILES: usize = BY_HAND + 1;

/// The tile at place `i`. The two to press and drag start the last of four
/// rows of five, where the panels do not lie at first.
fn tile_at(i: usize) -> usize {
    const BEFORE: usize = 15;
    match i {
        BEFORE => BY_HAND,
        _ if i == BEFORE + 1 => LIVE,
        _ if i > BEFORE + 1 => i - 2,
        _ => i,
    }
}

/// The views of the live tile: its tabs, and what each one names.
const TABS: [(usize, &str); 3] = [(0, "Share"), (1, "Read"), (2, "Attach")];

/// The least a tile is, and the room in it and around it, in design points.
const TILE: [f32; 2] = [250.0, 196.0];
const PAD: f32 = 12.0;
const TITLE: f32 = 18.0;

/// A side of a scene: as tall as the stage of a tile, so that a change
/// keeps its middle.
fn page(lab: &Lab, cx: &App) -> Div {
    div()
        .h(px(lab.tall))
        .flex()
        .flex_col()
        .justify_center()
        .gap(sizes(cx).space_m)
}

fn row(cx: &App) -> Div {
    div().flex().justify_center().gap(sizes(cx).space_m)
}

fn chips(names: &[&'static str], cx: &mut Context<Lab>) -> Div {
    let chips: Vec<_> = names
        .iter()
        .map(|&name| widgets::chip_button(name, name, |_, _| {}, cx).morph_part(name))
        .collect();
    row(cx).children(chips)
}

fn primary(name: &'static str, cx: &App) -> impl IntoElement {
    widgets::primary_button(name, name, |_, _| {}, cx)
        .w_full()
        .morph_part(name)
}

/// A round button with an icon.
fn ball(
    name: &'static str,
    glyph: Glyph,
    diameter: f32,
    bright: bool,
    cx: &App,
) -> impl IntoElement {
    let look = match bright {
        true => ButtonLook::Selected,
        false => ButtonLook::Chip,
    };
    widgets::icon_button(name, glyph, diameter, look, |_, _| {}, cx).morph_part(name)
}

/// A plain shape, `size` and `radius` in design points.
fn shape(
    name: &'static str,
    [w, h]: [f32; 2],
    radius: f32,
    fill: Rgba,
    cx: &App,
) -> impl IntoElement {
    div()
        .flex_none()
        .w(theme::scaled(w, cx))
        .h(theme::scaled(h, cx))
        .rounded(theme::scaled(radius, cx))
        .bg(fill)
        .morph_box()
        .morph_part(name)
}

/// A square with its name in it.
fn letter(name: &'static str, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .size(theme::scaled(44.0, cx))
        .rounded(theme::scaled(12.0, cx))
        .bg(pal(cx).chip_hover)
        .morph_box()
        .flex()
        .items_center()
        .justify_center()
        .text_size(pt(theme::TEXT_TITLE, cx))
        .child(name)
        .morph_part(name)
}

/// A row of a list.
fn line(name: &'static str, cx: &App) -> impl IntoElement {
    div()
        .w_full()
        .h(theme::scaled(28.0, cx))
        .px(sizes(cx).space_l)
        .rounded(theme::scaled(8.0, cx))
        .bg(pal(cx).chip)
        .morph_box()
        .flex()
        .items_center()
        .text_size(pt(theme::TEXT_SMALL, cx))
        .text_color(pal(cx).ink_2)
        .child(name)
        .morph_part(name)
}

const RAIN: &str = "Rain on a window gathers slowly. Two drops lean toward each other, touch, \
                    and are one before you can say which was which.";
const SEA: &str = "Seen through water, a straight line is never quite straight. The page has \
                   not moved. Only the light has taken another way.";

/// A block of text in a box, `share` of its row wide.
fn note(name: &'static str, words: &'static str, share: f32, cx: &App) -> impl IntoElement {
    div()
        .w(relative(share))
        .p(sizes(cx).space_l)
        .rounded(theme::scaled(12.0, cx))
        .bg(pal(cx).chip)
        .morph_box()
        .text_size(pt(theme::TEXT_BODY, cx))
        .text_color(pal(cx).ink)
        .child(LiquidText::new(words))
        .morph_part(name)
}

fn search_field(cx: &App) -> impl IntoElement {
    div()
        .w_full()
        .h(theme::scaled(36.0, cx))
        .px(sizes(cx).space_l)
        .rounded(theme::scaled(18.0, cx))
        .bg(pal(cx).chip)
        .morph_box()
        .flex()
        .items_center()
        .gap(sizes(cx).space_m)
        .text_size(pt(theme::TEXT_BODY, cx))
        .text_color(pal(cx).muted)
        .child(
            Icon::from(Glyph::Search)
                .with_size(theme::scaled(15.0, cx))
                .text_color(pal(cx).icon),
        )
        .child("Search everything")
        .morph_part("field")
}

/// A card with a title over `lines` of make-believe text.
fn card(name: &'static str, lines: usize, height: f32, cx: &App) -> impl IntoElement {
    let p = pal(cx);
    div()
        .w_full()
        .h(theme::scaled(height, cx))
        .p(sizes(cx).space_l)
        .rounded(theme::scaled(12.0, cx))
        .bg(p.chip)
        .morph_box()
        .text_color(p.ink)
        .text_size(pt(theme::TEXT_BODY, cx))
        .flex()
        .flex_col()
        .gap(sizes(cx).space_m)
        .child(name)
        .children((0..lines).map(|i| {
            div()
                .h(theme::scaled(6.0, cx))
                .w(relative([0.9, 0.75, 0.82, 0.5][i % 4]))
                .rounded_full()
                .bg(theme::fade(p.ink, 0.14))
        }))
        .morph_part(name)
}

fn level(name: &'static str, value: f64, cx: &mut Context<Lab>) -> impl IntoElement {
    let spec = SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0)).strict();
    SliderRow::new(name, name, value, spec)
        .on_change(cx.bind_value(move |lab: &mut Lab, v| match name {
            "Level" => lab.level = v,
            "Left" => lab.left = v,
            _ => lab.right = v,
        }))
        .morph_part(name)
}

/// How many tiles each row has, for a window `width` points wide with
/// tiles at least `least` wide and `gap` apart: as many as fit, and as
/// evenly over the rows as can be.
fn rows(tiles: usize, width: f32, least: f32, gap: f32) -> Vec<usize> {
    let across = (((width + gap) / (least + gap)) as usize).clamp(1, tiles);
    let rows = tiles.div_ceil(across);
    (0..rows)
        .map(|i| tiles / rows + usize::from(i < tiles % rows))
        .collect()
}

/// A drop of the last tile, which is dragged by hand.
#[derive(Clone, Copy)]
pub struct Ball {
    at: [f32; 2],
    size: [f32; 2],
}

/// The last tile: its drops, and where it was drawn.
pub struct Board {
    balls: [Ball; 3],
    /// The ball that is dragged, and where it is held.
    held: Option<(usize, [f32; 2])>,
    /// Until one is dragged, the second goes to and fro: how far it is in
    /// that, in seconds.
    drift: Option<f32>,
    drawn: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
}

impl Board {
    pub fn new() -> Board {
        let ball = |x, y, w, h| Ball {
            at: [x, y],
            size: [w, h],
        };
        Board {
            balls: [
                ball(62.0, 52.0, 54.0, 54.0),
                ball(150.0, 52.0, 40.0, 40.0),
                ball(150.0, 114.0, 84.0, 30.0),
            ],
            held: None,
            drift: Some(0.0),
            drawn: Default::default(),
        }
    }

    pub fn advance(&mut self, step: f32) {
        if let Some(at) = &mut self.drift {
            *at = (*at + step) % 4.0;
            let way = (*at * std::f32::consts::TAU / 4.0).cos();
            self.balls[1].at[0] = 125.0 + 45.0 * way;
        }
    }

    /// `at` from the corner of the board.
    fn beside(&self, at: Point<Pixels>) -> [f32; 2] {
        let at = at - self.drawn.get().origin;
        [f32::from(at.x), f32::from(at.y)]
    }

    fn take(&mut self, at: Point<Pixels>) {
        let [x, y] = self.beside(at);
        self.held = self.balls.iter().enumerate().find_map(|(i, b)| {
            let [dx, dy] = [b.at[0] - x, b.at[1] - y];
            let inside = dx.abs() < b.size[0] * 0.5 && dy.abs() < b.size[1] * 0.5;
            inside.then_some((i, [dx, dy]))
        });
        if self.held.is_some() {
            self.drift = None;
        }
    }

    /// Move the ball that is held. False if there is none.
    fn drag(&mut self, at: Point<Pixels>) -> bool {
        let Some((i, [dx, dy])) = self.held else {
            return false;
        };
        let [x, y] = self.beside(at);
        let room = self.drawn.get().size;
        self.balls[i].at = [
            (x + dx).clamp(0.0, f32::from(room.width).max(0.0)),
            (y + dy).clamp(0.0, f32::from(room.height).max(0.0)),
        ];
        true
    }
}

impl Lab {
    /// Every tile, over the whole window. More than fit are scrolled.
    pub fn tiles(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let view = window_frame::content(window, cx).size;
        let scale = theme::tokens(cx).text_scale;
        let [least_w, least_h] = TILE.map(|side| side * scale);
        let (edge, gap) = (theme::EDGE, theme::GAP);
        // the menus are in the window where the system does not draw them
        let bar = menu_bar::height(cx);
        let room =
            [view.width, view.height - px(bar)].map(|side| (f32::from(side) - 2.0 * edge).max(1.0));
        let rows = rows(TILES, room[0], least_w, gap);
        let count = rows.len() as f32;
        let height = ((room[1] - gap * (count - 1.0)) / count).max(least_h);
        // what is left under the name, inside the tile's edge
        self.tall = height - (2.0 * PAD + TITLE) * scale - 2.0;

        let mut next = 0;
        let rows = rows
            .into_iter()
            .map(|across| {
                let tiles: Vec<_> = (next..next + across)
                    .map(|i| self.tile(tile_at(i), cx))
                    .collect();
                next += across;
                div().h(px(height)).flex().gap(px(gap)).children(tiles)
            })
            .collect::<Vec<_>>();
        div()
            .id("tiles")
            .absolute()
            .inset_0()
            .top(px(bar))
            .overflow_y_scroll()
            .child(
                div()
                    .p(px(edge))
                    .flex()
                    .flex_col()
                    .gap(px(gap))
                    .children(rows),
            )
            .into_any_element()
    }

    fn tile(&mut self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let (name, stage) = match i {
            LIVE => (LIVE_NAME, self.live_tabs(cx)),
            BY_HAND => (BY_HAND_NAME, self.by_hand(cx)),
            _ => (SCENES[i].name, self.change(i, cx)),
        };
        let pad = theme::scaled(PAD, cx);
        frosted_glass(theme::R_CARD, cx)
            // a shadow each would lie on the tiles beside it
            .shadow(Vec::new())
            .id(name)
            .debug_selector(move || format!("tile:{name}"))
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .p(pad)
            .flex()
            .flex_col()
            .child(
                div()
                    .relative()
                    .h(theme::scaled(TITLE, cx))
                    .flex_none()
                    // readable over the brightest of the backdrop
                    .child(widgets::caption(name, cx).text_color(pal(cx).ink_2)),
            )
            .child(div().relative().w_full().child(stage))
            .into_any_element()
    }

    /// The change of a scene, as far as its run is.
    fn change(&mut self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let Run { t, from_second, .. } = self.runs[i];
        let scene = &SCENES[i];
        let transition = ViewTransition::new("stage", !from_second);
        scene
            .morphs
            .iter()
            .fold(transition, |t, (from, to)| {
                t.morph(from.iter().copied(), to.iter().copied())
            })
            .morph_style(self.tuned().style)
            .progress(from_second, t)
            .show_outlines(self.outlines)
            .on_frame(self.hear(i, cx))
            .view(cx.processor(move |lab, second: bool, _, cx| (scene.side)(lab, second, cx)))
            .into_any_element()
    }

    /// Tabs as they are in an app, where a change may cut another short.
    fn live_tabs(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut style = self.tuned().style;
        style.seconds /= self.speed as f32;
        let tabs = Segmented::new("tab", self.live, &TABS)
            .compact()
            .on_change(cx.bind(|lab: &mut Self, tab| lab.show_tab(tab)));
        let view = ViewTransition::new("live", self.live)
            .morph(["Share"], ["Everything there is to say"])
            .morph(["Everything there is to say"], ["Photo", "File", "Place"])
            .morph(["Share"], ["Photo", "File", "Place"])
            .morph_style(style)
            .show_outlines(self.outlines)
            .on_frame(self.hear(LIVE, cx))
            .view(cx.processor(|lab, tab, _, cx| {
                // the tabs are above it
                let page =
                    page(lab, cx).h(px((lab.tall - 38.0 * theme::tokens(cx).text_scale).max(0.0)));
                match tab {
                    0 => page.child(primary("Share", cx)),
                    1 => page.child(card("Everything there is to say", 2, 100.0, cx)),
                    _ => page.child(chips(&["Photo", "File", "Place"], cx)),
                }
            }));
        div().child(tabs).child(view).into_any_element()
    }

    /// Drops to push around with the pointer.
    fn by_hand(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let fill = theme::fade(pal(cx).blue, 0.85);
        let drops = self.board.balls.map(|ball| Droplet {
            bounds: Bounds::centered_at(
                point(px(ball.at[0]), px(ball.at[1])),
                size(px(ball.size[0]), px(ball.size[1])),
            ),
            radius: 99.0,
            fill,
        });
        let drawn = self.board.drawn.clone();
        div()
            .id("board")
            .relative()
            .h(px(self.tall))
            .w_full()
            .cursor_pointer()
            .child(
                canvas(move |bounds, _, _| drawn.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(Droplets::new("balls", drops).style(self.tuned().style))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|lab, e: &MouseDownEvent, _, cx| {
                    lab.board.take(e.position);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|lab, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button != Some(MouseButton::Left) {
                    lab.board.held = None;
                }
                if lab.board.drag(e.position) {
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|lab, _: &MouseUpEvent, _, cx| {
                    lab.board.held = None;
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    /// Note what a frame of tile `i` took.
    fn hear(&self, i: usize, cx: &Context<Self>) -> impl FnOnce(MorphFrame, &mut Window, &mut App) {
        let (heard, lab) = (self.heard.clone(), cx.entity_id());
        move |frame, _, cx| {
            let before = std::mem::replace(&mut heard.borrow_mut()[i], frame);
            if (before.shapes, before.points) != (frame.shapes, frame.points) {
                // the words about it were written before it was drawn
                cx.defer(move |cx| cx.notify(lab));
            }
        }
    }
}

/// What the tiles drew in the last frame, one place each.
pub const HEARD: [MorphFrame; LIVE + 1] = [MorphFrame {
    progress: 0.0,
    shapes: 0,
    points: 0,
    took: std::time::Duration::ZERO,
}; LIVE + 1];

/// How many tabs the live tile goes through.
pub const TAB_COUNT: usize = TABS.len();

#[cfg(test)]
mod tests {
    use super::{rows, tile_at, TILES};

    #[test]
    fn every_tile_has_one_place() {
        let mut tiles: Vec<usize> = (0..TILES).map(tile_at).collect();
        tiles.sort();
        assert!(tiles.into_iter().eq(0..TILES));
    }

    #[test]
    fn tiles_are_spread_evenly_over_the_rows() {
        assert_eq!(rows(20, 1372.0, 250.0, 10.0), [5, 5, 5, 5]);
        assert_eq!(rows(20, 1600.0, 250.0, 10.0), [5, 5, 5, 5]);
        assert_eq!(rows(20, 1900.0, 250.0, 10.0), [7, 7, 6]);
        // narrower than a tile, and wider than all of them
        assert_eq!(rows(3, 100.0, 250.0, 10.0), [1, 1, 1]);
        assert_eq!(rows(3, 9000.0, 250.0, 10.0), [3]);
    }
}
