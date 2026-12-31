//! A bench for morphs: ten changes to try them on, a slider for every
//! number of a `MorphStyle`, and a clock that plays, loops, runs slowly or
//! is held by hand. What you land on is copied as Rust code, and is still
//! there the next time.
//!
//! - **Style A and B** are two sets of numbers to compare. The sliders
//!   change the one on show.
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

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_glass::icons::Glyph;
use gpui_glass::prelude::*;
use gpui_glass::transition::{Droplet, Droplets, MorphAlone, MorphEase, MorphFrame, MorphStyle};
use gpui_glass::widgets::ButtonLook;

/// The width of what the changes are shown in.
const STAGE: f32 = 380.0;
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

const PRESETS: [&str; 4] = ["classic", "rain", "syrup", "snappy"];

fn preset(i: usize) -> MorphStyle {
    match i {
        0 => MorphStyle::classic(),
        2 => MorphStyle::syrup(),
        3 => MorphStyle::snappy(),
        _ => MorphStyle::rain(),
    }
}

fn with_alpha(color: Rgba, a: f32) -> Rgba {
    Rgba { a, ..color }
}

/// How a number is written on its slider.
#[derive(Clone, Copy)]
enum As {
    Seconds,
    Points,
    /// A share of the time, or an amount from none to all.
    Share,
    Plain,
}

impl As {
    fn text(self, v: f64) -> String {
        match self {
            As::Seconds => format!("{v:.2} s"),
            As::Points => format!("{v:.1} pt"),
            As::Share => format!("{:.0}%", v * 100.0),
            As::Plain => format!("{v:.1}"),
        }
    }
}

/// One number of a style and its slider.
struct Knob {
    /// The field's name, in the code and in the saved line.
    name: &'static str,
    label: &'static str,
    range: [f64; 2],
    shown: As,
    field: fn(&mut MorphStyle) -> &mut f32,
}

macro_rules! knobs {
    ($($name:ident $label:literal $lo:literal $hi:literal $shown:ident)*) => {
        &[$(Knob {
            name: stringify!($name),
            label: $label,
            range: [$lo, $hi],
            shown: As::$shown,
            field: |s| &mut s.$name,
        }),*]
    };
}

const TIMING: &[Knob] = knobs! {
    seconds "Duration" 0.1 4.0 Seconds
    meet "Drops meet at" 0.05 0.9 Share
    pinch "A drop parts at" 0.05 0.9 Share
    settle "Time to settle" 0.0 0.9 Share
    stagger "Stagger" 0.0 0.8 Share
    lag "Back trails front" 0.0 0.7 Share
    arc "Arc" -120.0 120.0 Points
    fade "Content gone at" 0.05 1.0 Share
};
const DROP: &[Knob] = knobs! {
    join "Reach to join" 0.0 40.0 Points
    release "Reach to let go" 0.0 60.0 Points
    neck "Neck" 0.0 120.0 Points
    snap "Neck opens in" 0.005 0.6 Share
    roundness "Roundness" 0.0 1.0 Share
    volume "Keep the area" 0.0 1.0 Share
    bead "Bead left behind" 0.0 20.0 Points
};
const SETTLE: &[Knob] = knobs! {
    wobble "Wobble" 0.0 20.0 Points
    bounces "Bounces" 0.0 6.0 Plain
    damping "Damping" 0.0 12.0 Plain
    shine "Rim light" 0.0 1.0 Share
};

fn all_knobs() -> impl Iterator<Item = &'static Knob> {
    TIMING.iter().chain(DROP).chain(SETTLE)
}

const EASES: [(MorphEase, &str); 3] = [
    (MorphEase::Linear, "Linear"),
    (MorphEase::Gentle, "Gentle"),
    (MorphEase::Quick, "Quick"),
];
const ALONES: [(MorphAlone, &str); 4] = [
    (MorphAlone::Fade, "Fade"),
    (MorphAlone::Slide, "Slide"),
    (MorphAlone::Scale, "Scale"),
    (MorphAlone::Bud, "Bud"),
];

/// A style and the preset it began as.
#[derive(Clone, Copy, PartialEq)]
struct Tuned {
    base: usize,
    style: MorphStyle,
}

impl Tuned {
    fn new(base: usize) -> Tuned {
        Tuned {
            base,
            style: preset(base),
        }
    }

