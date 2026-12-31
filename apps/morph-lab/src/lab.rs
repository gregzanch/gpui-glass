//! A window of the app: the examples, the panels over them and what the
//! menus and keys do to them.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_glass::help::set_docs_base;
use gpui_glass::layout::{Corner, Flow, Insets};
use gpui_glass::live::{Hopf, LivePicture};
use gpui_glass::menu_bar;
use gpui_glass::panels::PaneContent;
use gpui_glass::prelude::*;
use gpui_glass::transition::MorphFrame;
use gpui_glass::window_frame;
use gpui_kit::component::input::{self, Enter};

use crate::about;
use crate::menus::{self, *};
use crate::meter::{Meter, Sample};
use crate::presets::{
    self, Knob, Shelf, Tuned, ALONES, ALONE_HELP, DROP, DROPS_HELP, EASES, EASE_HELP, LIGHT,
    SETTLE, TEXTS, TEXT_HELP, TIMING, WORDS,
};
use crate::scenes::{Board, HEARD, SCENES, TAB_COUNT};

/// The size of a new window, in points.
pub const SIZE: [f32; 2] = [1400.0, 900.0];

/// The panels over the examples.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LabPane {
    Controls,
    Interface,
    Performance,
    About,
    Shortcuts,
}

impl Pane for LabPane {
    const FIXED: &'static [Self] = &[
        LabPane::Controls,
        LabPane::Interface,
        LabPane::Performance,
        LabPane::About,
        LabPane::Shortcuts,
    ];

    fn width(self) -> f32 {
        300.0
    }

    fn key(self) -> Option<&'static str> {
        Some(match self {
            LabPane::Controls => "controls",
            LabPane::Interface => "interface",
            LabPane::Performance => "performance",
            LabPane::About => "about",
            LabPane::Shortcuts => "shortcuts",
        })
    }

    fn default_groups() -> Vec<(Vec<Self>, PanelAnchor)> {
        // side by side from the right: the graphs beside the controls
        let from_right = |slot| PanelAnchor::Corner(Corner::TopRight, Flow::Row, slot);
        vec![
            (vec![LabPane::Controls], from_right(0)),
            (vec![LabPane::Interface], PanelAnchor::Left(0)),
            (vec![LabPane::Performance], from_right(1)),
            (
                vec![LabPane::About, LabPane::Shortcuts],
                PanelAnchor::Left(1),
            ),
        ]
    }
}

impl Titled for LabPane {
    fn title(self) -> &'static str {
        match self {
            LabPane::Controls => about::NAME,
            LabPane::Interface => "Interface",
            LabPane::Performance => "Performance",
            LabPane::About => "About",
            LabPane::Shortcuts => "Shortcuts",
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
        page: about::PAGE,
    }
}

