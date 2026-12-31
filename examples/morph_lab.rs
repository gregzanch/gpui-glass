//! A bench for morphs: ten changes to try them on, a slider for every
//! number of a `MorphStyle`, and a clock that plays, loops, runs slowly or
//! is held by hand. What you land on is copied as Rust code, and is still
//! there the next time.
//!
//! - **Preset** starts from a style that comes with the bench or one you
//!   saved, **Randomize** from numbers thrown at random.
//! - **Save** keeps the style on show under a name, as a file in
//!   `~/.config/gpui-glass/morph-lab/presets`.
//! - **Style A and B** are two sets of numbers to compare. The sliders
//!   change the one on show.
//! - **More examples** opens a second window with nine of the scenes, all
//!   looping in the style on show.
//! - **By hand** has drops to drag together and apart. **Live tabs** runs
//!   as it would in an app: press another tab in the middle of a change.
//!
//! ```sh
//! cargo run --release --example morph_lab
//! ```
//!
//! `MORPH_LAB` sets the bench up at the start, for a picture of one moment
//! (`scene` counts from 0, `at` is how far the change has come):
//!
//! ```text
//! MORPH_LAB="scene=2 preset=syrup at=0.45 back=1 outlines=1 speed=0.2"
//! ```

#[path = "common/mod.rs"]
mod common;
#[path = "morph_lab/presets.rs"]
mod presets;
#[path = "morph_lab/wall.rs"]
mod wall;

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_glass::help::{Help, HelpExt};
use gpui_glass::icons::Glyph;
use gpui_glass::prelude::*;
use gpui_glass::transition::{Droplet, Droplets, MorphFrame};
use gpui_glass::widgets::ButtonLook;
use gpui_kit::component::input::Enter;

use presets::{
    Knob, Shelf, Tuned, ALONES, ALONE_HELP, DROP, DROPS_HELP, EASES, EASE_HELP, SETTLE, TIMING,
};

/// The width of what the changes are shown in.
const STAGE: f32 = 380.0;
/// The least height of a side of a scene.
const TALL: f32 = 230.0;
/// How long a loop rests at each end, in seconds.
const REST_S: f32 = 0.6;

const SCENES: [&str; 11] = [
    "Two into one",
    "Three into one",
    "One into two",
    "One into three",
    "Two into three",
    "Button to card",
    "Icon to panel",
    "Slider to two",
    "Mixed controls",
    "By hand",
    "Live tabs",
];
const BY_HAND: usize = 9;
const LIVE: usize = 10;

/// The help of what the clock's panel sets.
const fn clock_help(label: &'static str, text: &'static str) -> Help {
    Help {
        label,
        text,
        page: "view-transitions.html#the-morph-lab",
    }
}

const PROGRESS_HELP: Help = clock_help(
    "Progress",
    "How far the change has come. Drag it to stop the clock and hold the change there.",
);
const SPEED_HELP: Help = clock_help(
    "Speed",
    "How fast the clock runs here. It is not part of the style.",
);
const OUTLINES_HELP: Help = clock_help(
    "Show the outlines",
    "Mark the points each outline is made of: one color for a shape on its own, another \
     where shapes have run together.",
);
const LOOP_HELP: Help = clock_help(
    "Loop",
    "Rest a moment at the end, then go back the other way, over and over.",
);

/// A switch that shows `help` when the pointer rests on its row.
fn helped_switch(
    id: &'static str,
    help: Help,
    on: bool,
    on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("{id}-help")))
        .help(help)
        .child(widgets::switch_row(id, help.label, on, on_change, cx))
}

fn with_alpha(color: Rgba, a: f32) -> Rgba {
    Rgba { a, ..color }
}

/// The bench's folder for settings, if there is one.
fn settings_folder() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
    let dir = var("XDG_CONFIG_HOME")
        .or_else(|| var("APPDATA"))
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(var("HOME")?).join(".config")))?;
    Some(dir.join("gpui-glass"))
}

/// The file in the folder for settings that keeps the two styles from one
/// run to the next.
const KEPT: &str = "morph-lab.txt";

/// The two styles of the last run, or `classic` beside `rain`.
fn load(folder: Option<&Path>, shelf: &Shelf) -> [Tuned; 2] {
    let text = folder.and_then(|f| std::fs::read_to_string(f.join(KEPT)).ok());
    let text = text.unwrap_or_default();
    let mut lines = text.lines().map(Tuned::from_line);
    ["rain", "classic"].map(|name| {
        let kept = lines.next().flatten();
        let mut tuned = kept
            .unwrap_or_else(|| Tuned::from_line(name).expect("the crate has a style of that name"));
        // a preset whose file is gone is not one to go back to
        tuned.from = shelf.plain(&tuned).from;
        tuned
    })
}

