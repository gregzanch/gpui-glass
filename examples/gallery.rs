//! A small app drawn with gpui-glass: three glass panels over a picture,
//! laid out by a `PanelLayout` of the example's own panes, with the shared
//! rows inside them. The wiring between the layout and its panels is in
//! `examples/common/panels.rs`.
//!
//! ```text
//! cargo run -p gpui-glass --example gallery
//! ```
//!
//! Drag a panel by its header, drop it on another to tab them together (or
//! on its lower part to split it), drag a tab out, resize from the edges.
//! The Look panel changes the theme the whole window is drawn with.
//!
//! With the `test-support` feature, `GLASS_SCREENSHOT=<file.png>` saves a
//! picture of the window after a few frames and quits, for a check without
//! a screen (see `examples/common`):
//!
//! ```text
//! GLASS_SCREENSHOT=gallery.png cargo run -p gpui-glass --features test-support --example gallery
//! ```

mod common;

use std::sync::Arc;

use gpui_glass::color_picker::color_swatch;
use gpui_glass::glass::PanelLayout;
use gpui_glass::help::Help;
use gpui_glass::icons::{Assets, Glyph};
use gpui_glass::layout::{Anchor, Pane};
use gpui_glass::theme::{self, pal, ThemePreset};
use gpui_glass::widgets::{self, ButtonLook, NumberField, Segmented, SliderRow, SliderSpec};
use gpui_kit::*;

use common::panels::{self, Titled};

/// The example's panes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DemoPane {
    Controls,
    Look,
    About,
}

impl Pane for DemoPane {
    const FIXED: &'static [Self] = &[DemoPane::Controls, DemoPane::Look, DemoPane::About];

    fn width(self) -> f32 {
        match self {
            DemoPane::Controls | DemoPane::About => 280.0,
            DemoPane::Look => 300.0,
        }
    }

    fn key(self) -> Option<&'static str> {
        Some(match self {
            DemoPane::Controls => "controls",
            DemoPane::Look => "look",
            DemoPane::About => "about",
        })
    }

    fn default_groups() -> Vec<(Vec<Self>, Anchor)> {
        vec![
            (vec![DemoPane::Controls, DemoPane::About], Anchor::Left(0)),
            (vec![DemoPane::Look], Anchor::Right(0)),
        ]
    }
}

impl Titled for DemoPane {
    fn title(self) -> &'static str {
        match self {
            DemoPane::Controls => "Controls",
            DemoPane::Look => "Look",
            DemoPane::About => "About",
        }
    }
}

/// How the example's make-believe signal is shaped.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Sine,
    Pulse,
    Sweep,
}

const LEVEL_HELP: Help = Help {
    label: "Level",
    text: "How strong the signal is. Click the value to type one, or drag the rail.",
    page: "controls.html#level",
};

const RATE_HELP: Help = Help {
    label: "Rate",
    text: "Cycles per second, on a logarithmic rail from 1 Hz to 10 kHz.",
    page: "controls.html#rate",
};

struct Gallery {
    layout: Entity<PanelLayout<DemoPane>>,
    /// The picture behind the panels, which the glass blurs.
    picture: Arc<RenderImage>,
    level: f64,
    rate: f64,
    offset: f64,
    running: bool,
    shape: Shape,
    theme: ThemePreset,
    accent: [u8; 3],
    shot: common::Shot,
}

impl Gallery {
    fn new(cx: &mut Context<Self>) -> Self {
        Gallery {
            layout: cx.new(|_| PanelLayout::default()),
            picture: common::rings(),
            level: 0.6,
            rate: 440.0,
            offset: 12.5,
            running: true,
            shape: Shape::Sine,
            theme: ThemePreset::Midnight,
            accent: ThemePreset::Midnight.colors().get(theme::UiRole::Accent),
            shot: common::Shot::default(),
        }
    }

