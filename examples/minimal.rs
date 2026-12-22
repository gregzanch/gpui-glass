//! The least an app needs: one glass panel over a picture, with two rows
//! in it. No panel layout: the panel is placed by hand and stays put.
//!
//! ```text
//! cargo run --example minimal
//! ```

mod common;

use std::sync::Arc;

use gpui_glass::glass::GlassPanel;
use gpui_glass::icons::Assets;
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
        // the rows show the view's values and report changes back to it
        let (volume, muted) = (cx.entity(), cx.entity());
        let body = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                SliderRow::new(
                    "volume",
                    "Volume",
                    self.volume,
                    SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0)).strict(),
                )
                .on_change(move |edit, _, cx| {
                    volume.update(cx, |m, cx| {
                        m.volume = edit.value;
                        cx.notify();
                    })
                }),
            )
            .child(widgets::switch_row(
                "muted",
                "Muted",
                self.muted,
                move |on, _, cx| {
                    muted.update(cx, |m, cx| {
                        m.muted = on;
                        cx.notify();
                    })
                },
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
            picture: common::rings(),
            volume: 0.7,
            muted: false,
            shot: common::Shot::default(),
        },
    );
}