/// The time since `last`, in seconds, which becomes now. A long gap, as
/// when the window was covered, counts as a short one.
fn since(last: &mut Option<Instant>) -> f32 {
    let now = Instant::now();
    last.replace(now).map_or(0.0, |last| {
        now.saturating_duration_since(last).as_secs_f32().min(0.1)
    })
}

/// How far the change of a scene has come, and which way it goes.
#[derive(Clone, Copy, Default)]
struct Run {
    /// How far it has come, 0 to 1, and which side it is from.
    t: f32,
    from_second: bool,
    /// Whether it runs against its time.
    backward: bool,
    /// How long it has rested at an end.
    rested: f32,
}

impl Run {
    /// Where it stops.
    fn end(&self) -> f32 {
        if self.backward {
            0.0
        } else {
            1.0
        }
    }

    /// Go on by `step` seconds of a change that takes `seconds`, and back
    /// again after a rest if it is `looping`. False once it has ended.
    fn advance(&mut self, step: f32, seconds: f32, looping: bool) -> bool {
        if self.t != self.end() {
            let way = if self.backward { -1.0 } else { 1.0 };
            self.t = (self.t + way * step / seconds.max(0.01)).clamp(0.0, 1.0);
            self.rested = 0.0;
        } else if looping {
            self.rested += step;
            if self.rested > REST_S {
                self.set_off();
            }
        } else {
            return false;
        }
        true
    }

    /// Start the change that goes on from where this one ended.
    fn set_off(&mut self) {
        let from_second = self.from_second != (!self.backward && self.t >= 1.0);
        *self = Run {
            from_second,
            ..Run::default()
        };
    }
}

/// A drop that is dragged by hand.
#[derive(Clone, Copy)]
struct Ball {
    at: [f32; 2],
    size: [f32; 2],
}

struct Lab {
    picture: Arc<RenderImage>,
    scene: usize,
    /// Where the styles are kept.
    folder: Option<PathBuf>,
    shelf: Shelf,
    styles: [Tuned; 2],
    /// What is typed as the name to save the style under.
    name: String,
    /// Which of the two is on show.
    slot: usize,
    run: Run,
    playing: bool,
    looping: bool,
    speed: f64,
    outlines: bool,
    /// When the last frame was.
    last: Option<Instant>,
    heard: Rc<Cell<MorphFrame>>,
    /// The longest a frame of this run took.
    worst: Duration,
    balls: [Ball; 3],
    /// The ball that is dragged, and where it is held.
    held: Option<(usize, [f32; 2])>,
    board: Rc<Cell<Point<Pixels>>>,
    live: usize,
    level: f64,
    left: f64,
    right: f64,
    on: bool,
    said: SharedString,
    /// The window of looping examples, if it was opened, and its opening.
    wall: Option<AnyWindowHandle>,
    opening: Option<Task<()>>,
    shot: common::Shot,
}

impl Lab {
    /// The bench, with its styles and presets in `folder`. Without one
    /// nothing is kept.
    fn new(picture: Arc<RenderImage>, folder: Option<PathBuf>) -> Lab {
        let presets = folder.as_ref().map(|f| f.join("morph-lab").join("presets"));
        let (shelf, bad) = Shelf::open(presets);
        let said = match bad.is_empty() {
            true => SharedString::default(),
            false => format!("Not a preset: {}.", bad.join(", ")).into(),
        };
        let mut lab = Lab {
            picture,
            scene: 0,
            styles: load(folder.as_deref(), &shelf),
            folder,
            shelf,
            name: String::new(),
            slot: 0,
            run: Run::default(),
            playing: true,
            looping: true,
            speed: 1.0,
            outlines: false,
            last: None,
            heard: Rc::default(),
            worst: Duration::ZERO,
            balls: [
                Ball {
                    at: [90.0, 120.0],
                    size: [76.0, 76.0],
                },
                Ball {
                    at: [200.0, 120.0],
                    size: [56.0, 56.0],
                },
                Ball {
                    at: [270.0, 240.0],
                    size: [120.0, 40.0],
                },
            ],
            held: None,
            board: Rc::default(),
            live: 0,
            level: 0.6,
            left: 0.35,
            right: 0.75,
            on: true,
            said,
            wall: None,
            opening: None,
            shot: common::Shot::default(),
        };
        lab.set_up(&std::env::var("MORPH_LAB").unwrap_or_default());
        lab.name_it();
        lab
    }