    /// Draw the window with `preset`'s colors.
    fn set_theme(&mut self, preset: ThemePreset, cx: &mut App) {
        self.theme = preset;
        let colors = preset.colors();
        self.accent = colors.get(theme::UiRole::Accent);
        let (palette, accent) = colors.palette();
        theme::update(|t| {
            t.palette = palette;
            t.accent = accent;
        });
        theme::apply_component_theme(cx);
    }

    /// The body of `pane`.
    fn body(&self, pane: DemoPane, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        // a handler that changes the example's state and redraws
        let set = move |f: fn(&mut Gallery, f64)| {
            let this = this.clone();
            move |v: f64, cx: &mut App| {
                this.update(cx, |g, cx| {
                    f(g, v);
                    cx.notify();
                })
            }
        };
        let column = div().flex().flex_col().gap(px(6.0));
        match pane {
            DemoPane::Controls => {
                let (level, rate, offset) = (
                    set(|g, v| g.level = v),
                    set(|g, v| g.rate = v),
                    set(|g, v| g.offset = v),
                );
                let (run, shape) = (cx.entity(), cx.entity());
                column
                    .child(widgets::eyebrow("Signal"))
                    .child(
                        SliderRow::new(
                            "level",
                            "Level",
                            self.level,
                            SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0))
                                .with_default(0.6)
                                .strict(),
                        )
                        .help(LEVEL_HELP)
                        .on_change(move |e, _, cx| level(e.value, cx)),
                    )
                    .child(
                        SliderRow::new(
                            "rate",
                            "Rate",
                            self.rate,
                            SliderSpec::new(1.0, 10_000.0, |v| format!("{v:.0} Hz"))
                                .log()
                                .with_default(440.0),
                        )
                        .help(RATE_HELP)
                        .on_change(move |e, _, cx| rate(e.value, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .h(px(30.0))
                            .child(widgets::field_label("Offset"))
                            .child(
                                div().w(px(120.0)).child(
                                    NumberField::new("offset", "Δ", self.offset, |v| {
                                        format!("{v:.1} mm")
                                    })
                                    .step(0.5)
                                    .on_change(move |e, _, cx| offset(e.value, cx)),
                                ),
                            ),
                    )
                    .child(widgets::hairline())
                    .child(widgets::switch_row(
                        "running",
                        "Running",
                        self.running,
                        move |on, _, cx| {
                            run.update(cx, |g, cx| {
                                g.running = on;
                                cx.notify();
                            })
                        },
                    ))
                    .child(
                        Segmented::new(
                            "shape",
                            self.shape,
                            &[
                                (Shape::Sine, "Sine"),
                                (Shape::Pulse, "Pulse"),
                                (Shape::Sweep, "Sweep"),
                            ],
                        )
                        .on_change(move |v, _, cx| {
                            shape.update(cx, |g, cx| {
                                g.shape = v;
                                cx.notify();
                            })
                        }),
                    )
                    .child(widgets::caption(format!(
                        "{:?} at {:.0} Hz, {:.0}% level, {}",
                        self.shape,
                        self.rate,
                        self.level * 100.0,
                        if self.running { "running" } else { "paused" }
                    )))
            }
            DemoPane::Look => {
                let tokens = theme::tokens();
                let themes = ThemePreset::ALL.map(|t| (t, t.name()));
                let (pick, accent, redraw) = (cx.entity(), cx.entity(), cx.entity());
                let redraw_blur = redraw.clone();
                column
                    .child(widgets::eyebrow("Theme"))
                    .child(
                        Segmented::new("theme", self.theme, &themes[..3]).on_change({
                            let pick = pick.clone();
                            move |v, _, cx| {
                                pick.update(cx, |g, cx| {
                                    g.set_theme(v, cx);
                                    cx.notify();
                                })
                            }
                        }),
                    )
                    .child(
                        Segmented::new("theme-more", self.theme, &themes[3..]).on_change(
                            move |v, _, cx| {
                                pick.update(cx, |g, cx| {
                                    g.set_theme(v, cx);
                                    cx.notify();
                                })
                            },
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .h(px(34.0))
                            .child(widgets::field_label("Accent"))
                            .child(color_swatch("accent", self.accent, move |rgb, _, cx| {
                                accent.update(cx, |g, cx| {
                                    g.accent = rgb;
                                    theme::update(|t| {
                                        t.accent = theme::rgb8(rgb[0], rgb[1], rgb[2])
                                    });
                                    theme::apply_component_theme(cx);
                                    cx.notify();
                                })
                            })),
                    )
                    .child(widgets::hairline())
                    .child(widgets::eyebrow("Glass"))
                    .child(
                        SliderRow::new(
                            "opacity",
                            "Panel opacity",
                            tokens.glass_opacity as f64,
                            SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0))
                                .with_default(theme::DEFAULT_GLASS_OPACITY as f64)
                                .strict(),
                        )
                        .on_change(move |e, _, cx| {
                            theme::update(|t| t.glass_opacity = e.value as f32);
                            theme::apply_component_theme(cx);
                            redraw.update(cx, |_, cx| cx.notify());
                        }),
                    )
                    .child(
                        SliderRow::new(
                            "blur",
                            "Frosted blur",
                            tokens.blur_radius as f64,
                            SliderSpec::new(0.0, 40.0, |v| format!("{v:.0} pt"))
                                .with_default(theme::DEFAULT_BLUR_RADIUS as f64),
                        )
                        .on_change(move |e, _, cx| {
                            theme::update(|t| t.blur_radius = e.value as f32);
                            redraw_blur.update(cx, |_, cx| cx.notify());
                        }),
                    )
            }
            DemoPane::About => column
                .child(widgets::note(
                    "Every panel here is a GlassPanel placed by a PanelLayout. \
                     Drag a header to move one, drop it on another to tab them \
                     together, or drag this tab out.",
                ))
                .child(widgets::hairline())
                .child(widgets::eyebrow("Icons"))
                .child(
                    div().flex().flex_wrap().gap(px(6.0)).children(
                        [
                            Glyph::Play,
                            Glyph::Pause,
                            Glyph::Stop,
                            Glyph::Reset,
                            Glyph::Eye,
                            Glyph::Lock,
                            Glyph::Camera,
                            Glyph::Gear,
                            Glyph::Search,
                            Glyph::Trash,
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, glyph)| {
                            widgets::icon_button(
                                ("glyph", i),
                                glyph,
                                30.0,
                                ButtonLook::Chip,
                                |_, _| {},
                            )
                        }),
                    ),
                ),
        }
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        let vp = window.viewport_size();
        let viewport = [f32::from(vp.width), f32::from(vp.height)];
        // which groups to draw and where; then each one's panel, with the
        // bodies of the panes it shows
        let panels: Vec<AnyElement> = panels::arrange(&self.layout, DemoPane::FIXED, viewport, cx)
            .into_iter()
            .map(|drawn| {
                let body = self.body(drawn.shown, cx).into_any_element();
                let lower = drawn.below.map(|p| self.body(p, cx).into_any_element());
                drawn.panel(&self.layout, DemoPane::FIXED, body, lower, cx)
            })
            .collect();
        let picture = self.picture.clone();
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(pal().ground)
            .font_family(theme::FONT)
            .text_color(pal().ink)
            // the scene: a picture filling the window, offered to the
            // frosted glass every frame
            .child(common::scene(picture, common::PICTURE))
            .children(panels)
            // panel drags follow the pointer anywhere in the window
            .child(panels::drags(self.layout.clone()))
    }
}

fn main() {
    common::run(
        "gpui-glass gallery",
        [1100.0, 700.0],
        Assets::new(),
        // a guide's address gives the help tooltips their `?` button
        |_| gpui_glass::help::set_docs_base("https://example.org/guide"),
        |_, cx| Gallery::new(cx),
    );
}