const PROGRESS_HELP: Help = clock_help(
    "Progress",
    "How far the first example has come. Drag it to stop the clock and hold all of them at \
     one point.",
);
const BACKDROP_HELP: Help = clock_help(
    "Moving",
    "Let the picture behind the glass move, or hold it where it is.",
);
const DRIFT_HELP: Help = clock_help(
    "Backdrop speed",
    "How fast the picture behind the glass moves. The examples keep their own speed. It is kept \
     for the next run.",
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

/// The app's folder for settings, if there is one.
pub fn settings_folder() -> Option<PathBuf> {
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

/// The file in that folder that keeps how fast the backdrop moves.
const DRIFT_FILE: &str = "morph-lab/backdrop.txt";
/// How fast the backdrop can move, and does unless told: a slow drift that
/// does not draw the eye from the examples.
const DRIFT_RANGE: [f64; 2] = [0.02, 1.0];
const DRIFT: f64 = 0.15;

/// How fast the backdrop moved in the last run.
fn kept_drift(folder: Option<&Path>) -> f64 {
    folder
        .and_then(|f| std::fs::read_to_string(f.join(DRIFT_FILE)).ok())
        .and_then(|text| text.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .map_or(DRIFT, |v| v.clamp(DRIFT_RANGE[0], DRIFT_RANGE[1]))
}

/// The settings of the interface as the last run left them. The glass is
/// thinner than the library's own, to show what moves behind it.
fn kept_interface(folder: Option<&Path>) -> InterfaceSettings {
    folder
        .and_then(|f| std::fs::read_to_string(f.join(INTERFACE)).ok())
        .and_then(|line| InterfaceSettings::from_pref(line.trim()))
        .unwrap_or(InterfaceSettings {
            glass_opacity: 0.72,
            ..InterfaceSettings::default()
        })
}

/// What the windows share.
struct Shared {
    /// Where the settings are kept.
    folder: Option<PathBuf>,
    /// How many windows have been opened: each has other colors behind it.
    opened: u16,
}

impl Global for Shared {}

/// Grows when a preset is saved, for the other windows to read them again.
#[derive(Default)]
struct Saves(u64);

impl Global for Saves {}

/// Set the app up, with its settings and presets in `folder`. Without one
/// nothing is kept.
pub fn init(folder: Option<PathBuf>, cx: &mut App) {
    set_docs_base(about::GUIDE);
    settings::init(cx, kept_interface(folder.as_deref()));
    if let Some(file) = folder.as_ref().map(|f| f.join(INTERFACE)) {
        settings::observe(cx, move |s, _| {
            if let Err(e) = presets::write_whole(&file, &s.to_pref()) {
                eprintln!("could not save the interface's settings: {e}");
            }
        })
        .detach();
    }
    cx.set_global(Shared { folder, opened: 0 });
    cx.set_global(Saves::default());
    menus::init(cx);
}

/// Open another window, a little below the one in front.
pub fn open_window(cx: &mut App) {
    let front = cx.active_window().or_else(|| cx.windows().last().copied());
    let bounds = front
        .and_then(|w| w.update(cx, |_, window, _| window.bounds()).ok())
        .map(|b| Bounds::new(b.origin + point(px(32.0), px(32.0)), b.size))
        .unwrap_or_else(|| Bounds::centered(None, size(px(SIZE[0]), px(SIZE[1])), cx));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(about::NAME.into()),
            ..Default::default()
        }),
        window_min_size: Some(size(px(480.0), px(360.0))),
        ..Default::default()
    };
    window_frame::open(options, cx, |window, cx| cx.new(|cx| Lab::new(window, cx)))
        .detach_and_log_err(cx);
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
pub struct Run {
    /// How far it has come, 0 to 1, and which side it is from.
    pub t: f32,
    pub from_second: bool,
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

pub struct Lab {
    backdrop: Entity<LivePicture>,
    layout: Entity<PanelLayout<LabPane>>,
    /// Has the keyboard while no control has: the keys go to what has it.
    focus: FocusHandle,
    /// Whether nothing in the window had it in the last frame.
    adrift: bool,
    /// Which of the panels that open and close are open.
    interface: bool,
    performance: bool,
    about: bool,
    shortcuts: bool,
    /// Where the styles are kept.
    folder: Option<PathBuf>,
    shelf: Shelf,
    styles: [Tuned; 2],
    /// Both styles after each change, to go back to.
    history: History<[Tuned; 2]>,
    /// What is typed as the name to save the style under.
    name: String,
    /// Which of the two is on show.
    slot: usize,
    /// How far each example is.
    pub runs: [Run; SCENES.len()],
    /// Whether they all move at once.
    in_step: bool,
    playing: bool,
    looping: bool,
    pub speed: f64,
    pub outlines: bool,
    /// When the last frame was.
    last: Option<Instant>,
    /// What each example drew last.
    pub heard: Rc<RefCell<[MorphFrame; HEARD.len()]>>,
    /// What the frames took.
    meter: Meter,
    /// The longest a frame took since the style was picked.
    worst: Duration,
    pub board: Board,
    /// The height of the stage in a tile, in points.
    pub tall: f32,
    /// The tab of the live example, and how long it has been on show.
    pub live: usize,
    live_s: f32,
    pub level: f64,
    pub left: f64,
    pub right: f64,
    pub on: bool,
    said: SharedString,
}

impl Lab {
    /// The bench as the last run left it. Call [`init`] once before.
    pub fn new(window: &mut Window, cx: &mut Context<Lab>) -> Lab {
        let shared = cx.global_mut::<Shared>();
        let folder = shared.folder.clone();
        let hue = f32::from(shared.opened) * 0.3;
        shared.opened = shared.opened.wrapping_add(1);
        let presets = folder.as_ref().map(|f| f.join("morph-lab").join("presets"));
        let (shelf, bad) = Shelf::open(presets);
        let said = match bad.is_empty() {
            true => SharedString::default(),
            false => format!("Not a preset: {}.", bad.join(", ")).into(),
        };
        cx.observe_global::<Saves>(|lab, cx| {
            lab.shelf.reload();
            cx.notify();
        })
        .detach();
        // the menus speak of the window in front
        cx.observe_window_activation(window, |_, _, cx| cx.notify())
            .detach();
        let hopf = Hopf::new().hue(hue).light(0.75);
        let drift = kept_drift(folder.as_deref());
        let backdrop = cx.new(|_| {
            let mut live = LivePicture::new(hopf).starting_at(20.0 + 90.0 * hue);
            live.set_speed(drift as f32);
            live
        });
        // the graphs go on while the clock stands still
        cx.observe(&backdrop, |lab, _, cx| {
            if lab.performance {
                cx.notify();
            }
        })
        .detach();
        let layout = PanelLayout::default().with_insets(Insets::uniform(theme::EDGE));
        let mut lab = Lab {
            backdrop,
            layout: cx.new(|_| layout),
            focus: cx.focus_handle(),
            adrift: true,
            interface: false,
            performance: false,
            about: false,
            shortcuts: false,
            history: History::new("Opened").merge_window(Duration::ZERO),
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
            meter: Meter::default(),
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
        };
        lab.set_up(&std::env::var("MORPH_LAB").unwrap_or_default(), cx);
        lab.name_it();
        lab.note();
        lab
    }

    fn set_up(&mut self, line: &str, cx: &mut Context<Self>) {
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
                "backdrop" => self.move_backdrop(value == "1", cx),
                "outlines" => self.outlines = value == "1",
                _ => {}
            }
        }
    }

    pub fn tuned(&mut self) -> &mut Tuned {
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
    fn save(&mut self, cx: &mut Context<Self>) {
        let tuned = self.tuned().clone();
        match self.shelf.save(&self.name, &tuned) {
            Ok(preset) => {
                let said = format!("Saved {}.", preset.from);
                self.take(preset);
                // `take` may have words of its own, if it could not keep it
                if self.said.is_empty() {
                    self.said = said.into();
                }
                cx.global_mut::<Saves>().0 += 1;
            }
            Err(why) => self.said = why.into(),
        }
    }

    /// Note the styles as they are, to go back to and for the next run.
    fn keep(&mut self) {
        self.note();
        self.write();
    }

    fn note(&mut self) {
        let styles = self.styles.clone();
        self.history
            .record(styles, |_| "Style".into(), Instant::now());
    }

    /// Write both styles down. The bench works as well without them, so a
    /// failure is only said.
    fn write(&mut self) {
        let Some(folder) = &self.folder else {
            return;
        };
        let text = format!("{}\n{}\n", self.styles[0].line(), self.styles[1].line());
        if let Err(e) = presets::write_whole(&folder.join(KEPT), &text) {
            self.said = format!("Could not save the styles: {e}").into();
        }
    }

    /// Go back a change, or make the one undone again.
    fn step(&mut self, back: bool) {
        let state = match back {
            true => self.history.undo(),
            false => self.history.redo(),
        };
        let Some(state) = state.cloned() else {
            return;
        };
        // show the one that changes
        if state[self.slot] == self.styles[self.slot] {
            self.slot = 1 - self.slot;
        }
        self.styles = state;
        self.said = SharedString::default();
        self.name_it();
        self.write();
    }

    /// Show style A or B.
    fn show_style(&mut self, slot: usize) {
        self.slot = slot;
        self.said = SharedString::default();
        self.name_it();
    }

    fn pick(&mut self, preset: usize) {
        if let Some(preset) = self.shelf.at(preset).cloned() {
            self.take(preset);
        }
    }

    /// The preset `by` places after the one on show, round and round.
    fn next_preset(&mut self, by: isize) {
        let from = self.tuned().from.clone();
        let count = self.shelf.names().len() as isize;
        let at = self.shelf.position(&from).unwrap_or(0) as isize;
        self.pick((at + by).rem_euclid(count.max(1)) as usize);
    }

    fn randomize(&mut self) {
        self.tuned().randomize(presets::roll);
        self.worst = Duration::ZERO;
        self.said = SharedString::default();
        self.keep();
    }

    fn reset(&mut self) {
        let tuned = self.tuned().clone();
        self.take(self.shelf.plain(&tuned));
    }

    fn copy_code(&mut self, cx: &mut Context<Self>) {
        let code = self.tuned().code();
        cx.write_to_clipboard(ClipboardItem::new_string(code));
        self.said = "Copied.".into();
    }

    fn play_or_pause(&mut self) {
        self.playing = !self.playing;
        if self.playing && !self.looping {
            // those that have ended would only stay there
            let ended = self.runs.iter_mut().filter(|r| r.t == r.end());
            ended.for_each(Run::set_off);
        }
    }

    fn reverse(&mut self) {
        for run in &mut self.runs {
            run.backward = !run.backward;
            run.rested = 0.0;
        }
        self.playing = true;
    }

    fn other_way(&mut self) {
        for run in &mut self.runs {
            run.from_second = !run.from_second;
        }
    }

    fn set_drift(&mut self, speed: f64, cx: &mut Context<Self>) {
        self.backdrop
            .update(cx, |live, _| live.set_speed(speed as f32));
    }

    /// Write the speed of the backdrop down for the next run.
    fn keep_drift(&mut self, cx: &App) {
        let Some(folder) = &self.folder else {
            return;
        };
        let text = format!("{:.3}\n", self.backdrop.read(cx).speed());
        if let Err(e) = presets::write_whole(&folder.join(DRIFT_FILE), &text) {
            self.said = format!("Could not save the backdrop's speed: {e}").into();
        }
    }

    /// How the picture behind the glass moves.
    fn drift(&mut self, cx: &mut Context<Self>) -> Div {
        let (moving, speed) = {
            let live = self.backdrop.read(cx);
            (live.running(), f64::from(live.speed()))
        };
        let [lo, hi] = DRIFT_RANGE;
        div()
            .flex()
            .flex_col()
            .gap(sizes(cx).space_m)
            .child(helped_switch(
                "backdrop-moving",
                BACKDROP_HELP,
                moving,
                cx.bind_with(|this: &mut Self, on, _, cx| this.move_backdrop(on, cx)),
                cx,
            ))
            .child(
                SliderRow::new(
                    "backdrop-speed",
                    DRIFT_HELP.label,
                    speed,
                    SliderSpec::new(lo, hi, |v| format!("{v:.2}x"))
                        .strict()
                        .with_default(DRIFT),
                )
                .on_change(cx.bind_with(|this: &mut Self, e: SliderEdit, _, cx| {
                    this.set_drift(e.value, cx);
                }))
                .on_change_end(
                    cx.bind_with(|this: &mut Self, _: SliderEdit, _, cx| this.keep_drift(cx)),
                )
                .help(DRIFT_HELP),
            )
    }

    fn move_backdrop(&mut self, on: bool, cx: &mut Context<Self>) {
        self.backdrop.update(cx, |live, cx| {
            live.set_running(on);
            cx.notify();
        });
    }

    /// Whether the panel with the controls is open, and not folded.
    fn controls_open(&self, cx: &App) -> bool {
        let layout = self.layout.read(cx);
        let group = layout.group_of(LabPane::Controls);
        group
            .and_then(|g| layout.group(g))
            .is_some_and(|g| !g.minimized)
    }

    fn fold_controls(&mut self, cx: &mut Context<Self>) {
        self.layout.update(cx, |layout, cx| {
            if let Some(group) = layout.group_of(LabPane::Controls) {
                layout.toggle_minimized(group);
                cx.notify();
            }
        });
    }

    /// Show `pane` over the one it shares a panel with.
    fn bring_forward(&mut self, pane: LabPane, cx: &mut Context<Self>) {
        self.layout.update(cx, |layout, cx| {
            layout.focus(pane);
            cx.notify();
        });
    }

    /// Save under the name typed, where it can be seen.
    fn save_from_menu(&mut self, cx: &mut Context<Self>) {
        if !self.controls_open(cx) {
            self.fold_controls(cx);
        }
        self.save(cx);
    }

    /// The folder for presets, made if it is not there yet.
    fn presets_folder(&mut self) -> Option<PathBuf> {
        let folder = self.shelf.folder()?.to_path_buf();
        if let Err(e) = std::fs::create_dir_all(&folder) {
            self.said = format!("Could not make {}: {e}", folder.display()).into();
            return None;
        }
        Some(folder)
    }

    fn show_presets(&mut self, cx: &mut Context<Self>) {
        if let Some(folder) = self.presets_folder() {
            cx.reveal_path(&folder);
        }
    }

    /// Ask for a preset's file and put its style on show.
    fn ask_to_open(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |lab, cx| {
            // dropped without an answer when the app quits
            let Ok(picked) = picked.await else {
                return;
            };
            // an error is a window that has closed
            let _ = lab.update(cx, |lab, cx| {
                match picked {
                    Ok(paths) => {
                        if let Some(file) = paths.and_then(|p| p.into_iter().next()) {
                            lab.open_file(&file);
                        }
                    }
                    Err(e) => lab.said = format!("Could not ask for a file: {e}").into(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Put the style of a preset's file on show. It is not among the
    /// presets until it is saved, under the name of the file.
    fn open_file(&mut self, file: &Path) {
        match Tuned::open(file) {
            Ok(mut tuned) => {
                let name = tuned.from.clone();
                tuned.from = self.shelf.plain(&tuned).from;
                self.take(tuned);
                self.said = format!("Opened {name}. Save keeps it.").into();
                self.name = name;
            }
            Err(why) => self.said = why.into(),
        }
    }

    /// Ask where to and write the style on show there as a preset.
    fn ask_to_save(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.presets_folder() else {
            return;
        };
        let name = match presets::tidy_name(&self.name) {
            name if name.is_empty() => format!("my-{}", self.tuned().from),
            name => name,
        };
        let picked = cx.prompt_for_new_path(&folder, Some(&format!("{name}.txt")));
        cx.spawn(async move |lab, cx| {
            let Ok(picked) = picked.await else {
                return;
            };
            let _ = lab.update(cx, |lab, cx| {
                match picked {
                    Ok(Some(file)) => lab.save_file(&file, cx),
                    Ok(None) => {}
                    Err(e) => lab.said = format!("Could not ask for a file: {e}").into(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Write the style on show to `file`. In the folder for presets it is
    /// saved as one.
    fn save_file(&mut self, file: &Path, cx: &mut Context<Self>) {
        if self.shelf.folder().is_some() && file.parent() == self.shelf.folder() {
            self.name = file
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            return self.save(cx);
        }
        self.said = match self.tuned().export(file) {
            Ok(()) => format!("Saved {}.", file.display()).into(),
            Err(why) => why.into(),
        };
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
    pub fn show_tab(&mut self, tab: usize) {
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

    /// What all the examples drew in the last frame, and how long their
    /// shapes took.
    fn drawn(&self) -> (Sample, Duration) {
        let heard = self.heard.borrow();
        let took: Duration = heard.iter().map(|f| f.took).sum();
        let sample = Sample {
            morphs: took.as_secs_f64() * 1e3,
            shapes: heard.iter().map(|f| f.shapes).sum(),
            points: heard.iter().map(|f| f.points).sum(),
            ..Sample::default()
        };
        (sample, took)
    }

    /// Note the frame that starts `now` for the graphs.
    fn measure(&mut self, now: Instant, cx: &App) {
        let (pictures, painted) = self.backdrop.read(cx).painted();
        let sample = Sample {
            backdrop: painted.as_secs_f64() * 1e3,
            pictures,
            ..self.drawn().0
        };
        self.meter.note(sample, now);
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
                cx.press(Self::play_or_pause),
                cx,
            ))
            .child(widgets::chip_button(
                "reverse",
                "Reverse",
                cx.press(Self::reverse),
                cx,
            ))
            .child(widgets::chip_button(
                "swap",
                "Other way",
                cx.press(Self::other_way),
                cx,
            ));
        let (drawn, took) = self.drawn();
        let (shapes, points) = (drawn.shapes, drawn.points);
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
            .child(div().flex().child(widgets::chip_button(
                "performance",
                if self.performance {
                    "Hide graphs"
                } else {
                    "Show graphs"
                },
                cx.press(|this: &mut Self| this.performance = !this.performance),
                cx,
            )))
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
                Segmented::new("slot", self.slot, &[(0, "Style A"), (1, "Style B")])
                    .on_change(cx.bind(|this: &mut Self, slot| this.show_style(slot))),
            )
            .child(widgets::choice_row(
                "preset",
                "Preset",
                picked,
                &presets,
                cx.bind(|this: &mut Self, i| this.pick(i)),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .gap(gap)
                    .child(widgets::primary_button(
                        "code",
                        "Copy as Rust",
                        cx.bind_with(|this: &mut Self, (), _, cx| this.copy_code(cx))
                            .pressed(),
                        cx,
                    ))
                    .child(widgets::chip_button(
                        "randomize",
                        "Randomize",
                        cx.press(Self::randomize),
                        cx,
                    ))
                    .child(widgets::chip_button(
                        "reset",
                        "Reset",
                        cx.press(Self::reset),
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(gap)
                    .capture_action(cx.listener(|this, _: &Enter, _, cx| {
                        this.save(cx);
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
                        cx.bind_with(|this: &mut Self, (), _, cx| this.save(cx))
                            .pressed(),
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
            .child(group("backdrop", "Backdrop").child(self.drift(cx)))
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

/// Have the lab answer `A`, from the menus or the keys.
fn answer<A: gpui_kit::Action>(
    root: Div,
    cx: &mut Context<Lab>,
    act: impl Fn(&mut Lab, &mut Window, &mut Context<Lab>) + 'static,
) -> Div {
    root.on_action(cx.listener(move |lab, _: &A, window, cx| {
        act(lab, window, cx);
        cx.notify();
    }))
}

impl Lab {
    /// `root` with what the menus and keys do in this window.
    fn answers(root: Div, cx: &mut Context<Self>) -> Div {
        let root = answer::<About>(root, cx, |lab, _, cx| {
            lab.about = !lab.about;
            lab.bring_forward(LabPane::About, cx);
        });
        let root = answer::<Shortcuts>(root, cx, |lab, _, cx| {
            lab.shortcuts = !lab.shortcuts;
            lab.bring_forward(LabPane::Shortcuts, cx);
        });
        let root = answer::<ToggleInterface>(root, cx, |lab, _, _| lab.interface = !lab.interface);
        // file
        let root = answer::<NewStyle>(root, cx, |lab, _, _| {
            // the first preset is the library's own style
            lab.pick(0);
            lab.said = "A new style.".into();
        });
        let root = answer::<OpenPreset>(root, cx, |lab, _, cx| lab.ask_to_open(cx));
        let root = answer::<SavePreset>(root, cx, |lab, _, cx| lab.save_from_menu(cx));
        let root = answer::<SavePresetAs>(root, cx, |lab, _, cx| lab.ask_to_save(cx));
        let root = answer::<ShowPresets>(root, cx, |lab, _, cx| lab.show_presets(cx));
        let root = answer::<CloseWindow>(root, cx, |_, window, _| window.remove_window());
        // edit
        let root = answer::<input::Undo>(root, cx, |lab, _, _| lab.step(true));
        let root = answer::<input::Redo>(root, cx, |lab, _, _| lab.step(false));
        let root = answer::<CopyAsRust>(root, cx, |lab, _, cx| lab.copy_code(cx));
        // view
        let root = answer::<ToggleControls>(root, cx, |lab, window, cx| {
            lab.fold_controls(cx);
            // or a text box in it would go on being typed into
            window.focus(&lab.focus, cx);
        });
        let root = answer::<TogglePerformance>(root, cx, |lab, _, _| {
            lab.performance = !lab.performance;
        });
        let root = answer::<ToggleOutlines>(root, cx, |lab, _, _| lab.outlines = !lab.outlines);
        let root = answer::<ToggleBackdrop>(root, cx, |lab, _, cx| {
            let on = lab.backdrop.read(cx).running();
            lab.move_backdrop(!on, cx);
        });
        let root = answer::<FullScreen>(root, cx, |_, window, _| window.toggle_fullscreen());
        // style
        let root = answer::<NextPreset>(root, cx, |lab, _, _| lab.next_preset(1));
        let root = answer::<PreviousPreset>(root, cx, |lab, _, _| lab.next_preset(-1));
        let root = answer::<Randomize>(root, cx, |lab, _, _| lab.randomize());
        let root = answer::<ResetStyle>(root, cx, |lab, _, _| lab.reset());
        let root = answer::<SwitchStyle>(root, cx, |lab, _, _| lab.show_style(1 - lab.slot));
        let root = root.on_action(cx.listener(|lab, PickPreset(name): &PickPreset, _, cx| {
            if let Some(i) = lab.shelf.position(name) {
                lab.pick(i);
                cx.notify();
            }
        }));
        // playback
        let root = answer::<PlayPause>(root, cx, |lab, _, _| lab.play_or_pause());
        let root = answer::<Reverse>(root, cx, |lab, _, _| lab.reverse());
        let root = answer::<OtherWay>(root, cx, |lab, _, _| lab.other_way());
        let root = answer::<ToggleLoop>(root, cx, |lab, _, _| lab.looping = !lab.looping);
        let root = answer::<ToggleInStep>(root, cx, |lab, _, _| lab.set_in_step(!lab.in_step));
        // window
        let root = answer::<Minimize>(root, cx, |_, window, _| window.minimize_window());
        answer::<Zoom>(root, cx, |_, window, _| window.zoom_window())
    }

    /// Take the keyboard when nothing in the window has it, as at the start
    /// or after a panel with a text box was closed. What was only just
    /// given it is not in the last frame yet, so it takes two.
    fn hold_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let adrift = !self.focus.contains_focused(window, cx);
        if adrift && self.adrift {
            window.focus(&self.focus, cx);
        } else if adrift {
            window.request_animation_frame();
        }
        self.adrift = adrift;
    }

    /// What the menus say about this window.
    fn marks(&mut self, cx: &App) -> Marks {
        Marks {
            controls: self.controls_open(cx),
            interface: self.interface,
            performance: self.performance,
            outlines: self.outlines,
            backdrop: self.backdrop.read(cx).running(),
            playing: self.playing,
            looping: self.looping,
            in_step: self.in_step,
            slot: self.slot,
            preset: self.tuned().from.clone(),
            presets: self.shelf.names(),
        }
    }
}

impl Render for Lab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let begun = Instant::now();
        self.measure(begun, cx);
        self.tick(window);
        self.hold_keyboard(window, cx);
        let marks = self.marks(cx);
        menus::show(marks, window, cx);
        // the menus are in the window where the system does not draw them
        let insets = Insets {
            top: theme::EDGE + menu_bar::height(cx),
            ..Insets::uniform(theme::EDGE)
        };
        if self.layout.read(cx).insets() != insets {
            self.layout.update(cx, |l, _| l.set_insets(insets));
        }
        let tiles = self.tiles(window, cx);
        let open = [
            (LabPane::Controls, true),
            (LabPane::Interface, self.interface),
            (LabPane::Performance, self.performance),
            (LabPane::About, self.about),
            (LabPane::Shortcuts, self.shortcuts),
        ];
        let visible: Vec<LabPane> = open.iter().filter(|p| p.1).map(|p| p.0).collect();
        let layout = self.layout.clone();
        let panels =
            Panels::new(&layout)
                .visible(&visible)
                .show(window, cx, |pane, cx| match pane {
                    LabPane::Controls => self.controls(cx),
                    LabPane::Interface => self.interface(cx),
                    LabPane::Performance => self
                        .meter
                        .panel(cx)
                        .on_close(cx.press(|lab: &mut Self| lab.performance = false)),
                    LabPane::About => {
                        about::about(cx).on_close(cx.press(|lab: &mut Self| lab.about = false))
                    }
                    LabPane::Shortcuts => {
                        about::keys(cx).on_close(cx.press(|lab: &mut Self| lab.shortcuts = false))
                    }
                });
        let root = app::root(cx)
            .track_focus(&self.focus)
            // a key bound to "anywhere but in a text box" needs a name here
            .key_context("MorphLab");
        Self::answers(root, cx)
            .child(self.backdrop.clone())
            .child(MenuBar::new("menus"))
            .child(tiles)
            .child(panels)
            .child(self.meter.stop(begun))
    }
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
            init(folder, cx);
        });
        let (lab, cx) = cx.add_window_view(|window, cx| {
            let mut lab = Lab::new(window, cx);
            lab.playing = false;
            lab
        });
        cx.simulate_resize(size(px(1400.0), px(900.0)));
        cx.run_until_parked();
        (lab, cx)
    }

    /// `keys` with the key this platform's shortcuts hold.
    fn held(keys: &str) -> String {
        let hold = if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        };
        format!("{hold}-{keys}")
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
        let next = cx.update(|window, cx| cx.new(|cx| Lab::new(window, cx)));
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
        cx.simulate_keystrokes(&held(","));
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
        cx.simulate_keystrokes(&held(","));
        cx.run_until_parked();
        assert!(!bench.read_with(cx, |l, _| l.interface));
    }

    #[gpui_kit::test]
    fn shift_and_an_arrow_go_through_the_presets_but_not_while_typing(cx: &mut TestAppContext) {
        let (bench, cx) = lab(None, cx);
        let from = |cx: &mut VisualTestContext| bench.update(cx, |l, _| l.tuned().from.clone());
        let names = bench.read_with(cx, |l, _| l.shelf.names());
        bench.update(cx, |l, _| l.pick(0));
        cx.simulate_keystrokes("shift-right shift-right");
        assert_eq!(from(cx), names[2]);
        // round and round
        cx.simulate_keystrokes("shift-left shift-left shift-left");
        assert_eq!(from(cx), *names.last().unwrap());
        cx.simulate_keystrokes("shift-right");
        assert_eq!(from(cx), names[0]);
        press("Name this style", cx);
        cx.simulate_input("ab c");
        cx.simulate_keystrokes("shift-left shift-left space");
        assert_eq!(from(cx), names[0]);
        bench.read_with(cx, |l, _| {
            assert!(!l.playing, "a space that is typed starts the clock");
            assert!(l.name.starts_with("ab"));
        });
    }

    #[gpui_kit::test]
    fn the_keys_fold_the_controls_and_switch_the_styles(cx: &mut TestAppContext) {
        let (bench, cx) = lab(None, cx);
        let open = |cx: &mut VisualTestContext| bench.read_with(cx, |l, cx| l.controls_open(cx));
        assert!(open(cx));
        cx.simulate_keystrokes(&held("e"));
        assert!(!open(cx));
        cx.simulate_keystrokes(&held("e"));
        assert!(open(cx));
        for slot in [1, 0] {
            cx.simulate_keystrokes(&held("t"));
            assert_eq!(bench.read_with(cx, |l, _| l.slot), slot);
        }
        for open in [true, false] {
            cx.simulate_keystrokes(&held("p"));
            cx.run_until_parked();
            assert_eq!(bench.read_with(cx, |l, _| l.performance), open);
        }
        // the text box that has the keyboard folds away with the panel
        press("Name this style", cx);
        cx.simulate_keystrokes(&held("e"));
        cx.simulate_keystrokes("space");
        assert!(bench.read_with(cx, |l, _| l.playing));
    }

    #[gpui_kit::test]
    fn changes_are_undone_in_the_style_they_were_made_in(cx: &mut TestAppContext) {
        let folder = Folder::new("undo");
        let (bench, cx) = lab(Some(folder.0.clone()), cx);
        let now =
            |cx: &mut VisualTestContext| bench.read_with(cx, |l, _| (l.slot, l.styles.clone()));
        let start = now(cx);
        cx.simulate_keystrokes(&held("r"));
        let thrown = now(cx);
        assert_ne!(start, thrown);
        cx.simulate_keystrokes("shift-right");
        cx.simulate_keystrokes(&held("t"));
        cx.simulate_keystrokes(&held("z"));
        // back to style A, where the change was
        assert_eq!(now(cx), thrown);
        cx.simulate_keystrokes(&held("z"));
        assert_eq!(now(cx), start);
        cx.simulate_keystrokes(&held("z"));
        assert_eq!(now(cx), start);
        cx.simulate_keystrokes(&held("shift-z"));
        assert_eq!(now(cx), thrown);
        // what is kept for the next run is what is on show
        let kept = std::fs::read_to_string(folder.0.join(KEPT)).unwrap();
        assert_eq!(kept.lines().next(), Some(thrown.1[0].line().as_str()));
    }

    #[gpui_kit::test]
    fn every_item_of_the_menus_does_something(cx: &mut TestAppContext) {
        fn actions(items: &[OwnedMenuItem], all: &mut Vec<(String, Box<dyn gpui_kit::Action>)>) {
            for item in items {
                match item {
                    OwnedMenuItem::Action { name, action, .. } => {
                        all.push((name.clone(), action.boxed_clone()));
                    }
                    OwnedMenuItem::Submenu(menu) => actions(&menu.items, all),
                    _ => {}
                }
            }
        }
        let (_, cx) = lab(None, cx);
        let mut all = Vec::new();
        for menu in menus::menus(&Marks {
            presets: vec!["rain".into()],
            ..Marks::default()
        }) {
            actions(&menu.owned().items, &mut all);
        }
        assert!(all.len() > 40);
        // a text box answers these three, while it has the keyboard
        press("Name this style", cx);
        for (name, action) in all {
            let answered = cx.update(|window, cx| window.is_action_available(&*action, cx));
            assert!(answered, "{name}");
        }
    }

    #[gpui_kit::test]
    fn a_preset_goes_out_to_a_file_and_comes_back(cx: &mut TestAppContext) {
        let folder = Folder::new("files");
        let (bench, cx) = lab(Some(folder.0.clone()), cx);
        let file = folder.0.join("elsewhere/My Drop.txt");
        bench.update(cx, |lab, cx| {
            lab.randomize();
            let style = lab.tuned().style;
            lab.save_file(&file, cx);
            lab.pick(0);
            lab.open_file(&file);
            assert_eq!(lab.styles[lab.slot].style, style, "{}", lab.said);
            // a preset only once it is saved
            assert_eq!(lab.shelf.position("my-drop"), None);
            lab.save(cx);
            assert!(lab.shelf.is_saved("my-drop"), "{}", lab.said);
            // what is not a preset changes nothing
            std::fs::write(&file, "hello").unwrap();
            lab.open_file(&file);
            assert_eq!(lab.tuned().style, style);
            assert!(lab.said.contains("not a preset"));
            lab.open_file(Path::new("/no/such/file.txt"));
            assert_eq!(lab.tuned().style, style);
        });
    }

    #[gpui_kit::test]
    fn a_new_window_has_a_backdrop_of_its_own_and_hears_of_new_presets(cx: &mut TestAppContext) {
        let folder = Folder::new("windows");
        let (bench, cx) = lab(Some(folder.0.clone()), cx);
        cx.simulate_keystrokes(&held("shift-n"));
        cx.run_until_parked();
        assert_eq!(cx.update(|_, cx| cx.windows().len()), 2);
        assert_eq!(cx.update(|_, cx| cx.global::<Shared>().opened), 2);
        let other = cx.update(|window, cx| cx.new(|cx| Lab::new(window, cx)));
        bench.update(cx, |lab, cx| {
            lab.name = "shared".into();
            lab.save(cx);
        });
        cx.run_until_parked();
        assert!(other.read_with(cx, |l, _| l.shelf.is_saved("shared")));
    }

    #[gpui_kit::test]
    fn the_backdrop_drifts_as_slowly_as_it_was_left(cx: &mut TestAppContext) {
        let folder = Folder::new("drift");
        let (bench, cx) = lab(Some(folder.0.clone()), cx);
        let speed = |lab: &Entity<Lab>, cx: &mut VisualTestContext| {
            lab.read_with(cx, |l, cx| l.backdrop.read(cx).speed())
        };
        assert_eq!(speed(&bench, cx), DRIFT as f32);
        bench.update(cx, |lab, cx| {
            lab.set_drift(0.4, cx);
            lab.keep_drift(cx);
        });
        let next = cx.update(|window, cx| cx.new(|cx| Lab::new(window, cx)));
        assert_eq!(speed(&next, cx), 0.4);
        for (text, kept) in [("fast", DRIFT), ("NaN", DRIFT), ("900", 1.0)] {
            std::fs::write(folder.0.join(DRIFT_FILE), text).unwrap();
            assert_eq!(kept_drift(Some(&folder.0)), kept, "{text}");
        }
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
        // the menu bar is in the window everywhere but on a Mac: try both there
        for bar in [false, true] {
            cx.update(|_, cx| menu_bar::show_on_macos(cx, bar));
            cx.run_until_parked();
            let top = theme::EDGE + cx.update(|_, cx| menu_bar::height(cx));
            let before = tiles(cx);
            // from edge to edge, under the panel too
            assert_eq!(before[0].origin, point(px(theme::EDGE), px(top)));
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
