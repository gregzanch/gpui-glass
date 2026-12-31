//! A bench for morphs. The window is full of examples, one for each kind of
//! change, all looping in one style; a panel over them has a slider for
//! every number of that `MorphStyle` and a clock that plays, runs slowly or
//! is held by hand. What you land on is copied as Rust code, and is still
//! there the next time.
//!
//! - **Preset** starts from a style that comes with the bench or one you
//!   saved, **Randomize** from numbers thrown at random.
//! - **Save** keeps the style on show under a name, as a file in
//!   `~/.config/gpui-glass/morph-lab/presets`.
//! - **Style A and B** are two sets of numbers to compare. The sliders
//!   change the one on show.
//! - The panel is dragged by its header and folds to it, and takes no room
//!   from the examples.
//! - Cmd+, (Ctrl+, off macOS) opens the settings of the interface: its
//!   scale, density, theme, colors and glass. They are kept too.
//!
//! ```sh
//! cargo run --release --example morph_lab
//! ```
//!
//! `MORPH_LAB` sets the bench up at the start, for a picture of one moment
//! (`at` is how far every change has come):
//!
//! ```text
//! MORPH_LAB="preset=syrup at=0.45 back=1 outlines=1 speed=0.2"
//! ```

#[path = "common/mod.rs"]
mod common;
#[path = "morph_lab/presets.rs"]
mod presets;
#[path = "morph_lab/scenes.rs"]
mod scenes;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_glass::layout::Insets;
use gpui_glass::panels::PaneContent;
use gpui_glass::prelude::*;
use gpui_glass::transition::MorphFrame;
use gpui_kit::component::input::Enter;

use presets::{
    Knob, Shelf, Tuned, ALONES, ALONE_HELP, DROP, DROPS_HELP, EASES, EASE_HELP, LIGHT, SETTLE,
    TEXTS, TEXT_HELP, TIMING, WORDS,
};
use scenes::{Board, HEARD, SCENES, TAB_COUNT};

actions!(
    morph_lab,
    [
        /// Open or close the settings of the interface.
        ToggleInterface
    ]
);

/// The key that is for an app's settings on this platform.
const INTERFACE_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-,"
} else {
    "ctrl-,"
};

/// The panels over the examples.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LabPane {
    Controls,
    Interface,
}

impl Pane for LabPane {
    const FIXED: &'static [Self] = &[LabPane::Controls, LabPane::Interface];

    fn width(self) -> f32 {
        300.0
    }

    fn key(self) -> Option<&'static str> {
        Some(match self {
            LabPane::Controls => "controls",
            LabPane::Interface => "interface",
        })
    }

    fn default_groups() -> Vec<(Vec<Self>, PanelAnchor)> {
        vec![
            (vec![LabPane::Controls], PanelAnchor::Right(0)),
            (vec![LabPane::Interface], PanelAnchor::Left(0)),
        ]
    }
}

impl Titled for LabPane {
    fn title(self) -> &'static str {
        match self {
            LabPane::Controls => "Morph Lab",
            LabPane::Interface => "Interface",
        }
    }
}

/// How long a loop rests at each end, in seconds.
const REST_S: f32 = 0.9;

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
    "How far the first example has come. Drag it to stop the clock and hold all of them at \
     one point.",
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
const STEP_HELP: Help = clock_help(
    "In step",
    "All the examples move at once. Off, they set off one after another.",
);
const LOOP_HELP: Help = clock_help(
    "Loop",
    "Rest a moment at the end, then go back the other way, over and over.",
);

const INTERFACE_HELP: Help = Help {
    label: "Interface settings",
    text: if cfg!(target_os = "macos") {
        "Scale, density, theme, colors and glass. Cmd+, opens and closes them."
    } else {
        "Scale, density, theme, colors and glass. Ctrl+, opens and closes them."
    },
    page: "settings.html",
};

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
/// The file in that folder that keeps the settings of the interface.
const INTERFACE: &str = "morph-lab/interface.txt";

