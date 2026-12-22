//! The pieces together: movable panels, a toolbar docked at the bottom
//! and the interface settings.
//!
//! ```text
//! cargo run --example workspace
//! ```
//!
//! - The toolbar reports where it was drawn and the layout keeps its
//!   panels clear of it (`Toolbar::on_bounds` into `PanelLayout::set_dock`):
//!   the Timeline panel sits on top of the bar and the side panels stop
//!   above it.
//! - The four buttons on the right of the bar show and hide panes; a
//!   hidden pane keeps its place in the layout.
//! - The Layout tab shows the two lines an app would save: the panel
//!   layout and the interface settings.
//! - Cmd/Ctrl with `+`, `-`, `0` scales the interface, panels included.
//!
//! The wiring between the layout and its panels is in
//! `examples/common/panels.rs`.

mod common;

use std::sync::Arc;

use gpui_glass::glass::PanelLayout;
use gpui_glass::icons::{Assets, Glyph};
use gpui_glass::layout::{Anchor, Pane};
use gpui_glass::settings::{self, InterfaceSettings, InterfaceSettingsPanel};
use gpui_glass::theme::{self, pal, pt};
use gpui_glass::toolbar::{ToolButton, Toolbar, ToolbarEdge};
use gpui_glass::widgets::{self, ButtonLook, Segmented, SliderEdit, SliderRow, SliderSpec};
use gpui_kit::*;

use common::panels::{self, Titled};

#[derive(Clone, Copy, Debug, PartialEq)]
enum WorkPane {
    Scene,
    Layout,
    Interface,
    Timeline,
}

impl Pane for WorkPane {
    const FIXED: &'static [Self] = &[
        WorkPane::Scene,
        WorkPane::Layout,
        WorkPane::Interface,
        WorkPane::Timeline,
    ];

    fn width(self) -> f32 {
        match self {
            WorkPane::Scene | WorkPane::Layout => 280.0,
            WorkPane::Interface => 290.0,
            WorkPane::Timeline => 460.0,
        }
    }

    fn key(self) -> Option<&'static str> {
        Some(match self {
            WorkPane::Scene => "scene",
            WorkPane::Layout => "layout",
            WorkPane::Interface => "interface",
            WorkPane::Timeline => "timeline",
        })
    }

    fn default_groups() -> Vec<(Vec<Self>, Anchor)> {
        vec![
            (vec![WorkPane::Scene, WorkPane::Layout], Anchor::Left(0)),
            (vec![WorkPane::Interface], Anchor::Right(0)),
            (vec![WorkPane::Timeline], Anchor::Bottom),
        ]
    }
}

impl Titled for WorkPane {
    fn title(self) -> &'static str {
        match self {
            WorkPane::Scene => "Scene",
            WorkPane::Layout => "Layout",
            WorkPane::Interface => "Interface",
            WorkPane::Timeline => "Timeline",
        }
    }
}

