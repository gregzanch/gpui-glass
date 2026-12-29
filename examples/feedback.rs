//! Motion and feedback: a waveform player, the loaders, skeletons, badges
//! and an empty state, gradients, and an undo history, in three panels
//! that fold and switch tabs with the crate's motion.
//!
//! ```text
//! cargo run -p gpui-glass --example feedback
//! ```
//!
//! Press play and drag in the waveform. Right-click for looping, views
//! and zoom. Press Run to see work under way.
//! Minimize a panel, switch between the Clip and Loaders tabs, fold the
//! "While loading" group. Drag the level, then step back through History.
//!
//! The player makes no sound: a `PlayClock` stands in for an audio
//! backend. With the `test-support` feature, `GLASS_SCREENSHOT=<file.png>`
//! saves a picture with the clip part played and the work under way.
//! `GLASS_FEEDBACK_POSE` chooses what that picture catches: `loaders`
//! (the Loaders tab), `tab` (the switch to it, part way) or `fold` (the
//! Colors panel part way through minimizing).

mod common;

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_glass::bind::Bind;
use gpui_glass::controls::{progress_row, Collapsing};
use gpui_glass::feedback::{self, LoaderKind, Tone};
use gpui_glass::focus::Pressable;
use gpui_glass::glass::PanelLayout;
use gpui_glass::gradient::{gradient_bar, Gradient, GradientPreset};
use gpui_glass::history::{ago, History};
use gpui_glass::icons::{Assets, Glyph};
use gpui_glass::layout::{Anchor, Pane};
use gpui_glass::panels::{Panels, Titled};
use gpui_glass::player::{Peaks, PlayClock, Player};
use gpui_glass::theme::{self, pal, pt};
use gpui_glass::widgets::{self, Segmented, SliderRow, SliderSpec};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// The example's panes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DemoPane {
    Clip,
    Loaders,
    Colors,
    History,
}

impl Pane for DemoPane {
    const FIXED: &'static [Self] = &[
        DemoPane::Clip,
        DemoPane::Loaders,
        DemoPane::Colors,
        DemoPane::History,
    ];

    fn width(self) -> f32 {
        match self {
            DemoPane::Clip | DemoPane::Loaders => 340.0,
            DemoPane::Colors | DemoPane::History => 280.0,
        }
    }

    fn key(self) -> Option<&'static str> {
        Some(match self {
            DemoPane::Clip => "clip",
            DemoPane::Loaders => "loaders",
            DemoPane::Colors => "colors",
            DemoPane::History => "history",
        })
    }

    fn default_groups() -> Vec<(Vec<Self>, Anchor)> {
        vec![
            (vec![DemoPane::Clip, DemoPane::Loaders], Anchor::Left(0)),
            (vec![DemoPane::Colors], Anchor::Right(0)),
            (vec![DemoPane::History], Anchor::Right(1)),
        ]
    }
}

impl Titled for DemoPane {
    fn title(self) -> &'static str {
        match self {
            DemoPane::Clip => "Clip",
            DemoPane::Loaders => "Loaders",
            DemoPane::Colors => "Colors",
            DemoPane::History => "History",
        }
    }
}

/// The make-believe recordings: seconds and sample rate.
const CLIP_S: f64 = 12.0;
const RATE: f64 = 8000.0;
/// How long the make-believe work takes.
const WORK: Duration = Duration::from_secs(4);

/// A recording to draw: bursts of a tone that ring down, `bursts` of them.
fn recording(bursts: usize, pitch: f64) -> Vec<f32> {
    let count = (CLIP_S * RATE) as usize;
    let spacing = CLIP_S / bursts as f64;
    (0..count)
        .map(|index| {
            let t = index as f64 / RATE;
            let since = t % spacing;
            // each burst is a little different in strength
            let strength = 0.45 + 0.55 * ((t / spacing).floor() * 1.7).sin().abs();
            let ring = (-since * 3.2).exp() * strength;
            ((t * pitch * std::f64::consts::TAU).sin() * ring) as f32
        })
        .collect()
}

/// What the History pane steps through.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    /// The level, in whole percent.
    level: i32,
    preset: GradientPreset,
}

