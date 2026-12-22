//! A small app drawn with gpui-glass: three glass panels over a picture,
//! laid out by a `PanelLayout` of the example's own panes, with the shared
//! rows inside them.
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
//! a screen:
//!
//! ```text
//! GLASS_SCREENSHOT=gallery.png cargo run -p gpui-glass --features test-support --example gallery
//! ```

use std::rc::Rc;
use std::sync::Arc;

use gpui_glass::color_picker::color_swatch;
use gpui_glass::frost::{self, Picture};
use gpui_glass::glass::{GlassPanel, GroupId, LowerSection, PanelLayout, Position};
use gpui_glass::help::Help;
use gpui_glass::icons::{Assets, Glyph};
use gpui_glass::layout::{Anchor, Pane, SPLIT_FRACTION, SPLIT_HEIGHT};
use gpui_glass::theme::{self, pal, ThemePreset};
use gpui_glass::widgets::{self, ButtonLook, NumberField, Segmented, SliderRow, SliderSpec};
use gpui_kit::*;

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

impl DemoPane {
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
    frames: u32,
}

/// Size of the background picture, in pixels.
const PICTURE: [u32; 2] = [640, 400];

/// Rings in two colors over a dark ground, as BGRA rows: something with
/// enough contrast to show through frosted glass.
fn rings() -> Arc<RenderImage> {
    let [w, h] = PICTURE;
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - w as f32 * 0.38;
            let dy = y as f32 - h as f32 * 0.55;
            let wave = ((dx * dx + dy * dy).sqrt() * 0.11).sin();
            // blue crests and rose troughs, kept dim so the panels lead
            let (r, g, b) = if wave > 0.0 {
                (0.20 * wave, 0.32 * wave, 0.62 * wave)
            } else {
                (-0.58 * wave, -0.24 * wave, -0.38 * wave)
            };
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
            bgra.extend_from_slice(&[byte(b), byte(g), byte(r), 255]);
        }
    }
    frost::image_from_bgra(w, h, bgra)
}