    fn read(&self, knob: &Knob) -> f32 {
        *(knob.field)(&mut { self.style })
    }

    /// The fields that differ from the preset, as they are written in Rust.
    fn changed(&self) -> Vec<(&'static str, String)> {
        let plain = Tuned::new(self.base);
        let mut out: Vec<(&str, String)> = all_knobs()
            .filter(|knob| (self.read(knob) - plain.read(knob)).abs() > 5e-4)
            .map(|knob| {
                let v = (self.read(knob) * 1000.0).round() / 1000.0;
                (knob.name, format!("{v:?}"))
            })
            .collect();
        if self.style.ease != plain.style.ease {
            out.push(("ease", format!("MorphEase::{:?}", self.style.ease)));
        }
        if self.style.alone != plain.style.alone {
            out.push(("alone", format!("MorphAlone::{:?}", self.style.alone)));
        }
        if self.style.drops != plain.style.drops {
            out.push(("drops", self.style.drops.to_string()));
        }
        out
    }

    fn code(&self) -> String {
        let base = format!("MorphStyle::{}()", PRESETS[self.base]);
        let fields: String = self
            .changed()
            .iter()
            .map(|(name, value)| format!("    {name}: {value},\n"))
            .collect();
        if fields.is_empty() {
            base
        } else {
            format!("MorphStyle {{\n{fields}    ..{base}\n}}")
        }
    }

    /// The preset and what differs from it: `rain neck=42.0 ease=..`.
    fn line(&self) -> String {
        let fields = self.changed();
        let fields = fields
            .iter()
            .map(|(name, value)| format!(" {name}={value}"));
        format!("{}{}", PRESETS[self.base], fields.collect::<String>())
    }

    /// What [`line`](Self::line) wrote. What it does not know is left out.
    fn from_line(line: &str) -> Option<Tuned> {
        let mut words = line.split_whitespace();
        let name = words.next()?;
        let mut tuned = Tuned::new(PRESETS.iter().position(|p| *p == name)?);
        for (name, value) in words.filter_map(|w| w.split_once('=')) {
            let last = value.rsplit("::").next().unwrap_or(value);
            match name {
                "ease" => {
                    let found = EASES.iter().find(|(_, n)| *n == last);
                    tuned.style.ease = found.map_or(tuned.style.ease, |(e, _)| *e);
                }
                "alone" => {
                    let found = ALONES.iter().find(|(_, n)| *n == last);
                    tuned.style.alone = found.map_or(tuned.style.alone, |(a, _)| *a);
                }
                "drops" => tuned.style.drops = value == "true",
                _ => {
                    let knob = all_knobs().find(|k| k.name == name);
                    let value = value.parse::<f32>().ok().filter(|v| v.is_finite());
                    if let (Some(knob), Some(v)) = (knob, value) {
                        let [lo, hi] = knob.range.map(|v| v as f32);
                        *(knob.field)(&mut tuned.style) = v.clamp(lo, hi);
                    }
                }
            }
        }
        Some(tuned)
    }
}

/// Where the two styles are kept: in the folder for settings, or nowhere
/// if there is none.
fn kept_at() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
    let dir = var("XDG_CONFIG_HOME")
        .or_else(|| var("APPDATA"))
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(var("HOME")?).join(".config")))?;
    Some(dir.join("gpui-glass").join("morph-lab.txt"))
}

fn load() -> [Tuned; 2] {
    let text = kept_at().and_then(|file| std::fs::read_to_string(file).ok());
    let text = text.unwrap_or_default();
    let mut lines = text.lines().map(Tuned::from_line);
    let mut next = |base| lines.next().flatten().unwrap_or(Tuned::new(base));
    [next(1), next(0)]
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
    styles: [Tuned; 2],
    /// Which of the two is on show.
    slot: usize,
    /// How far the change has come, 0 to 1, and which side it is from.
    t: f32,
    from_second: bool,
    playing: bool,
    /// Whether it runs against its time.
    backward: bool,
    looping: bool,
    speed: f64,
    outlines: bool,
    /// When the last frame was, and how long it has rested at an end.
    last: Option<Instant>,
    rested: f32,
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
    shot: common::Shot,
}

