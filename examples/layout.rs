//! An app's window in a few lines: a left panel, a middle split into top
//! and bottom, and a right panel.
//!
//! ```text
//! cargo run --example layout
//! ```
//!
//! `GlassApp` starts the app and opens the window; `Layout` tiles it.
//! Drag the gap between two sections to resize them; double click a gap
//! to put the sizes back. The viewport is a `plain` section: no card, so
//! the scene behind the window shows through it.
//!
//! The dragged sizes are kept in a `LayoutSizes`, whose one line of text
//! an app saves when a drag ends. The chip at the bottom of the viewport
//! shows that line; pass it back in `GLASS_LAYOUT_SIZES` to start from it:
//!
//! ```text
//! GLASS_LAYOUT_SIZES="1|app:files=300,inspector=290,middle=542" cargo run --example layout
//! ```

mod common;

use std::sync::Arc;

use gpui_glass::app;
use gpui_glass::app_layout::{Layout, Section};
use gpui_glass::icons::{Assets, Glyph};
use gpui_glass::theme::{self, pal, pt};
use gpui_glass::widgets::{self, ButtonLook, SliderEdit, SliderRow, SliderSpec};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

// the sizes the dividers were dragged to, which the app keeps and saves
use gpui_glass::app_layout::LayoutSizes;

/// The files of the make-believe project.
const FILES: [&str; 6] = [
    "scene.glb",
    "materials.json",
    "sky.hdr",
    "camera-path.csv",
    "notes.md",
    "render.toml",
];

struct Editor {
    /// The scene behind everything, which the glass blurs.
    picture: Arc<RenderImage>,
    file: usize,
    exposure: f64,
    roughness: f64,
    frame: f64,
    visible: bool,
    /// The sizes the sections were dragged to: what an app saves.
    sizes: Entity<LayoutSizes>,
    shot: common::Shot,
}

impl Editor {
    /// A handler that stores a value in the view and redraws.
    fn set<T: 'static>(
        cx: &mut Context<Self>,
        f: impl Fn(&mut Editor, T) + 'static,
    ) -> impl Fn(T, &mut Window, &mut App) + 'static {
        let view = cx.entity();
        move |value, _, cx| {
            view.update(cx, |editor, cx| {
                f(editor, value);
                cx.notify();
            })
        }
    }

    fn files(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .children(FILES.iter().enumerate().map(|(i, name)| {
                let chosen = i == self.file;
                let choose = Self::set(cx, move |editor, ()| editor.file = i);
                div()
                    .id(("file", i))
                    .h(px(30.0))
                    .px(px(10.0))
                    .flex()
                    .items_center()
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .text_size(pt(theme::TEXT_BODY))
                    .text_color(if chosen { p.ink } else { p.ink_2 })
                    .when(chosen, |d| d.bg(p.segment_on))
                    .when(!chosen, |d| d.hover(|s| s.bg(p.chip)))
                    .child(*name)
                    .on_click(move |_, window, cx| choose((), window, cx))
            }))
    }

    /// What floats over the scene in the viewport: the open file's name,
    /// and the line of sizes an app would save.
    fn viewport(&self, cx: &App) -> Div {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .justify_end()
            .gap(px(6.0))
            .p(px(4.0))
            .child(app_chip(format!(
                "{}  \u{b7}  frame {:.0}",
                FILES[self.file], self.frame
            )))
            .child(
                app_chip(format!(
                    "sizes to save  \u{b7}  {}",
                    self.sizes.read(cx).to_pref()
                ))
                // a long line stops at the viewport's edge
                .max_w_full()
                .overflow_hidden(),
            )
    }

    fn timeline(&self, cx: &mut Context<Self>) -> Div {
        div().flex().flex_col().gap(px(6.0)).child(
            SliderRow::new(
                "frame",
                "Frame",
                self.frame,
                SliderSpec::new(0.0, 240.0, |v| format!("{v:.0}"))
                    .step(1.0)
                    .strict(),
            )
            .on_change(Self::set(cx, |editor, e: SliderEdit| {
                editor.frame = e.value
            })),
        )
    }

    fn inspector(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(widgets::eyebrow(FILES[self.file]))
            .child(widgets::switch_row(
                "visible",
                "Visible",
                self.visible,
                Self::set(cx, |editor, on| editor.visible = on),
            ))
            .child(
                SliderRow::new(
                    "exposure",
                    "Exposure",
                    self.exposure,
                    SliderSpec::new(-2.0, 2.0, |v| format!("{v:+.1} EV")).with_default(0.0),
                )
                .on_change(Self::set(cx, |editor, e: SliderEdit| {
                    editor.exposure = e.value
                })),
            )
            .child(
                SliderRow::new(
                    "roughness",
                    "Roughness",
                    self.roughness,
                    SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}")).strict(),
                )
                .on_change(Self::set(cx, |editor, e: SliderEdit| {
                    editor.roughness = e.value
                })),
            )
            .child(widgets::hairline())
            .child(widgets::note(
                "Drag the gap beside or under a section to resize it. \
                 Double click a gap to put the sizes back.",
            ))
    }
}

/// A small dark chip for words over the scene.
fn app_chip(text: String) -> Div {
    let p = pal();
    div()
        .h(px(26.0))
        .px(px(10.0))
        .flex()
        .items_center()
        .rounded(px(13.0))
        .bg(p.float_chip)
        .border_1()
        .border_color(p.float_chip_stroke)
        .font_family(theme::FONT_MONO)
        .text_size(pt(theme::TEXT_SMALL))
        .text_color(p.ink_2)
        .child(text)
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        let add = widgets::icon_button("add", Glyph::Plus, 26.0, ButtonLook::Chip, |_, _| {});
        // the whole window: left, a middle split in two, right
        let layout = Layout::row("app")
            // the dragged sizes live in the app's `LayoutSizes`
            .sizes(&self.sizes)
            .child(
                Section::new("files")
                    .title("Files")
                    .actions(add)
                    .size(220.0)
                    .content(self.files(cx)),
            )
            .child(
                Layout::column("middle")
                    .child(Section::new("viewport").plain().content(self.viewport(cx)))
                    .child(
                        Section::new("timeline")
                            .title("Timeline")
                            .size(150.0)
                            .min(110.0)
                            .content(self.timeline(cx)),
                    ),
            )
            .child(
                Section::new("inspector")
                    .title("Inspector")
                    .size(290.0)
                    .max(420.0)
                    .content(self.inspector(cx)),
            );
        app::root()
            .child(common::scene(self.picture.clone(), common::PICTURE))
            .child(layout)
    }
}

fn main() {
    // `common::run` is `GlassApp::new(title).size(w, h).run(build)`, plus
    // the examples' screenshot mode
    common::run(
        "gpui-glass: layout",
        [1180.0, 720.0],
        Assets::new(),
        |_| {},
        |_, cx| Editor {
            // the line saved last time, here from the environment
            sizes: cx.new(|_| {
                std::env::var("GLASS_LAYOUT_SIZES")
                    .ok()
                    .and_then(|line| LayoutSizes::from_pref(&line))
                    .unwrap_or_default()
            }),
            picture: common::rings(),
            file: 0,
            exposure: 0.4,
            roughness: 0.35,
            frame: 48.0,
            visible: true,
            shot: common::Shot::default(),
        },
    );
}
