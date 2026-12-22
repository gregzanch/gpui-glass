//! The interface's own settings: scale, colors, glass opacity and blur.
//!
//! ```text
//! cargo run --example settings
//! ```
//!
//! The Interface panel is an `InterfaceSettingsPanel`; everything it
//! changes redraws the whole window at once. Cmd (Ctrl off macOS) with
//! `+`, `-` and `0` steps and resets the scale from anywhere.
//!
//! The settings are part of the theme's tokens, one gpui global. This
//! example observes it and shows
//! the one line an app would write to its settings file; start it with
//! such a line in `GLASS_SETTINGS` to see it read back:
//!
//! ```text
//! GLASS_SETTINGS="1|scale=1.25 opacity=0.6 blur=24 accent=FF9D5C" cargo run --example settings
//! ```

mod common;

use std::sync::Arc;

use gpui_glass::glass::GlassPanel;
use gpui_glass::icons::Assets;
use gpui_glass::settings::{self, InterfaceSettings, InterfaceSettingsPanel};
use gpui_glass::theme;
use gpui_glass::widgets::{self, Segmented, SliderRow, SliderSpec};
use gpui_kit::*;

/// Content width of both panels at 100%, in points.
const PANEL_WIDTH: f32 = 290.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Quality {
    Draft,
    Good,
    Best,
}

struct SettingsDemo {
    picture: Arc<RenderImage>,
    /// The line an app would save, kept current by observing the look.
    saved: String,
    /// What the sample rows show, so there is something to look at.
    exposure: f64,
    quality: Quality,
    shot: common::Shot,
}

impl SettingsDemo {
    fn new(cx: &mut Context<Self>) -> Self {
        // every change to the look lands here: where an app saves the
        // settings (outside a view, `settings::observe` does the same)
        cx.observe_global::<theme::Tokens>(|demo, cx| {
            demo.saved = settings::get(cx).to_pref();
            cx.notify();
        })
        .detach();
        SettingsDemo {
            picture: common::rings(),
            saved: settings::get(cx).to_pref(),
            exposure: 0.4,
            quality: Quality::Good,
            shot: common::Shot::default(),
        }
    }

    /// Rows that show what the settings do to ordinary controls.
    fn sample(&self, cx: &mut Context<Self>) -> Div {
        let (exposure, quality) = (cx.entity(), cx.entity());
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(widgets::eyebrow("Sample rows", cx))
            .child(
                SliderRow::new(
                    "exposure",
                    "Exposure",
                    self.exposure,
                    SliderSpec::new(-2.0, 2.0, |v| format!("{v:+.1} EV")).with_default(0.0),
                )
                .on_change(move |edit, _, cx| {
                    exposure.update(cx, |demo, cx| {
                        demo.exposure = edit.value;
                        cx.notify();
                    })
                }),
            )
            .child(
                Segmented::new(
                    "quality",
                    self.quality,
                    &[
                        (Quality::Draft, "Draft"),
                        (Quality::Good, "Good"),
                        (Quality::Best, "Best"),
                    ],
                )
                .on_change(move |v, _, cx| {
                    quality.update(cx, |demo, cx| {
                        demo.quality = v;
                        cx.notify();
                    })
                }),
            )
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("Saved line", cx))
            .child(
                div()
                    .font_family(theme::FONT_MONO)
                    .text_size(theme::pt(theme::TEXT_SMALL, cx))
                    .text_color(theme::pal(cx).ink_2)
                    .child(self.saved.clone()),
            )
            .child(widgets::note(
                "One line of text: write it to your settings file and hand it \
                 to InterfaceSettings::from_pref at the next start.",
                cx,
            ))
    }
}

impl Render for SettingsDemo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        // panels widen with the scale, as `layout::pane_width` does for a
        // `PanelLayout`'s panes
        let width = PANEL_WIDTH * theme::tokens(cx).text_scale;
        let viewport = window.viewport_size();
        let room = f32::from(viewport.height) - 2.0 * theme::EDGE;
        let right = f32::from(viewport.width) - theme::EDGE - width - 2.0 * theme::PANEL_PAD;
        common::root(cx)
            .child(common::scene(self.picture.clone(), common::PICTURE))
            .child(common::place(
                theme::EDGE,
                theme::EDGE,
                GlassPanel::<()>::new("interface", width, "Interface")
                    .max_height(room)
                    .body(InterfaceSettingsPanel::new("interface-rows")),
            ))
            .child(common::place(
                right,
                theme::EDGE,
                GlassPanel::<()>::new("preview", width, "Preview")
                    .max_height(room)
                    .body(self.sample(cx)),
            ))
    }
}

fn main() {
    common::run(
        "gpui-glass: interface settings",
        [1040.0, 760.0],
        Assets::new(),
        |cx| {
            // the line saved last time, here from the environment
            let saved = std::env::var("GLASS_SETTINGS")
                .ok()
                .and_then(|line| InterfaceSettings::from_pref(&line))
                .unwrap_or_default();
            settings::init(cx, saved);
        },
        |_, cx| SettingsDemo::new(cx),
    );
}