    fn set_up(&mut self, line: &str) {
        for (name, value) in line.split_whitespace().filter_map(|w| w.split_once('=')) {
            match name {
                "scene" => {
                    let scene = value.parse().unwrap_or(0);
                    self.scene = std::cmp::min(scene, SCENES.len() - 1);
                }
                "preset" => {
                    let found = self.shelf.position(value);
                    if let Some(preset) = found.and_then(|i| self.shelf.at(i)) {
                        self.styles[self.slot] = preset.clone();
                    }
                }
                "at" => {
                    self.run.t = value.parse().unwrap_or(0.0);
                    self.playing = false;
                }
                "speed" => self.speed = value.parse::<f64>().unwrap_or(1.0).clamp(0.05, 2.0),
                "back" => self.run.from_second = value == "1",
                "outlines" => self.outlines = value == "1",
                _ => {}
            }
        }
    }

    fn tuned(&mut self) -> &mut Tuned {
        &mut self.styles[self.slot]
    }

    /// Put a style in place of the one on show.
    fn take(&mut self, tuned: Tuned) {
        *self.tuned() = tuned;
        self.said = SharedString::default();
        self.name_it();
        self.keep();
    }

    /// Offer the name of the saved preset on show, to save over it.
    fn name_it(&mut self) {
        let from = self.tuned().from.clone();
        self.name = if self.shelf.is_saved(&from) {
            from
        } else {
            String::new()
        };
    }

    /// Save the style on show as a preset, under the name typed.
    fn save(&mut self) {
        let tuned = self.tuned().clone();
        match self.shelf.save(&self.name, &tuned) {
            Ok(preset) => {
                let said = format!("Saved {}.", preset.from);
                self.take(preset);
                // `take` may have words of its own, if it could not keep it
                if self.said.is_empty() {
                    self.said = said.into();
                }
            }
            Err(why) => self.said = why.into(),
        }
    }

    /// Write both styles down. The bench works as well without them, so a
    /// failure is only said.
    fn keep(&mut self) {
        let Some(folder) = &self.folder else {
            return;
        };
        let text = format!("{}\n{}\n", self.styles[0].line(), self.styles[1].line());
        if let Err(e) = presets::write_whole(&folder.join(KEPT), &text) {
            self.said = format!("Could not save the styles: {e}").into();
        }
    }

    /// Let the clock run for this frame.
    fn tick(&mut self, window: &mut Window) {
        let step = since(&mut self.last) * self.speed as f32;
        if !self.playing || self.scene >= BY_HAND {
            self.last = None;
            return;
        }
        window.request_animation_frame();
        let seconds = self.tuned().style.seconds;
        self.playing = self.run.advance(step, seconds, self.looping);
        if self.run.t == 0.0 && !self.run.backward {
            // it has just set off again
            self.worst = Duration::ZERO;
        }
    }

    /// Open the window of looping examples, or bring it to the front.
    fn show_wall(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.opening.is_some() {
            return;
        }
        let shown = self.wall.is_some_and(|wall| {
            wall.update(cx, |_, window, _| window.activate_window())
                .is_ok()
        });
        if shown {
            return;
        }
        let opened = wall::open(cx.entity(), window, cx);
        self.opening = Some(cx.spawn(async move |this, cx| {
            let opened = opened.await;
            // an error here is a Lab that is gone, with nobody to tell
            let _ = this.update(cx, |this, cx| {
                this.opening = None;
                match opened {
                    Ok((wall, _)) => this.wall = Some(wall),
                    Err(e) => this.said = format!("Could not open the examples: {e}").into(),
                }
                cx.notify();
            });
        }));
    }