struct Demo {
    layout: Entity<PanelLayout<DemoPane>>,
    picture: Arc<RenderImage>,
    /// Two clips of which one is loaded at a time.
    clips: [(Rc<Peaks>, PlayClock); 2],
    loaded: usize,
    /// When the work was started, while it is under way.
    working_since: Option<Instant>,
    look: Look,
    history: History<Look>,
    shot: common::Shot,
    /// What a picture of the example should catch, and when it began.
    pose: Option<(String, Instant)>,
}

/// How long after the window opens a pose that shows motion begins. The
/// picture is taken about 1.4 s in (twenty frames and their pauses), so
/// this catches the motion part way; on a much slower or faster machine
/// it may catch the start or the end instead.
const POSE_AFTER: Duration = Duration::from_millis(1280);

impl Demo {
    fn new(cx: &mut Context<Self>) -> Self {
        let clip = |bursts, pitch| {
            (
                Rc::new(Peaks::of(&recording(bursts, pitch))),
                PlayClock::new(CLIP_S),
            )
        };
        let look = Look {
            level: 60,
            preset: GradientPreset::Thermal,
        };
        let now = Instant::now();
        let mut history = History::new("Opened");
        history.record(look, |_| String::new(), now);
        let mut demo = Demo {
            layout: cx.new(|_| PanelLayout::default()),
            picture: common::backdrop(),
            clips: [clip(9, 220.0), clip(5, 90.0)],
            loaded: 0,
            working_since: None,
            look,
            history,
            shot: common::Shot::default(),
            pose: None,
        };
        // a picture of the example shows it at work
        if std::env::var_os("GLASS_SCREENSHOT").is_some_and(|path| !path.is_empty()) {
            demo.clips[0].1.seek(CLIP_S * 0.42, now);
            demo.working_since = Some(now);
            demo.pose = std::env::var("GLASS_FEEDBACK_POSE")
                .ok()
                .map(|pose| (pose, now));
        }
        demo
    }

    /// Strike the pose a picture asked for, once its time has come.
    fn strike_pose(&mut self, cx: &mut Context<Self>) {
        let Some((pose, since)) = self.pose.take() else {
            return;
        };
        let moving = matches!(pose.as_str(), "tab" | "fold");
        if moving && since.elapsed() < POSE_AFTER {
            self.pose = Some((pose, since));
            return;
        }
        self.layout.update(cx, |layout, cx| {
            match pose.as_str() {
                "loaders" | "tab" => layout.focus(DemoPane::Loaders),
                "fold" => {
                    if let Some(group) = layout.group_of(DemoPane::Colors) {
                        layout.toggle_minimized(group);
                    }
                }
                _ => {}
            }
            cx.notify();
        });
    }

    /// Play or pause clip `index`; the other one stops.
    fn toggle_clip(&mut self, index: usize) {
        let now = Instant::now();
        if self.loaded != index {
            self.clips[self.loaded].1.stop();
            self.loaded = index;
        }
        self.clips[index].1.toggle(now);
    }

    fn seek_clip(&mut self, index: usize, seconds: f64) {
        if self.loaded != index {
            self.clips[self.loaded].1.stop();
            self.loaded = index;
        }
        self.clips[index].1.seek(seconds, Instant::now());
    }

    /// How far the work has come, 0 to 1, while it is under way.
    fn work_done(&mut self) -> Option<f32> {
        let since = self.working_since?;
        let done = since.elapsed().as_secs_f32() / WORK.as_secs_f32();
        if done >= 1.0 {
            self.working_since = None;
            return None;
        }
        Some(done)
    }

    /// Take note of the look after a change called `name`.
    fn changed(&mut self, name: &'static str) {
        self.history
            .record(self.look, |_| name.into(), Instant::now());
    }

    fn restore(&mut self, look: Option<Look>) {
        if let Some(look) = look {
            self.look = look;
        }
    }

