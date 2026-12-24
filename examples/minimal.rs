//! The least an app needs: one glass panel over a picture, with two rows
//! in it. No panel layout: the panel is placed by hand and stays put.
//!
//! ```text
//! cargo run --example minimal
//! ```

mod common;

use std::sync::Arc;

use gpui_glass::bind::Bind;
use gpui_glass::glass::GlassPanel;
use gpui_glass::icons::Assets;
use gpui_glass::theme;
use gpui_glass::widgets::{self, SliderRow, SliderSpec};
use gpui_kit::*;

struct Minimal {
    /// The picture behind the panel, which the glass blurs.
    picture: Arc<RenderImage>,
    volume: f64,
    muted: bool,
    shot: common::Shot,
}

impl Render for Minimal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        // what debug mode's dump says of the app's state (kept only while
        // debug mode is on)
        gpui_glass::debug::record(cx, "volume", self.volume);
        gpui_glass::debug::record(cx, "muted", self.muted);
        // the rows show the view's values and report changes back to it:
        // `bind` makes the handler that stores one and redraws. The gap
        // between them is a size token, so it follows the density and the
        // interface scale
        let body = div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(
                SliderRow::new(
                    "volume",
                    "Volume",
                    self.volume,
                    SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0)).strict(),
                )
                .on_change(cx.bind_value(|m, v| m.volume = v)),
            )
            .child(widgets::switch_row(
                "muted",
                "Muted",
                self.muted,
                cx.bind(|m, on| m.muted = on),
                cx,
            ))
            .child(widgets::caption(
                if self.muted {
                    "Silent.".to_string()
                } else {
                    format!("Playing at {:.0}%.", self.volume * 100.0)
                },
                cx,
            ));
        common::root(cx)
            .child(common::scene(self.picture.clone(), common::PICTURE))
            .child(common::place(
                40.0,
                40.0,
                // `()` names the tabs of a panel that has none
                GlassPanel::<()>::new("sound", 260.0, "Sound").body(body),
            ))
    }
}

fn main() {
    common::run(
        "gpui-glass: minimal",
        [640.0, 400.0],
        Assets::new(),
        |_| {},
        |_, _| Minimal {
            picture: common::backdrop(),
            volume: 0.7,
            muted: false,
            shot: common::Shot::default(),
        },
    );
}