    /// One of the two sides of `scene`, at least `tall` points high.
    fn side(&mut self, scene: usize, tall: f32, second: bool, cx: &mut Context<Self>) -> Div {
        let (gap, ink) = (sizes(cx).space_l, pal(cx).ink);
        let page = div()
            .flex()
            .flex_col()
            .gap(gap)
            .min_h(px(tall))
            .justify_center();
        let row = || div().flex().justify_center().gap(gap);
        let chips = |names: &[&'static str], cx: &mut Context<Self>| {
            let chip = |&name: &&'static str| {
                let press = cx.press(move |this: &mut Self| this.said = format!("{name}.").into());
                widgets::chip_button(name, name, press, cx).morph_part(name)
            };
            row().children(names.iter().map(chip).collect::<Vec<_>>())
        };
        let wide = |name: &'static str, cx: &mut Context<Self>| {
            let press = cx.press(move |this: &mut Self| this.said = format!("{name}.").into());
            widgets::primary_button(name, name, press, cx)
                .w_full()
                .morph_part(name)
        };
        let card = |name: &'static str, lines: usize, h: f32, cx: &App| {
            let p = pal(cx);
            div()
                .w_full()
                .h(px(h))
                .p(sizes(cx).space_l)
                .rounded(px(14.0))
                .bg(p.chip)
                .morph_box()
                .text_color(ink)
                .flex()
                .flex_col()
                .gap(sizes(cx).space_m)
                .child(name)
                .children((0..lines).map(|i| {
                    let w = [0.9, 0.75, 0.82, 0.5][i % 4];
                    div()
                        .h(px(7.0))
                        .w(relative(w))
                        .rounded_full()
                        .bg(with_alpha(p.ink, 0.14))
                }))
                .morph_part(name)
        };
        let level = |name: &'static str, value: f64, cx: &mut Context<Self>| {
            let spec = SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0)).strict();
            SliderRow::new(name, name, value, spec)
                .on_change(cx.bind_value(move |this, v| match name {
                    "Level" => this.level = v,
                    "Left" => this.left = v,
                    _ => this.right = v,
                }))
                .morph_part(name)
        };
        match (scene, second) {
            (0, false) => page.child(chips(&["Copy", "Paste"], cx)),
            (0, true) => page.child(row().child(div().w(px(130.0)).child(wide("Send", cx)))),
            (1, false) => page.child(chips(&["Copy", "Paste", "Clear"], cx)),
            (1, true) => page.child(wide("Share", cx)),
            (2, false) => page.child(wide("Join a call", cx)),
            (2, true) => page.child(chips(&["Mute", "Leave"], cx)),
            (3, false) => page.child(
                row().child(
                    widgets::icon_button(
                        "more",
                        Glyph::Plus,
                        44.0,
                        ButtonLook::Selected,
                        |_, _| {},
                        cx,
                    )
                    .morph_part("more"),
                ),
            ),
            (3, true) => page.child(chips(&["Photo", "File", "Place"], cx)),
            (4, false) => page
                .child(card("Morning", 2, 92.0, cx))
                .child(card("Evening", 2, 92.0, cx)),
            (4, true) => page.child(chips(&["One", "Two", "Three"], cx)),
            (5, false) => page.child(chips(&["Details"], cx)),
            (5, true) => page.child(card("Everything there is to say", 4, 190.0, cx)),
            (6, false) => page.child(
                row().justify_end().child(
                    widgets::icon_button(
                        "gear",
                        Glyph::Gear,
                        34.0,
                        ButtonLook::Chip,
                        |_, _| {},
                        cx,
                    )
                    .morph_part("gear"),
                ),
            ),
            (6, true) => page
                .child(card("Settings", 3, 130.0, cx))
                .child(chips(&["Reset", "Done"], cx)),
            (7, false) => page.child(level("Level", self.level, cx)),
            (7, true) => page
                .child(level("Left", self.left, cx))
                .child(level("Right", self.right, cx)),
            (_, false) => page
                .child(chips(&["Copy", "Paste", "Clear"], cx))
                .child(level("Level", self.level, cx))
                .child(
                    widgets::switch_row(
                        "on",
                        "Enabled",
                        self.on,
                        cx.bind(|this: &mut Self, on| this.on = on),
                        cx,
                    )
                    .into_any_element()
                    .morph_part("on"),
                ),
            (_, true) => page
                .child(wide("Share", cx))
                .child(level("Left", self.left, cx))
                .child(level("Right", self.right, cx))
                .child(chips(&["More"], cx)),
        }
    }

    /// Which parts become which, over all the scenes.
    fn pairs(transition: ViewTransition<usize>, scene: usize) -> ViewTransition<usize> {
        let t = transition;
        match scene {
            0 => t.morph(["Copy", "Paste"], ["Send"]),
            1 => t.morph(["Copy", "Paste", "Clear"], ["Share"]),
            2 => t.morph(["Join a call"], ["Mute", "Leave"]),
            3 => t.morph(["more"], ["Photo", "File", "Place"]),
            4 => t.morph(["Morning", "Evening"], ["One", "Two", "Three"]),
            5 => t.morph(["Details"], ["Everything there is to say"]),
            6 => t.morph(["gear"], ["Settings"]),
            7 => t.morph(["Level"], ["Left", "Right"]),
            _ => t
                .morph(["Copy", "Paste", "Clear"], ["Share"])
                .morph(["Level"], ["Left", "Right"]),
        }
    }

    /// The three views of the live scene.
    fn live_view(&mut self, tab: usize, cx: &mut Context<Self>) -> Div {
        self.side([1, 5, 3][tab.min(2)], TALL, true, cx)
    }

    /// The change of `scene` in the style on show, as far as `run` is.
    fn change(
        &mut self,
        scene: usize,
        run: Run,
        tall: f32,
        cx: &mut Context<Self>,
    ) -> ViewTransition<usize> {
        let sides = [0, 1].map(|side| side + scene * 2);
        let from = sides[usize::from(run.from_second)];
        let to = sides[usize::from(!run.from_second)];
        Self::pairs(ViewTransition::new("stage", to), scene)
            .morph_style(self.tuned().style)
            .progress(from, run.t)
            .show_outlines(self.outlines)
            .view(cx.processor(move |this, side: usize, _, cx| {
                this.side(side / 2, tall, side % 2 == 1, cx)
            }))
    }

    fn stage(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut style = self.tuned().style;
        if self.scene == BY_HAND {
            return self.by_hand(cx).into_any_element();
        }
        let heard = self.heard.clone();
        let lab = cx.entity_id();
        let on_frame = move |frame: MorphFrame, _: &mut Window, cx: &mut App| {
            let before = heard.get();
            // a frame that stands still took nothing: keep what it took
            let took = if frame.took.is_zero() {
                before.took
            } else {
                frame.took
            };
            heard.set(MorphFrame { took, ..frame });
            if (before.shapes, before.points) != (frame.shapes, frame.points) {
                // the words below are written before the stage is drawn
                cx.defer(move |cx| cx.notify(lab));
            }
        };
        if self.scene == LIVE {
            style.seconds /= self.speed as f32;
            return ViewTransition::new("live", self.live)
                .morph(["Share"], ["Everything there is to say"])
                .morph(["Everything there is to say"], ["Photo", "File", "Place"])
                .morph(["Share"], ["Photo", "File", "Place"])
                .morph_style(style)
                .show_outlines(self.outlines)
                .on_frame(on_frame)
                .view(cx.processor(|this, tab, _, cx| this.live_view(tab, cx)))
                .into_any_element();
        }
        self.change(self.scene, self.run, TALL, cx)
            .on_frame(on_frame)
            .into_any_element()
    }

    /// Drops to push around with the pointer.
    fn by_hand(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let color = pal(cx).blue;
        let drops = self.balls.map(|ball| Droplet {
            bounds: Bounds::centered_at(
                point(px(ball.at[0]), px(ball.at[1])),
                size(px(ball.size[0]), px(ball.size[1])),
            ),
            radius: 99.0,
            fill: with_alpha(color, 0.85),
        });
        let board = self.board.clone();
        let beside = |this: &Self, at: Point<Pixels>| {
            let at = at - this.board.get();
            [f32::from(at.x), f32::from(at.y)]
        };
        div()
            .id("board")
            .relative()
            .h(px(320.0))
            .w_full()
            .cursor_pointer()
            .child(
                canvas(
                    move |bounds, _, _| board.set(bounds.origin),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(Droplets::new("balls", drops).style(self.tuned().style))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    let [x, y] = beside(this, e.position);
                    this.held = this.balls.iter().enumerate().find_map(|(i, b)| {
                        let [dx, dy] = [b.at[0] - x, b.at[1] - y];
                        let inside = dx.abs() < b.size[0] * 0.5 && dy.abs() < b.size[1] * 0.5;
                        inside.then_some((i, [dx, dy]))
                    });
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button != Some(MouseButton::Left) {
                    this.held = None;
                }
                if let Some((i, [dx, dy])) = this.held {
                    let [x, y] = beside(this, e.position);
                    this.balls[i].at = [(x + dx).clamp(0.0, STAGE), (y + dy).clamp(0.0, 320.0)];
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.held = None;
                    cx.notify();
                }),
            )
    }

    fn slider(&mut self, knob: &'static Knob, cx: &mut Context<Self>) -> impl IntoElement {
        let tuned = self.tuned().clone();
        let plain = self.shelf.plain(&tuned);
        let [lo, hi] = knob.range;
        let shown = knob.shown;
        let spec = SliderSpec::new(lo, hi, move |v| shown.text(v))
            .strict()
            .with_default(f64::from(knob.read(&plain.style)));
        SliderRow::new(
            knob.name,
            knob.help.label,
            f64::from(knob.read(&tuned.style)),
            spec,
        )
        .on_change(cx.bind_value(move |this: &mut Self, v| {
            *(knob.field)(&mut this.tuned().style) = v as f32;
        }))
        .on_change_end(cx.bind_value(|this: &mut Self, _| this.keep()))
        .help(knob.help)
    }

    fn knobs(&mut self, knobs: &'static [Knob], cx: &mut Context<Self>) -> Div {
        let rows: Vec<AnyElement> = knobs
            .iter()
            .map(|knob| self.slider(knob, cx).into_any_element())
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(sizes(cx).space_s)
            .children(rows)
    }

    /// The clock's buttons and what a frame took.
    fn clock(&mut self, cx: &mut Context<Self>) -> Div {
        let gap = sizes(cx).space_m;
        let timed = self.scene < BY_HAND;
        let play = if self.playing { "Pause" } else { "Play" };
        let buttons = div()
            .flex()
            .gap(gap)
            .child(widgets::chip_button(
                "play",
                play,
                cx.press(|this: &mut Self| {
                    this.playing = !this.playing;
                    if this.playing && this.run.t == this.run.end() {
                        this.run.set_off();
                    }
                }),
                cx,
            ))
            .child(widgets::chip_button(
                "reverse",
                "Reverse",
                cx.press(|this: &mut Self| {
                    this.run.backward = !this.run.backward;
                    this.run.rested = 0.0;
                    this.playing = true;
                }),
                cx,
            ))
            .child(widgets::chip_button(
                "swap",
                "Other way",
                cx.press(|this: &mut Self| {
                    this.run = Run {
                        from_second: !this.run.from_second,
                        ..Run::default()
                    };
                    this.worst = Duration::ZERO;
                }),
                cx,
            ));
        let frame = self.heard.get();
        if self.run.t > 0.0 && self.run.t < 1.0 || self.scene == LIVE {
            self.worst = self.worst.max(frame.took);
        }
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        let mut out = div().flex().flex_col().gap(gap);
        if timed {
            out = out.child(buttons).child(
                SliderRow::new(
                    "at",
                    PROGRESS_HELP.label,
                    f64::from(self.run.t),
                    SliderSpec::new(0.0, 1.0, |v| format!("{:.1}%", v * 100.0)).strict(),
                )
                .on_change(cx.bind_value(|this: &mut Self, v| {
                    this.playing = false;
                    this.run.t = v as f32;
                }))
                .help(PROGRESS_HELP),
            );
        }
        if self.scene != BY_HAND {
            out = out
                .child(
                    SliderRow::new(
                        "speed",
                        SPEED_HELP.label,
                        self.speed,
                        SliderSpec::new(0.05, 2.0, |v| format!("{v:.2}x"))
                            .strict()
                            .with_default(1.0),
                    )
                    .on_change(cx.bind_value(|this: &mut Self, v| this.speed = v))
                    .help(SPEED_HELP),
                )
                .child(helped_switch(
                    "outlines",
                    OUTLINES_HELP,
                    self.outlines,
                    cx.bind(|this: &mut Self, on| this.outlines = on),
                    cx,
                ));
        }
        if timed {
            out = out.child(helped_switch(
                "loop",
                LOOP_HELP,
                self.looping,
                cx.bind(|this: &mut Self, on| this.looping = on),
                cx,
            ));
        }
        let words = match self.scene {
            BY_HAND => "Drag the drops together and apart.".to_string(),
            _ => format!(
                "Shapes: {}. Points: {}. Outlines {:.2} ms, {:.2} at worst.",
                frame.shapes,
                frame.points,
                ms(frame.took),
                ms(self.worst),
            ),
        };
        out.child(widgets::caption(words, cx))
    }

    /// The styles: which of the two, from which preset, and out as code.
    fn chooser(&mut self, cx: &mut Context<Self>) -> Div {
        let gap = sizes(cx).space_m;
        let tuned = self.tuned().clone();
        let presets = self.shelf.names();
        let picked = self.shelf.position(&tuned.from).unwrap_or(0);
        let words = match self.shelf.changed(&tuned) {
            0 => format!("As {} comes.", tuned.from),
            1 => format!("1 change from {}.", tuned.from),
            n => format!("{n} changes from {}.", tuned.from),
        };
        // the button says when a preset is about to be written over
        let save = if self.shelf.is_saved(&presets::tidy_name(&self.name)) {
            "Replace"
        } else {
            "Save"
        };
        div()
            .flex()
            .flex_col()
            .gap(gap)
            .child(
                Segmented::new("slot", self.slot, &[(0, "Style A"), (1, "Style B")]).on_change(
                    cx.bind(|this: &mut Self, slot| {
                        this.slot = slot;
                        this.said = SharedString::default();
                        this.name_it();
                    }),
                ),
            )
            .child(widgets::choice_row(
                "preset",
                "Preset",
                picked,
                &presets,
                cx.bind(|this: &mut Self, i| {
                    if let Some(preset) = this.shelf.at(i).cloned() {
                        this.take(preset);
                    }
                }),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .gap(gap)
                    .child(widgets::primary_button(
                        "code",
                        "Copy as Rust",
                        cx.bind_with(|this: &mut Self, (), _, cx| {
                            let code = this.tuned().code();
                            cx.write_to_clipboard(ClipboardItem::new_string(code));
                            this.said = "Copied.".into();
                        })
                        .pressed(),
                        cx,
                    ))
                    .child(widgets::chip_button(
                        "randomize",
                        "Randomize",
                        cx.press(|this: &mut Self| {
                            this.tuned().randomize(presets::roll);
                            this.said = SharedString::default();
                            this.keep();
                        }),
                        cx,
                    ))
                    .child(widgets::chip_button(
                        "reset",
                        "Reset",
                        cx.press(|this: &mut Self| {
                            let tuned = this.tuned().clone();
                            this.take(this.shelf.plain(&tuned));
                        }),
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(gap)
                    .capture_action(cx.listener(|this, _: &Enter, _, cx| {
                        this.save();
                        cx.notify();
                    }))
                    .child(
                        div().flex_1().min_w_0().child(
                            widgets::text_row(
                                "preset-name",
                                "",
                                &self.name,
                                cx.bind(|this: &mut Self, name| this.name = name),
                            )
                            .placeholder("Name this style")
                            .box_height(24.0),
                        ),
                    )
                    .child(widgets::chip_button(
                        "save",
                        save,
                        cx.press(|this: &mut Self| this.save()),
                        cx,
                    )),
            )
            .child(widgets::caption(format!("{words} {}", self.said), cx))
    }
}

/// What a button calls.
type OnPress = Box<dyn Fn(&mut Window, &mut App)>;

/// A handler that takes nothing, as a button wants it.
trait Pressed {
    fn pressed(self) -> OnPress;
}

impl<F: Fn((), &mut Window, &mut App) + 'static> Pressed for F {
    fn pressed(self) -> OnPress {
        Box::new(move |window, cx| self((), window, cx))
    }
}

impl Render for Lab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        self.tick(window);
        let gap = sizes(cx).space_l;
        let scenes = SCENES.map(String::from);
        let mut stage = div().flex().flex_col().gap(gap).child(widgets::choice_row(
            "scene",
            "Scene",
            self.scene,
            &scenes,
            cx.bind(|this: &mut Self, scene| {
                this.scene = scene;
                this.run = Run::default();
                this.worst = Duration::ZERO;
            }),
            cx,
        ));
        if self.scene == LIVE {
            stage = stage.child(
                Segmented::new(
                    "tab",
                    self.live,
                    &[(0, "Share"), (1, "Read"), (2, "Attach")],
                )
                .on_change(cx.bind(|this: &mut Self, tab| this.live = tab)),
            );
        }
        let stage = stage.child(self.stage(cx)).child(
            div().flex().child(widgets::chip_button(
                "examples",
                "More examples",
                cx.bind_with(|this: &mut Self, (), window, cx| this.show_wall(window, cx))
                    .pressed(),
                cx,
            )),
        );
        let clock = self.clock(cx);
        let style = self.tuned().style;
        let timing = self.knobs(TIMING, cx).child(
            Segmented::new("ease", style.ease, &EASES)
                .help(EASE_HELP)
                .on_change(cx.bind(|this: &mut Self, ease| {
                    this.tuned().style.ease = ease;
                    this.keep();
                })),
        );
        let drop = self
            .knobs(DROP, cx)
            .child(widgets::hairline(cx))
            .child(self.knobs(SETTLE, cx))
            .child(helped_switch(
                "drops",
                DROPS_HELP,
                style.drops,
                cx.bind(|this: &mut Self, on| {
                    this.tuned().style.drops = on;
                    this.keep();
                }),
                cx,
            ))
            .child(widgets::help_caption("alone-label", ALONE_HELP, cx))
            .child(
                Segmented::new("alone", style.alone, &ALONES)
                    .help(ALONE_HELP)
                    .on_change(cx.bind(|this: &mut Self, alone| {
                        this.tuned().style.alone = alone;
                        this.keep();
                    })),
            );
        let chooser = self.chooser(cx);
        let panel = |id: &'static str, width: f32, title: &'static str, body: Div| {
            GlassPanel::<()>::new(id, width, title).body(body)
        };
        let column = || div().flex().flex_col().gap(gap);
        common::root(cx)
            .child(common::scene(self.picture.clone(), common::PICTURE))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .p(px(20.0))
                    .flex()
                    .items_start()
                    .gap(gap)
                    .child(
                        column()
                            .child(panel("stage-panel", STAGE + 28.0, "Morph Lab", stage))
                            .child(panel("clock-panel", STAGE + 28.0, "Clock", clock)),
                    )
                    .child(
                        column()
                            .child(panel("style-panel", 300.0, "Style", chooser))
                            .child(panel("timing-panel", 300.0, "Timing and way", timing)),
                    )
                    .child(column().child(panel("drop-panel", 300.0, "Drops", drop))),
            )
    }
}