    fn clip_pane(&self, cx: &mut Context<Self>) -> Div {
        let now = Instant::now();
        let mut column = div().flex().flex_col().gap(theme::scaled(14.0, cx));
        for (index, name) in ["Bursts", "Low bursts"].into_iter().enumerate() {
            let (peaks, clock) = &self.clips[index];
            let loaded = self.loaded == index;
            let player = Player::new(("clip", index), peaks, clock.duration_s())
                .position(clock.position_s(now))
                .playing(clock.is_playing(now))
                .looping(clock.looping())
                .on_loop(cx.bind(move |demo, repeat| {
                    demo.clips[index].1.set_looping(repeat, Instant::now())
                }))
                .loaded(loaded)
                .on_toggle(cx.press(move |demo| demo.toggle_clip(index)))
                .on_seek(cx.bind(move |demo, seconds| demo.seek_clip(index, seconds)))
                .on_stop(cx.press(move |demo| demo.clips[index].1.stop()));
            // the second clip in another color, as a secondary signal
            let player = if index == 1 {
                player.color(pal(cx).blue)
            } else {
                player
            };
            column = column.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme::sizes(cx).space_s)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(widgets::eyebrow(name, cx))
                            .children(clock.is_playing(now).then(|| {
                                feedback::live_badge(("live", index), "Playing", Tone::Good, cx)
                            })),
                    )
                    .child(player),
            );
        }
        column
    }

    fn loaders_pane(&mut self, cx: &mut Context<Self>) -> Div {
        let p = pal(cx);
        let done = self.work_done();
        let kinds = LoaderKind::ALL.into_iter().fold(
            div()
                .flex()
                .items_end()
                .justify_between()
                .px(theme::sizes(cx).space_s),
            |row, kind| {
                row.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(theme::sizes(cx).space_m)
                        .child(
                            div()
                                // room for the loader below at any density
                                .h(theme::scaled(28.0, cx))
                                .flex()
                                .items_center()
                                .child(feedback::Loader::new(kind.label(), kind).size(24.0)),
                        )
                        .child(widgets::caption(kind.label(), cx)),
                )
            },
        );
        let run = widgets::primary_button(
            "run",
            if done.is_some() { "Working" } else { "Run" },
            // a press while the work runs changes nothing
            cx.press(|demo| {
                demo.working_since.get_or_insert_with(Instant::now);
            }),
            cx,
        )
        .children(done.is_some().then(|| {
            feedback::spinner("run-spinner")
                .size(14.0)
                .color(theme::tokens(cx).primary_button_colors().1)
        }));
        let status = match done {
            Some(_) => feedback::badge("Running", Tone::Accent, cx),
            None => feedback::badge("Ready", Tone::Good, cx),
        };
        let result = match done {
            // while the work runs, the shape of what it will bring
            Some(done) => div()
                .flex()
                .flex_col()
                .gap(theme::sizes(cx).space_l)
                .child(progress_row("work", "Solving", done))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme::sizes(cx).space_l)
                        .child(feedback::skeleton("avatar").round(32.0))
                        .child(feedback::skeleton_lines("lines", 2)),
                )
                .child(feedback::skeleton("plot").height(48.0).radius(8.0)),
            None => div().child(
                feedback::empty_state("No result yet")
                    .detail("Press Run and the result shows here.")
                    .icon(Glyph::Play),
            ),
        };
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_xl)
            .child(kinds)
            .child(widgets::hairline(cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::sizes(cx).space_l)
                    .child(run)
                    .child(status)
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(pt(theme::TEXT_SMALL, cx))
                            .text_color(p.muted)
                            .child("4 s of work"),
                    ),
            )
            .child(result)
            .child(
                Collapsing::new("more", "While loading")
                    .closed()
                    .child(feedback::loading_row("files", "Reading the files", cx))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(theme::sizes(cx).space_s)
                            .child(feedback::badge("3 new", Tone::Neutral, cx))
                            .child(feedback::badge("Check units", Tone::Warn, cx))
                            .child(feedback::badge("Failed", Tone::Danger, cx)),
                    ),
            )
    }

    fn colors_pane(&self, cx: &mut Context<Self>) -> Div {
        let gradient = Gradient::preset(self.look.preset);
        let presets = GradientPreset::ALL.map(|preset| (preset, preset.label()));
        let pick = |demo: &mut Demo, preset| {
            demo.look.preset = preset;
            demo.changed("Gradient");
        };
        // the level, as the gradient colors it
        let swatch = gradient.rgba_at(f64::from(self.look.level) / 100.0);
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_m)
            .child(widgets::eyebrow("Gradient", cx))
            .child(
                Segmented::new("preset", self.look.preset, &presets[..3]).on_change(cx.bind(pick)),
            )
            .child(
                Segmented::new("preset-more", self.look.preset, &presets[3..])
                    .on_change(cx.bind(pick)),
            )
            .child(gradient_bar(&gradient).height(14.0))
            .child(widgets::caption(gradient.to_pref(), cx))
            .child(widgets::hairline(cx))
            .child(
                SliderRow::new(
                    "level",
                    "Level",
                    f64::from(self.look.level),
                    SliderSpec::new(0.0, 100.0, |v| format!("{v:.0}%"))
                        .step(1.0)
                        .with_default(60.0),
                )
                .on_change(cx.bind_value(|demo, value| {
                    demo.look.level = value.round() as i32;
                    demo.changed("Level");
                })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::sizes(cx).space_m)
                    .child(
                        div()
                            .size(theme::scaled(18.0, cx))
                            .rounded(theme::pt(5.0, cx))
                            .bg(swatch),
                    )
                    .child(widgets::caption("The level's color in the gradient", cx)),
            )
    }

    fn history_pane(&self, cx: &mut Context<Self>) -> Div {
        let p = pal(cx);
        let now = Instant::now();
        let step = |id: &'static str, label: &'static str, enabled: bool, redo: bool| {
            widgets::chip_button(
                id,
                label,
                cx.press(move |demo: &mut Demo| {
                    let look = if redo {
                        demo.history.redo().copied()
                    } else {
                        demo.history.undo().copied()
                    };
                    demo.restore(look);
                }),
                cx,
            )
            .disabled(!enabled)
        };
        let buttons = div()
            .flex()
            .gap(theme::sizes(cx).space_s)
            .child(step("undo", "Undo", self.history.can_undo(), false))
            .child(step("redo", "Redo", self.history.can_redo(), true));
        let at = self.history.at();
        // newest first, as a list of changes reads
        let entries = self
            .history
            .entries()
            .iter()
            .enumerate()
            .rev()
            .map(|(index, entry)| {
                let here = index == at;
                div()
                    .id(("entry", index))
                    .h(theme::sizes(cx).field_h)
                    .px(theme::sizes(cx).field_pad)
                    .flex()
                    .items_center()
                    .justify_between()
                    .rounded(theme::pt(6.0, cx))
                    .cursor_pointer()
                    .text_size(pt(theme::TEXT_SMALL, cx))
                    // what was undone is still there, fainter
                    .text_color(if index > at { p.faint } else { p.ink_2 })
                    .when(here, |d| d.bg(p.segment_on).text_color(p.ink))
                    .when(!here, |d| d.hover(|s| s.bg(p.chip_hover)))
                    .child(entry.label.clone())
                    .child(div().text_color(p.faint).child(ago(entry.when, now)))
                    .on_click(cx.listener(move |demo, _: &ClickEvent, _, cx| {
                        let look = demo.history.jump(index).copied();
                        demo.restore(look);
                        cx.notify();
                    }))
            });
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_m)
            .child(buttons)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme::sizes(cx).space_xxs)
                    .children(entries),
            )
    }
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        self.strike_pose(cx);
        let panels = Panels::new(&self.layout).show(window, cx, |pane, cx| match pane {
            DemoPane::Clip => self.clip_pane(cx),
            DemoPane::Loaders => self.loaders_pane(cx),
            DemoPane::Colors => self.colors_pane(cx),
            DemoPane::History => self.history_pane(cx),
        });
        let picture = self.picture.clone();
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(pal(cx).ground)
            .font_family(theme::FONT)
            .text_color(pal(cx).ink)
            .child(common::scene(picture, common::PICTURE))
            .child(panels)
    }
}

fn main() {
    common::run(
        "gpui-glass feedback",
        [1100.0, 760.0],
        Assets::new(),
        |_| {},
        |_, cx| Demo::new(cx),
    );
}