impl Lab {
    fn new(picture: Arc<RenderImage>) -> Lab {
        let mut lab = Lab {
            picture,
            scene: 0,
            styles: load(),
            slot: 0,
            t: 0.0,
            from_second: false,
            playing: true,
            backward: false,
            looping: true,
            speed: 1.0,
            outlines: false,
            last: None,
            rested: 0.0,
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
            said: SharedString::default(),
            shot: common::Shot::default(),
        };
        lab.set_up(&std::env::var("MORPH_LAB").unwrap_or_default());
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
                    if let Some(i) = PRESETS.iter().position(|p| *p == value) {
                        self.styles[self.slot] = Tuned::new(i);
                    }
                }
                "at" => {
                    self.t = value.parse().unwrap_or(0.0);
                    self.playing = false;
                }
                "speed" => self.speed = value.parse::<f64>().unwrap_or(1.0).clamp(0.05, 2.0),
                "back" => self.from_second = value == "1",
                "outlines" => self.outlines = value == "1",
                _ => {}
            }
        }
    }

    fn tuned(&mut self) -> &mut Tuned {
        &mut self.styles[self.slot]
    }

    /// Write both styles down. The bench works as well without them, so a
    /// failure is only said.
    fn keep(&mut self) {
        let Some(file) = kept_at() else {
            return;
        };
        let text = format!("{}\n{}\n", self.styles[0].line(), self.styles[1].line());
        let beside = file.with_extension("tmp");
        let kept = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&beside, text))
            .and_then(|()| std::fs::rename(&beside, &file));
        if let Err(e) = kept {
            self.said = format!("Could not save the styles: {e}").into();
        }
    }

    /// Let the clock run for this frame.
    fn tick(&mut self, window: &mut Window) {
        let now = Instant::now();
        let step = self.last.replace(now).map_or(0.0, |last| {
            now.saturating_duration_since(last).as_secs_f32().min(0.1)
        });
        if !self.playing || self.scene >= BY_HAND {
            self.last = None;
            return;
        }
        window.request_animation_frame();
        let step = step * self.speed as f32;
        let (end, way) = if self.backward {
            (0.0, -1.0)
        } else {
            (1.0, 1.0)
        };
        if self.t != end {
            let seconds = self.tuned().style.seconds.max(0.01);
            self.t = (self.t + way * step / seconds).clamp(0.0, 1.0);
            self.rested = 0.0;
        } else if self.looping {
            self.rested += step;
            if self.rested > REST_S {
                self.set_off();
            }
        } else {
            self.playing = false;
        }
    }

    /// Start the change that goes on from where this one ended.
    fn set_off(&mut self) {
        if !self.backward && self.t >= 1.0 {
            self.from_second = !self.from_second;
        }
        self.backward = false;
        self.t = 0.0;
        self.rested = 0.0;
        self.worst = Duration::ZERO;
    }

    /// One of the two sides of a scene.
    fn side(&mut self, second: bool, cx: &mut Context<Self>) -> Div {
        let (gap, ink) = (sizes(cx).space_l, pal(cx).ink);
        let page = div()
            .flex()
            .flex_col()
            .gap(gap)
            .min_h(px(230.0))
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
        match (self.scene, second) {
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
        self.scene = [1, 5, 3][tab.min(2)];
        let side = self.side(true, cx);
        self.scene = LIVE;
        side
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
        let sides = [0, 1].map(|side| side + self.scene * 2);
        let from = sides[usize::from(self.from_second)];
        let to = sides[usize::from(!self.from_second)];
        Self::pairs(ViewTransition::new("stage", to), self.scene)
            .morph_style(style)
            .progress(from, self.t)
            .show_outlines(self.outlines)
            .on_frame(on_frame)
            .view(cx.processor(|this, side: usize, _, cx| this.side(side % 2 == 1, cx)))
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
        let tuned = *self.tuned();
        let [lo, hi] = knob.range;
        let shown = knob.shown;
        let spec = SliderSpec::new(lo, hi, move |v| shown.text(v))
            .strict()
            .with_default(f64::from(Tuned::new(tuned.base).read(knob)));
        SliderRow::new(knob.name, knob.label, f64::from(tuned.read(knob)), spec)
            .on_change(cx.bind_value(move |this: &mut Self, v| {
                *(knob.field)(&mut this.tuned().style) = v as f32;
            }))
            .on_change_end(cx.bind_value(|this: &mut Self, _| this.keep()))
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
                    let end = if this.backward { 0.0 } else { 1.0 };
                    if this.playing && this.t == end {
                        this.set_off();
                    }
                }),
                cx,
            ))
            .child(widgets::chip_button(
                "reverse",
                "Reverse",
                cx.press(|this: &mut Self| {
                    this.backward = !this.backward;
                    this.rested = 0.0;
                    this.playing = true;
                }),
                cx,
            ))
            .child(widgets::chip_button(
                "swap",
                "Other way",
                cx.press(|this: &mut Self| {
                    this.from_second = !this.from_second;
                    this.backward = false;
                    this.t = 0.0;
                    this.worst = Duration::ZERO;
                }),
                cx,
            ));
        let frame = self.heard.get();
        if self.t > 0.0 && self.t < 1.0 || self.scene == LIVE {
            self.worst = self.worst.max(frame.took);
        }
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        let mut out = div().flex().flex_col().gap(gap);
        if timed {
            out = out.child(buttons).child(
                SliderRow::new(
                    "at",
                    "Progress",
                    f64::from(self.t),
                    SliderSpec::new(0.0, 1.0, |v| format!("{:.1}%", v * 100.0)).strict(),
                )
                .on_change(cx.bind_value(|this: &mut Self, v| {
                    this.playing = false;
                    this.t = v as f32;
                })),
            );
        }
        if self.scene != BY_HAND {
            out = out
                .child(
                    SliderRow::new(
                        "speed",
                        "Speed",
                        self.speed,
                        SliderSpec::new(0.05, 2.0, |v| format!("{v:.2}x"))
                            .strict()
                            .with_default(1.0),
                    )
                    .on_change(cx.bind_value(|this: &mut Self, v| this.speed = v)),
                )
                .child(widgets::switch_row(
                    "outlines",
                    "Show the outlines",
                    self.outlines,
                    cx.bind(|this: &mut Self, on| this.outlines = on),
                    cx,
                ));
        }
        if timed {
            out = out.child(widgets::switch_row(
                "loop",
                "Loop",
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
        let tuned = *self.tuned();
        let presets = PRESETS.map(String::from);
        let changed = tuned.changed().len();
        let words = match changed {
            0 => format!("As {} comes.", PRESETS[tuned.base]),
            1 => format!("1 change from {}.", PRESETS[tuned.base]),
            n => format!("{n} changes from {}.", PRESETS[tuned.base]),
        };
        div()
            .flex()
            .flex_col()
            .gap(gap)
            .child(
                Segmented::new("slot", self.slot, &[(0, "Style A"), (1, "Style B")])
                    .on_change(cx.bind(|this: &mut Self, slot| this.slot = slot)),
            )
            .child(widgets::choice_row(
                "preset",
                "Preset",
                tuned.base,
                &presets,
                cx.bind(|this: &mut Self, i| {
                    *this.tuned() = Tuned::new(i);
                    this.keep();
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
                        "reset",
                        "Reset",
                        cx.press(|this: &mut Self| {
                            let base = this.tuned().base;
                            *this.tuned() = Tuned::new(base);
                            this.keep();
                        }),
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
                this.t = 0.0;
                this.from_second = false;
                this.backward = false;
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
        let stage = stage.child(self.stage(cx));
        let clock = self.clock(cx);
        let style = self.tuned().style;
        let timing = self
            .knobs(TIMING, cx)
            .child(
                Segmented::new("ease", style.ease, &EASES).on_change(cx.bind(
                    |this: &mut Self, ease| {
                        this.tuned().style.ease = ease;
                        this.keep();
                    },
                )),
            )
            .child(widgets::caption("Parts with no partner", cx))
            .child(
                Segmented::new("alone", style.alone, &ALONES).on_change(cx.bind(
                    |this: &mut Self, alone| {
                        this.tuned().style.alone = alone;
                        this.keep();
                    },
                )),
            );
        let drop = self
            .knobs(DROP, cx)
            .child(widgets::hairline(cx))
            .child(self.knobs(SETTLE, cx))
            .child(widgets::switch_row(
                "drops",
                "Move as drops",
                style.drops,
                cx.bind(|this: &mut Self, on| {
                    this.tuned().style.drops = on;
                    this.keep();
                }),
                cx,
            ));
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
        |_, _| Lab::new(common::backdrop()),
    );
}