/// The settings of the interface as the last run left them.
fn kept_interface(folder: Option<&Path>) -> InterfaceSettings {
    folder
        .and_then(|f| std::fs::read_to_string(f.join(INTERFACE)).ok())
        .and_then(|line| InterfaceSettings::from_pref(line.trim()))
        .unwrap_or_default()
}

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

    /// A run for each example, all at rest and to set off one after
    /// another, over the time that a change of `seconds` and its rest take.
    fn spread(seconds: f32) -> [Run; SCENES.len()] {
        std::array::from_fn(|i| Run {
            t: 1.0,
            from_second: true,
            backward: false,
            rested: REST_S - (seconds + REST_S) * i as f32 / SCENES.len() as f32,
        })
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

struct Lab {
    picture: Arc<RenderImage>,
    layout: Entity<PanelLayout<LabPane>>,
    /// Whether the settings of the interface are open.
    interface: bool,
    /// Where the styles are kept.
    folder: Option<PathBuf>,
    shelf: Shelf,
    styles: [Tuned; 2],
    /// What is typed as the name to save the style under.
    name: String,
    /// Which of the two is on show.
    slot: usize,
    /// How far each example is.
    runs: [Run; SCENES.len()],
    /// Whether they all move at once.
    in_step: bool,
    playing: bool,
    looping: bool,
    speed: f64,
    outlines: bool,
    /// When the last frame was.
    last: Option<Instant>,
    /// What each example drew last.
    heard: Rc<RefCell<[MorphFrame; HEARD.len()]>>,
    /// The longest a frame took since the style was picked.
    worst: Duration,
    board: Board,
    /// The height of the stage in a tile, in points.
    tall: f32,
    /// The tab of the live example, and how long it has been on show.
    live: usize,
    live_s: f32,
    level: f64,
    left: f64,
    right: f64,
    on: bool,
    said: SharedString,
    shot: common::Shot,
}

impl Lab {
    /// The bench, with its styles and presets in `folder`. Without one
    /// nothing is kept.
    fn new(folder: Option<PathBuf>, cx: &mut Context<Lab>) -> Lab {
        let presets = folder.as_ref().map(|f| f.join("morph-lab").join("presets"));
        let (shelf, bad) = Shelf::open(presets);
        let said = match bad.is_empty() {
            true => SharedString::default(),
            false => format!("Not a preset: {}.", bad.join(", ")).into(),
        };
        cx.observe_global::<theme::Tokens>(|lab, cx| lab.keep_interface(cx))
            .detach();
        let layout = PanelLayout::default().with_insets(Insets::uniform(theme::EDGE));
        let mut lab = Lab {
            picture: common::backdrop(),
            layout: cx.new(|_| layout),
            interface: false,
            styles: load(folder.as_deref(), &shelf),
            folder,
            shelf,
            name: String::new(),
            slot: 0,
            runs: Run::spread(1.0),
            in_step: false,
            playing: true,
            looping: true,
            speed: 1.0,
            outlines: false,
            last: None,
            heard: Rc::new(RefCell::new(HEARD)),
            worst: Duration::ZERO,
            board: Board::new(),
            tall: 0.0,
            live: 0,
            live_s: 0.0,
            level: 0.6,
            left: 0.35,
            right: 0.75,
            on: true,
            said,
            shot: common::Shot::default(),
        };
        lab.set_up(&std::env::var("MORPH_LAB").unwrap_or_default());
        lab.name_it();
        lab
    }

    fn set_up(&mut self, line: &str) {
        for (name, value) in line.split_whitespace().filter_map(|w| w.split_once('=')) {
            match name {
                "preset" => {
                    let found = self.shelf.position(value);
                    if let Some(preset) = found.and_then(|i| self.shelf.at(i)) {
                        self.styles[self.slot] = preset.clone();
                    }
                }
                "at" => {
                    let t: f32 = value.parse().unwrap_or(0.0);
                    self.runs[0].from_second = false;
                    self.hold(t.clamp(0.0, 1.0));
                }
                "speed" => self.speed = value.parse::<f64>().unwrap_or(1.0).clamp(0.05, 2.0),
                "back" => self
                    .runs
                    .iter_mut()
                    .for_each(|r| r.from_second = value == "1"),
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
        self.worst = Duration::ZERO;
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

    /// Write the settings of the interface down.
    fn keep_interface(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = &self.folder else {
            return;
        };
        let line = settings::get(cx).to_pref();
        if let Err(e) = presets::write_whole(&folder.join(INTERFACE), &line) {
            self.said = format!("Could not save the interface: {e}").into();
            cx.notify();
        }
    }

    /// Let the clock run for this frame.
    fn tick(&mut self, window: &mut Window) {
        let step = since(&mut self.last) * self.speed as f32;
        if !self.playing {
            self.last = None;
            return;
        }
        window.request_animation_frame();
        let seconds = self.tuned().style.seconds;
        let mut going = false;
        for run in &mut self.runs {
            going |= run.advance(step, seconds, self.looping);
        }
        self.playing = going;
        self.board.advance(step);
        self.live_s += step;
        if self.looping && self.live_s > seconds + REST_S {
            self.show_tab((self.live + 1) % TAB_COUNT);
        }
    }

    /// Show a tab of the live example, for as long as the others rest.
    fn show_tab(&mut self, tab: usize) {
        self.live = tab;
        self.live_s = 0.0;
    }

    /// Stop the clock with every example at `t`.
    fn hold(&mut self, t: f32) {
        let from_second = self.runs[0].from_second;
        self.playing = false;
        self.in_step = true;
        self.runs = [Run {
            t,
            from_second,
            ..Run::default()
        }; SCENES.len()];
    }

    fn set_in_step(&mut self, on: bool) {
        self.in_step = on;
        self.runs = match on {
            true => [self.runs[0]; SCENES.len()],
            false => Run::spread(self.tuned().style.seconds),
        };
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
        let play = if self.playing { "Pause" } else { "Play" };
        let buttons = div()
            .flex()
            .gap(gap)
            .child(widgets::chip_button(
                "play",
                play,
                cx.press(|this: &mut Self| {
                    this.playing = !this.playing;
                    if this.playing && !this.looping {
                        // those that have ended would only stay there
                        let ended = this.runs.iter_mut().filter(|r| r.t == r.end());
                        ended.for_each(Run::set_off);
                    }
                }),
                cx,
            ))
            .child(widgets::chip_button(
                "reverse",
                "Reverse",
                cx.press(|this: &mut Self| {
                    for run in &mut this.runs {
                        run.backward = !run.backward;
                        run.rested = 0.0;
                    }
                    this.playing = true;
                }),
                cx,
            ))
            .child(widgets::chip_button(
                "swap",
                "Other way",
                cx.press(|this: &mut Self| {
                    for run in &mut this.runs {
                        run.from_second = !run.from_second;
                    }
                }),
                cx,
            ));
        let heard = *self.heard.borrow();
        let shapes: usize = heard.iter().map(|f| f.shapes).sum();
        let points: usize = heard.iter().map(|f| f.points).sum();
        let took: Duration = heard.iter().map(|f| f.took).sum();
        self.worst = self.worst.max(took);
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        div()
            .flex()
            .flex_col()
            .gap(gap)
            .child(buttons)
            .child(
                SliderRow::new(
                    "at",
                    PROGRESS_HELP.label,
                    f64::from(self.runs[0].t),
                    SliderSpec::new(0.0, 1.0, |v| format!("{:.1}%", v * 100.0)).strict(),
                )
                .on_change(cx.bind_value(|this: &mut Self, v| this.hold(v as f32)))
                .help(PROGRESS_HELP),
            )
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
                "in-step",
                STEP_HELP,
                self.in_step,
                cx.bind(|this: &mut Self, on| this.set_in_step(on)),
                cx,
            ))
            .child(helped_switch(
                "loop",
                LOOP_HELP,
                self.looping,
                cx.bind(|this: &mut Self, on| this.looping = on),
                cx,
            ))
            .child(helped_switch(
                "outlines",
                OUTLINES_HELP,
                self.outlines,
                cx.bind(|this: &mut Self, on| this.outlines = on),
                cx,
            ))
            .child(widgets::caption(
                format!(
                    "{shapes} shapes, {points} points. {:.1} ms a frame, {:.1} at worst.",
                    ms(took),
                    ms(self.worst),
                ),
                cx,
            ))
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
                            this.worst = Duration::ZERO;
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

    /// Everything that sets the style and the clock, in groups that fold.
    fn controls(&mut self, cx: &mut Context<Self>) -> PaneContent {
        let style = self.tuned().style;
        let timing = self.knobs(TIMING, cx).child(
            Segmented::new("ease", style.ease, &EASES)
                .help(EASE_HELP)
                .on_change(cx.bind(|this: &mut Self, ease| {
                    this.tuned().style.ease = ease;
                    this.keep();
                })),
        );
        let drops = self.knobs(DROP, cx).child(helped_switch(
            "drops",
            DROPS_HELP,
            style.drops,
            cx.bind(|this: &mut Self, on| {
                this.tuned().style.drops = on;
                this.keep();
            }),
            cx,
        ));
        let landing = self
            .knobs(SETTLE, cx)
            .child(widgets::help_caption("alone-label", ALONE_HELP, cx))
            .child(
                Segmented::new("alone", style.alone, &ALONES)
                    .help(ALONE_HELP)
                    .on_change(cx.bind(|this: &mut Self, alone| {
                        this.tuned().style.alone = alone;
                        this.keep();
                    })),
            );
        let light = self.knobs(LIGHT, cx);
        let words = div()
            .flex()
            .flex_col()
            .gap(sizes(cx).space_m)
            .child(
                Segmented::new("text", style.text, &TEXTS)
                    .help(TEXT_HELP)
                    .on_change(cx.bind(|this: &mut Self, text| {
                        this.tuned().style.text = text;
                        this.keep();
                    })),
            )
            .child(self.knobs(WORDS, cx));
        let group = controls::Collapsing::new;
        let body = div()
            .flex()
            .flex_col()
            .gap(sizes(cx).space_m)
            .child(self.chooser(cx))
            .child(group("clock", "Clock").child(self.clock(cx)))
            .child(group("timing", "Timing and way").child(timing))
            .child(group("shape", "Drops").child(drops))
            .child(group("landing", "Landing").child(landing))
            .child(group("light", "Light and shadow").child(light))
            .child(group("words", "Words").child(words));
        let gear = widgets::icon_button(
            "interface-settings",
            Glyph::Gear,
            26.0,
            ButtonLook::Chip,
            cx.press(|this: &mut Self| this.interface = !this.interface),
            cx,
        );
        PaneContent::new(body)
            .summary(self.tuned().from.clone())
            .actions(gear.help(INTERFACE_HELP))
    }

    fn interface(&mut self, cx: &mut Context<Self>) -> PaneContent {
        PaneContent::new(InterfaceSettingsPanel::new("interface"))
            .on_close(cx.press(|this: &mut Self| this.interface = false))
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
        let tiles = self.tiles(window, cx);
        let visible = match self.interface {
            true => LabPane::FIXED,
            false => &[LabPane::Controls],
        };
        let layout = self.layout.clone();
        let panels =
            Panels::new(&layout)
                .visible(visible)
                .show(window, cx, |pane, cx| match pane {
                    LabPane::Controls => self.controls(cx),
                    LabPane::Interface => self.interface(cx),
                });
        common::root(cx)
            .child(common::scene(self.picture.clone(), common::PICTURE))
            .child(tiles)
            .child(panels)
    }
}

/// Bind the key for the settings of the interface to `lab`, from anywhere
/// in the app.
fn bind_interface_key(lab: WeakEntity<Lab>, cx: &mut App) {
    cx.bind_keys([KeyBinding::new(INTERFACE_KEY, ToggleInterface, None)]);
    cx.on_action(move |_: &ToggleInterface, cx| {
        // an error is a Lab that has closed
        let _ = lab.update(cx, |lab, cx| {
            lab.interface = !lab.interface;
            cx.notify();
        });
    });
}

fn main() {
    common::run(
        "gpui-glass: morph lab",
        [1400.0, 900.0],
        Assets::new(),
        |cx| settings::init(cx, kept_interface(settings_folder().as_deref())),
        |_, cx| {
            bind_interface_key(cx.weak_entity(), cx);
            Lab::new(settings_folder(), cx)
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
            settings::init(cx, kept_interface(folder.as_deref()));
        });
        let (lab, cx) = cx.add_window_view(|_, cx| {
            bind_interface_key(cx.weak_entity(), cx);
            let mut lab = Lab::new(folder, cx);
            lab.playing = false;
            lab
        });
        cx.simulate_resize(size(px(1400.0), px(900.0)));
        cx.run_until_parked();
        (lab, cx)
    }

    fn press(label: &str, cx: &mut VisualTestContext) {
        let found = cx.update(|window, _| window.find_by_label(label));
        cx.simulate_click(found.bounds().center(), Modifiers::none());
        cx.run_until_parked();
    }

    /// A folder of its own for one test, gone when the test is over.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Folder {
            let name = format!("morph-lab-window-{}-{test}", std::process::id());
            Folder(std::env::temp_dir().join(name))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[gpui_kit::test]
    fn a_style_is_saved_by_name_and_there_in_the_next_run(cx: &mut TestAppContext) {
        let folder = Folder::new("style");
        let (bench, cx) = lab(Some(folder.0.clone()), cx);
        press("Randomize", cx);
        let thrown = bench.update(cx, |lab, _| lab.tuned().clone());
        press("Name this style", cx);
        cx.simulate_input("My find");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let file = folder.0.join("morph-lab/presets/my-find.txt");
        assert!(file.is_file(), "no {}", file.display());
        let next = cx.new(|cx| Lab::new(Some(folder.0.clone()), cx));
        next.update(cx, |next, _| {
            assert_eq!(next.tuned().from, "my-find");
            assert_eq!(next.tuned().style, thrown.style);
            assert_eq!(next.name, "my-find");
        });
        assert_ne!(thrown.style, MorphStyle::rain());
    }

    #[gpui_kit::test]
    fn the_key_for_settings_opens_the_interface_and_what_is_set_is_kept(cx: &mut TestAppContext) {
        let folder = Folder::new("interface");
        let (bench, cx) = lab(Some(folder.0.clone()), cx);
        let open = |cx: &mut VisualTestContext| {
            cx.debug_bounds(settings::SCALE_READOUT).is_some()
                && bench.read_with(cx, |l, _| l.interface)
        };
        assert!(!open(cx));
        cx.simulate_keystrokes(INTERFACE_KEY);
        cx.run_until_parked();
        assert!(open(cx));
        cx.update(|_, cx| {
            settings::change(cx, |s| {
                s.scale = 1.25;
                s.colors = ThemePreset::Ember.colors();
            })
        });
        cx.run_until_parked();
        let kept = kept_interface(Some(&folder.0));
        assert_eq!((kept.scale, kept.theme()), (1.25, Some(ThemePreset::Ember)));
        cx.simulate_keystrokes(INTERFACE_KEY);
        cx.run_until_parked();
        assert!(!bench.read_with(cx, |l, _| l.interface));
    }

    #[gpui_kit::test]
    fn the_panel_takes_no_room_from_the_examples(cx: &mut TestAppContext) {
        let (bench, cx) = lab(None, cx);
        // tall enough for all the rows; in less they are scrolled
        const TALL: f32 = 1200.0;
        cx.simulate_resize(size(px(1400.0), px(TALL)));
        cx.run_until_parked();
        let tiles = |cx: &mut VisualTestContext| {
            [
                "tile:Paragraph to paragraph",
                "tile:Drag the drops",
                "tile:Mixed controls",
            ]
            .map(|tile| cx.debug_bounds(tile).expect(tile))
        };
        let before = tiles(cx);
        // from edge to edge, under the panel too
        assert_eq!(before[0].origin, point(px(theme::EDGE), px(theme::EDGE)));
        let corner = before[2].bottom_right();
        assert!((f32::from(corner.x) - (1400.0 - theme::EDGE)).abs() < 1.0);
        assert!((f32::from(corner.y) - (TALL - theme::EDGE)).abs() < 1.0);
        bench.update(cx, |lab, cx| {
            lab.layout.update(cx, |layout, _| {
                let group = layout.group_of(LabPane::Controls).expect("it has a panel");
                layout.toggle_minimized(group);
            });
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(tiles(cx), before);
    }

    #[gpui_kit::test]
    fn every_example_can_be_held_at_any_point(cx: &mut TestAppContext) {
        let (bench, cx) = lab(None, cx);
        for t in [0.0, 0.3, 0.6, 1.0] {
            for from_second in [false, true] {
                bench.update(cx, |lab, cx| {
                    lab.hold(t);
                    lab.runs
                        .iter_mut()
                        .for_each(|r| r.from_second = from_second);
                    cx.notify();
                });
                cx.run_until_parked();
                // the first frame of a change only measures its two views
                bench.update(cx, |_, cx| cx.notify());
                cx.run_until_parked();
            }
            let drew = bench.read_with(cx, |lab, _| *lab.heard.borrow());
            if t > 0.0 && t < 1.0 {
                // each names its parts right, or it would have no shapes
                for (scene, frame) in SCENES.iter().zip(drew) {
                    assert!(frame.shapes > 0, "{} at {t}", scene.name);
                }
            }
        }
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