impl WorkPane {
    /// The pane's show/hide button on the toolbar.
    fn glyph(self) -> Glyph {
        match self {
            WorkPane::Scene => Glyph::Sliders,
            WorkPane::Layout => Glyph::Layers,
            WorkPane::Interface => Glyph::Gear,
            WorkPane::Timeline => Glyph::Ruler,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tool {
    Select,
    Move,
    Rotate,
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shading {
    Wire,
    Solid,
    Lit,
}

/// Frames on the timeline.
const FRAMES: f64 = 240.0;

struct Workspace {
    layout: Entity<PanelLayout<WorkPane>>,
    picture: Arc<RenderImage>,
    /// The panes showing; the toolbar's buttons take them in and out.
    visible: Vec<WorkPane>,
    tool: Tool,
    shading: Shading,
    exposure: f64,
    frame: f64,
    playing: bool,
    shot: common::Shot,
}

impl Workspace {
    fn new(cx: &mut Context<Self>) -> Self {
        // the layout line saved last time, here from the environment
        let layout = std::env::var("GLASS_LAYOUT")
            .ok()
            .and_then(|line| PanelLayout::from_pref(&line))
            .unwrap_or_default();
        Workspace {
            layout: cx.new(|_| layout),
            picture: common::rings(),
            visible: WorkPane::FIXED.to_vec(),
            tool: Tool::Select,
            shading: Shading::Lit,
            exposure: 0.0,
            frame: 48.0,
            playing: false,
            shot: common::Shot::default(),
        }
    }

    /// A handler that stores a value in the view and redraws.
    fn set<T: 'static>(
        cx: &mut Context<Self>,
        f: impl Fn(&mut Workspace, T) + 'static,
    ) -> impl Fn(T, &mut Window, &mut App) + 'static {
        let view = cx.entity();
        move |value, _, cx| {
            view.update(cx, |w, cx| {
                f(w, value);
                cx.notify();
            })
        }
    }

    /// The same, for a button: nothing to store but the press.
    fn press(
        cx: &mut Context<Self>,
        f: impl Fn(&mut Workspace) + 'static,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
        let set = Self::set(cx, move |w, ()| f(w));
        move |window, cx| set((), window, cx)
    }

    fn toggle_pane(&mut self, pane: WorkPane) {
        match self.visible.iter().position(|&p| p == pane) {
            Some(i) => {
                self.visible.remove(i);
            }
            None => self.visible.push(pane),
        }
    }

    fn body(&self, pane: WorkPane, cx: &mut Context<Self>) -> AnyElement {
        let column = div().flex().flex_col().gap(px(6.0));
        match pane {
            WorkPane::Scene => column
                .child(widgets::eyebrow("View", cx))
                .child(
                    Segmented::new(
                        "shading",
                        self.shading,
                        &[
                            (Shading::Wire, "Wire"),
                            (Shading::Solid, "Solid"),
                            (Shading::Lit, "Lit"),
                        ],
                    )
                    .on_change(Self::set(cx, |w, v| w.shading = v)),
                )
                .child(
                    SliderRow::new(
                        "exposure",
                        "Exposure",
                        self.exposure,
                        SliderSpec::new(-2.0, 2.0, |v| format!("{v:+.1} EV")).with_default(0.0),
                    )
                    .on_change(Self::set(cx, |w, e: SliderEdit| w.exposure = e.value)),
                )
                .child(widgets::note(
                    "Drag this panel by its header, drop it on another to tab \
                     them together, or drag a tab out.",
                    cx,
                )),
            WorkPane::Layout => {
                let layout = self.layout.clone();
                let line = |text: String| {
                    div()
                        .font_family(theme::FONT_MONO)
                        .text_size(pt(theme::TEXT_CAPTION, cx))
                        .text_color(pal(cx).ink_2)
                        .child(text)
                };
                column
                    .child(widgets::eyebrow("Saved layout", cx))
                    .child(line(self.layout.read(cx).to_pref()))
                    .child(widgets::eyebrow("Saved interface", cx))
                    .child(line(settings::get(cx).to_pref()))
                    .child(widgets::hairline(cx))
                    .child(div().flex().justify_end().child(widgets::chip_button(
                        "reset-layout",
                        "Reset the layout",
                        move |_, cx| {
                            layout.update(cx, |l, cx| {
                                *l = PanelLayout::default();
                                cx.notify();
                            })
                        },
                        cx,
                    )))
            }
            // the short form: a theme choice in place of the seven colors
            WorkPane::Interface => column.child(InterfaceSettingsPanel::new("ui").without_colors()),
            WorkPane::Timeline => column
                .child(
                    SliderRow::new(
                        "frame",
                        "Frame",
                        self.frame,
                        SliderSpec::new(0.0, FRAMES, |v| format!("{v:.0}"))
                            .step(1.0)
                            .strict(),
                    )
                    .on_change(Self::set(cx, |w, e: SliderEdit| w.frame = e.value)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(widgets::icon_button(
                            "rewind",
                            Glyph::Reset,
                            30.0,
                            ButtonLook::Chip,
                            Self::press(cx, |w| w.frame = 0.0),
                            cx,
                        ))
                        .child(widgets::icon_button(
                            "step",
                            Glyph::Step,
                            30.0,
                            ButtonLook::Chip,
                            Self::press(cx, |w| w.frame = (w.frame + 1.0).min(FRAMES)),
                            cx,
                        ))
                        .child(widgets::caption(
                            "Docked at the bottom: it rides on top of the toolbar.",
                            cx,
                        )),
                ),
        }
        .into_any_element()
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> Toolbar {
        let tools = [
            (Tool::Select, "Select", Glyph::Pointer),
            (Tool::Move, "Move", Glyph::Move),
            (Tool::Rotate, "Rotate", Glyph::Rotate),
            (Tool::Scale, "Scale", Glyph::Scale),
        ];
        let layout = self.layout.clone();
        Toolbar::new("toolbar")
            .edge(ToolbarEdge::Bottom)
            .tools(tools.map(|(tool, label, glyph)| {
                ToolButton::new(label, glyph)
                    .label(label)
                    .selected(self.tool == tool)
                    .on_click(Self::press(cx, move |w| w.tool = tool))
            }))
            .divider()
            .tool(
                ToolButton::new(
                    "play",
                    if self.playing {
                        Glyph::Pause
                    } else {
                        Glyph::Play
                    },
                )
                .label(if self.playing { "Pause" } else { "Play" })
                .toggled(self.playing)
                .on_click(Self::press(cx, |w| w.playing = !w.playing)),
            )
            .readout(format!("{:>3.0} / {FRAMES:.0}", self.frame))
            .divider()
            .tools(WorkPane::FIXED.iter().map(|&pane| {
                ToolButton::new(pane.title(), pane.glyph())
                    .label(format!("{} panel", pane.title()))
                    .toggled(self.visible.contains(&pane))
                    .on_click(Self::press(cx, move |w| w.toggle_pane(pane)))
            }))
            // where the bar is: the layout keeps its panels clear of it
            .on_bounds(move |bounds, cx| layout.update(cx, |l, _| l.set_dock(bounds)))
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        if self.playing {
            self.frame = (self.frame + 1.0) % (FRAMES + 1.0);
            window.request_animation_frame();
        }
        let vp = window.viewport_size();
        let viewport = [f32::from(vp.width), f32::from(vp.height)];
        let visible = self.visible.clone();
        let panels: Vec<AnyElement> = panels::arrange(&self.layout, &visible, viewport, cx)
            .into_iter()
            .map(|drawn| {
                let body = self.body(drawn.shown, cx);
                let lower = drawn.below.map(|pane| self.body(pane, cx));
                drawn.panel(&self.layout, &visible, body, lower, cx)
            })
            .collect();
        common::root(cx)
            .child(common::scene(self.picture.clone(), common::PICTURE))
            .children(panels)
            .child(self.toolbar(cx))
            .child(panels::drags(self.layout.clone()))
    }
}

fn main() {
    common::run(
        "gpui-glass: workspace",
        [1180.0, 760.0],
        Assets::new(),
        |cx| settings::init(cx, InterfaceSettings::default()),
        |_, cx| Workspace::new(cx),
    );
}