impl Gallery {
    fn new(cx: &mut Context<Self>) -> Self {
        Gallery {
            layout: cx.new(|_| PanelLayout::default()),
            picture: rings(),
            level: 0.6,
            rate: 440.0,
            offset: 12.5,
            running: true,
            shape: Shape::Sine,
            theme: ThemePreset::Midnight,
            accent: ThemePreset::Midnight.colors().get(theme::UiRole::Accent),
            frames: 0,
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

    /// The lower section of split group `g`, showing `below`.
    fn lower_section(
        &self,
        g: GroupId,
        below: DemoPane,
        cx: &mut Context<Self>,
    ) -> LowerSection<DemoPane> {
        let body = self.body(below, cx).into_any_element();
        let layout = self.layout.read(cx);
        let tabs = layout
            .visible_below(g, DemoPane::FIXED)
            .into_iter()
            .map(|p| (p, p.title().into()))
            .collect();
        let fraction = layout
            .group(g)
            .and_then(|group| group.split.as_ref())
            .map_or(SPLIT_FRACTION, |split| split.fraction);
        // a handler that changes the layout and redraws
        let change = |f: fn(&mut PanelLayout<DemoPane>, GroupId)| {
            let l = self.layout.clone();
            Rc::new(move |_: &mut Window, cx: &mut App| {
                l.update(cx, |l, cx| {
                    f(l, g);
                    cx.notify();
                })
            })
        };
        let (focus, press, divider) = (
            self.layout.clone(),
            self.layout.clone(),
            self.layout.clone(),
        );
        LowerSection {
            title: below.title().into(),
            tabs,
            active: below,
            body,
            actions: None,
            fraction,
            on_tab: Rc::new(move |pane, _, cx| {
                focus.update(cx, |l, cx| {
                    l.focus(pane);
                    cx.notify();
                })
            }),
            on_press: Rc::new(move |pane, at, _, cx| {
                press.update(cx, |l, _| l.press_tab(g, pane, at))
            }),
            on_unsplit: change(|l, g| l.unsplit(g)),
            on_close: None,
            on_divider: Rc::new(move |at, span, _, cx| {
                divider.update(cx, |l, _| l.begin_divider(g, at, span))
            }),
            on_divider_reset: change(|l, g| l.reset_divider(g)),
        }
    }

    /// Group `g`'s panel, showing `shown`.
    fn panel(&self, g: GroupId, shown: DemoPane, cx: &mut Context<Self>) -> GlassPanel<DemoPane> {
        let body = self.body(shown, cx);
        let below = self.layout.read(cx).shown_below(g, DemoPane::FIXED);
        let lower = below.map(|below| self.lower_section(g, below, cx));
        let layout = self.layout.read(cx);
        let id = SharedString::from(format!("panel-{}", g.0));
        let Some(group) = layout.group(g) else {
            return GlassPanel::new(id, 0.0, "");
        };
        let tabs: Vec<(DemoPane, SharedString)> = layout
            .visible_in(g, DemoPane::FIXED)
            .into_iter()
            .map(|p| (p, p.title().into()))
            .collect();
        let l = self.layout.clone();
        let mut panel = GlassPanel::new(id, layout.content_width(g, shown), shown.title())
            .minimized(group.minimized)
            // a split panel never resized still needs room for both sections
            .height(match &lower {
                Some(_) => group.height.or(Some(SPLIT_HEIGHT)),
                None => group.height,
            })
            .lower(lower)
            .drop_hint(
                layout
                    .merge_target()
                    .filter(|&(target, _)| target == g)
                    .map(|(_, kind)| kind),
            )
            .body(body)
            .on_minimize({
                let l = l.clone();
                move |_, cx| {
                    l.update(cx, |l, cx| {
                        l.toggle_minimized(g);
                        cx.notify();
                    })
                }
            })
            .on_drag_start({
                let l = l.clone();
                move |at, _, cx| l.update(cx, |l, _| l.begin_drag(g, at))
            })
            .on_bounds({
                let l = l.clone();
                move |b, natural, cx| {
                    l.update(cx, |l, _| {
                        l.set_bounds(g, b);
                        l.set_natural_height(g, natural);
                    })
                }
            })
            .on_resize({
                let l = l.clone();
                move |edges, at, _, cx| {
                    l.update(cx, |l, cx| {
                        l.begin_resize(g, edges, at);
                        cx.notify();
                    })
                }
            })
            .on_reset_size({
                let l = l.clone();
                move |edges, _, cx| {
                    l.update(cx, |l, cx| {
                        l.reset_size(g, edges);
                        cx.notify();
                    })
                }
            });
        if tabs.len() > 1 {
            let (focus, press) = (l.clone(), l);
            panel = panel
                .tabs(tabs, Some(shown), move |pane, _, cx| {
                    focus.update(cx, |l, cx| {
                        l.focus(pane);
                        cx.notify();
                    })
                })
                .on_tab_press(move |pane, at, _, cx| {
                    press.update(cx, |l, _| l.press_tab(g, pane, at))
                });
        }
        panel
    }

    /// The floating panels, back to front.
    fn panels(&self, viewport: [f32; 2], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let drawn: Vec<(GroupId, DemoPane)> = {
            let layout = self.layout.read(cx);
            layout
                .order
                .iter()
                .filter_map(|&g| layout.shown_pane(g, DemoPane::FIXED).map(|p| (g, p)))
                .collect()
        };
        self.layout.update(cx, |l, _| {
            l.set_drawn(drawn.iter().map(|&(g, _)| g).collect(), viewport)
        });
        let placements = self.layout.read(cx).arrange(&drawn, viewport);
        drawn
            .iter()
            .zip(&placements)
            .map(|(&(g, shown), &(_, placement))| {
                let panel = self.panel(g, shown, cx);
                let placed = match placement.position {
                    Position::Top { x, y } => div().absolute().left(px(x)).top(px(y)),
                    Position::Bottom { x, bottom } => {
                        div().absolute().left(px(x)).bottom(px(bottom))
                    }
                };
                placed
                    .child(panel.max_height(placement.max_height))
                    .into_any_element()
            })
            .collect()
    }

    /// `GLASS_SCREENSHOT`: after a few frames (the fonts are in and the
    /// backdrop is blurred), save the window and quit.
    fn screenshot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = std::env::var_os("GLASS_SCREENSHOT") else {
            return;
        };
        self.frames += 1;
        if self.frames < 90 {
            window.request_animation_frame();
            return;
        }
        #[cfg(feature = "test-support")]
        {
            let saved = window
                .render_to_image()
                .map_err(|e| e.to_string())
                .and_then(|image| image.save(&path).map_err(|e| e.to_string()));
            if let Err(e) = saved {
                eprintln!("cannot write {}: {e}", path.to_string_lossy());
            }
        }
        #[cfg(not(feature = "test-support"))]
        eprintln!(
            "GLASS_SCREENSHOT needs --features test-support; {} was not written",
            path.to_string_lossy()
        );
        cx.quit();
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.screenshot(window, cx);
        let vp = window.viewport_size();
        let viewport = [f32::from(vp.width), f32::from(vp.height)];
        let panels = self.panels(viewport, cx);
        let picture = self.picture.clone();
        let layout = self.layout.clone();
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(pal().ground)
            .font_family(theme::FONT)
            .text_color(pal().ink)
            // the scene: a picture filling the window, offered to the
            // frosted glass every frame
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        let _ = window.paint_image(
                            bounds,
                            bounds,
                            Corners::default(),
                            picture.clone(),
                            0,
                            false,
                        );
                        frost::offer(
                            window,
                            cx,
                            Some(Picture {
                                image: &picture,
                                size: PICTURE,
                            }),
                            bounds,
                        );
                    },
                )
                .absolute()
                .inset_0(),
            )
            .children(panels)
            // panel drags follow the pointer anywhere in the window
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let l = layout.clone();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                            if phase == DispatchPhase::Bubble && l.read(cx).dragging() {
                                let vp = window.viewport_size();
                                let vp = [f32::from(vp.width), f32::from(vp.height)];
                                let at = [f32::from(e.position.x), f32::from(e.position.y)];
                                l.update(cx, |l, cx| {
                                    l.drag_to(at, vp);
                                    cx.notify();
                                });
                            }
                        });
                        let l = layout.clone();
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture {
                                l.update(cx, |l, cx| {
                                    l.end_drag();
                                    cx.notify();
                                });
                            }
                        });
                    },
                )
                .absolute()
                .inset_0(),
            )
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(Assets::new())
        .run(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
            // a guide's address gives the help tooltips their `?` button
            gpui_glass::help::set_docs_base("https://example.org/guide");

            let size = size(px(1100.0), px(700.0));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size, cx))),
                titlebar: Some(TitlebarOptions {
                    title: Some("gpui-glass gallery".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            if let Err(e) = gpui_kit::open_window(options, cx, |_, cx| cx.new(Gallery::new)) {
                eprintln!("cannot open the window: {e}");
                cx.quit();
                return;
            }
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
        });
}