fn main() {
    common::run(
        "gpui-glass: morph lab",
        [1168.0, 800.0],
        Assets::new(),
        |_| {},
        |window, cx| {
            wall::close_with(cx.weak_entity(), window, cx);
            Lab::new(common::backdrop(), settings_folder())
        },
    );
}

// gpui test windows need its test-support
#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use gpui_glass::transition::MorphStyle;
    use gpui_kit::test::TestQueryExt;
    // the gpui glob brings its own `test` macro; the gpui test names its in full
    use core::prelude::v1::test;

    /// The Lab in a window, holding still, with its files in `folder`.
    fn lab(
        folder: Option<PathBuf>,
        cx: &mut TestAppContext,
    ) -> (Entity<Lab>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
        });
        let (lab, cx) = cx.add_window_view(|window, cx| {
            wall::close_with(cx.weak_entity(), window, cx);
            let mut lab = Lab::new(common::backdrop(), folder);
            lab.playing = false;
            lab
        });
        cx.simulate_resize(size(px(1168.0), px(800.0)));
        cx.run_until_parked();
        (lab, cx)
    }

    fn press(label: &str, cx: &mut VisualTestContext) {
        let found = cx.update(|window, _| window.find_by_label(label));
        cx.simulate_click(found.bounds().center(), Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn a_style_is_saved_by_name_and_there_in_the_next_run(cx: &mut TestAppContext) {
        let folder = std::env::temp_dir().join(format!("morph-lab-window-{}", std::process::id()));
        let (bench, cx) = lab(Some(folder.clone()), cx);
        press("Randomize", cx);
        let thrown = bench.update(cx, |lab, _| lab.tuned().clone());
        press("Name this style", cx);
        cx.simulate_input("My find");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let file = folder.join("morph-lab/presets/my-find.txt");
        let there = file.is_file();
        let mut next = Lab::new(common::backdrop(), Some(folder.clone()));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(there, "no {}", file.display());
        assert_eq!(next.tuned().from, "my-find");
        assert_eq!(next.tuned().style, thrown.style);
        assert_eq!(next.name, "my-find");
        assert_ne!(thrown.style, MorphStyle::rain());
    }

    #[gpui_kit::test]
    fn there_is_one_window_of_examples_and_it_closes_with_the_lab(cx: &mut TestAppContext) {
        let (_, cx) = lab(None, cx);
        press("More examples", cx);
        press("More examples", cx);
        assert_eq!(cx.windows().len(), 2);
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
        assert!(cx.windows().is_empty());
    }

    #[test]
    fn a_run_goes_there_and_back_and_rests_between() {
        let mut run = Run::default();
        assert!(run.advance(0.5, 1.0, true));
        assert_eq!((run.t, run.from_second), (0.5, false));
        run.advance(9.0, 1.0, true);
        assert_eq!(run.t, 1.0);
        run.advance(REST_S * 0.5, 1.0, true);
        assert_eq!(run.t, 1.0);
        run.advance(REST_S, 1.0, true);
        assert_eq!((run.t, run.from_second), (0.0, true));
        // without the loop it stays where it ended
        run.t = 1.0;
        assert!(!run.advance(1.0, 1.0, false));
        // against its time it ends at the start, and goes the same way again
        run.backward = true;
        run.advance(9.0, 1.0, true);
        assert_eq!(run.t, 0.0);
        run.advance(REST_S * 2.0, 1.0, true);
        assert_eq!((run.t, run.from_second, run.backward), (0.0, true, false));
    }
}
