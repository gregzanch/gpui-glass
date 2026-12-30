//! A panel whose controls turn into each other when its tab changes: three
//! buttons run together into one, a slider splits into two, the text box
//! moves to its new place and the dropdown, which has nothing to become,
//! fades away. The Motion panel beside it sets how long the change takes
//! and how sticky the shapes are.
//!
//! ```text
//! cargo run --example transition
//! ```

mod common;

use std::sync::Arc;

use gpui_glass::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tab {
    Edit,
    Share,
}

struct Transition {
    /// The picture behind the panels, which the glass blurs.
    picture: Arc<RenderImage>,
    tab: Tab,
    title: String,
    format: usize,
    level: f64,
    left: f64,
    right: f64,
    /// How long the change takes, in seconds.
    seconds: f64,
    /// How far two shapes still hold on to each other, in points.
    stretch: f64,
    said: SharedString,
    shot: common::Shot,
}

fn percent() -> SliderSpec {
    SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0)).strict()
}

impl Transition {
    /// What tab `tab` holds. During a change it is asked for both.
    fn body(&mut self, tab: Tab, cx: &mut Context<Self>) -> Div {
        let gap = sizes(cx).space_l;
        let page = div().flex().flex_col().gap(gap);
        let say = |words: &'static str, cx: &mut Context<Self>| {
            cx.press(move |this: &mut Self| this.said = words.into())
        };
        // the text box is on both tabs under one name, so it only moves
        let title = widgets::text_row(
            "title",
            "Title",
            &self.title,
            cx.bind(|this: &mut Self, text| this.title = text),
        )
        .morph_part("title");
        match tab {
            Tab::Edit => page
                .child(div().flex().gap(sizes(cx).space_m).children(
                    ["Copy", "Paste", "Clear"].map(|name| {
                        widgets::chip_button(name, name, say(name, cx), cx).morph_part(name)
                    }),
                ))
                .child(
                    SliderRow::new("level", "Level", self.level, percent())
                        .on_change(cx.bind_value(|this, v| this.level = v))
                        .morph_part("level"),
                )
                .child(title)
                .child(widgets::choice_row(
                    "format",
                    "Format",
                    self.format,
                    &["WAV", "FLAC", "MP3"].map(String::from),
                    cx.bind(|this: &mut Self, i| this.format = i),
                    cx,
                )),
            Tab::Share => page
                .child(
                    widgets::primary_button("share", "Share", say("Share", cx), cx)
                        .w_full()
                        .morph_part("share"),
                )
                .child(
                    SliderRow::new("left", "Left", self.left, percent())
                        .on_change(cx.bind_value(|this, v| this.left = v))
                        .morph_part("left"),
                )
                .child(
                    SliderRow::new("right", "Right", self.right, percent())
                        .on_change(cx.bind_value(|this, v| this.right = v))
                        .morph_part("right"),
                )
                .child(title),
        }
    }
}

impl Render for Transition {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        let body = ViewTransition::new("body", self.tab)
            .morph(["Copy", "Paste", "Clear"], ["share"])
            .morph(["level"], ["left", "right"])
            .seconds(self.seconds as f32)
            .stretch(self.stretch as f32)
            .view(cx.processor(|this, tab, _, cx| this.body(tab, cx)));
        let tabs = vec![(Tab::Edit, "Edit".into()), (Tab::Share, "Share".into())];
        let choose = cx.processor(|this: &mut Self, tab, _, cx| {
            this.tab = tab;
            cx.notify();
        });
        let panel = GlassPanel::new("clip", 280.0, "Clip")
            .tabs(tabs, Some(self.tab), choose)
            // the transition makes the change; the panel's own fade is off
            .fade_body(false)
            .body(body);
        let motion = div()
            .flex()
            .flex_col()
            .gap(sizes(cx).space_s)
            .child(
                SliderRow::new(
                    "seconds",
                    "Duration",
                    self.seconds,
                    SliderSpec::new(0.1, 4.0, |v| format!("{v:.2} s")).with_default(0.5),
                )
                .on_change(cx.bind_value(|this, v| this.seconds = v)),
            )
            .child(
                SliderRow::new(
                    "stretch",
                    "Stretch",
                    self.stretch,
                    SliderSpec::new(0.0, 80.0, |v| format!("{v:.0} pt")).with_default(28.0),
                )
                .on_change(cx.bind_value(|this, v| this.stretch = v)),
            )
            .child(widgets::caption(
                if self.said.is_empty() {
                    "Nothing pressed yet.".into()
                } else {
                    format!("Pressed {}.", self.said)
                },
                cx,
            ));
        common::root(cx)
            .child(common::scene(self.picture.clone(), common::PICTURE))
            .child(common::place(40.0, 40.0, panel))
            .child(common::place(
                380.0,
                40.0,
                GlassPanel::<()>::new("motion", 220.0, "Motion").body(motion),
            ))
    }
}

fn main() {
    common::run(
        "gpui-glass: transition",
        [680.0, 400.0],
        Assets::new(),
        |_| {},
        |_, _| Transition {
            picture: common::backdrop(),
            tab: Tab::Edit,
            title: "Morning take".into(),
            format: 0,
            level: 0.6,
            left: 0.35,
            right: 0.75,
            seconds: 0.5,
            stretch: 28.0,
            said: SharedString::default(),
            shot: common::Shot::default(),
        },
    );
}
