//! Every row a panel is built from, in three panels.
//!
//! ```text
//! cargo run --example widgets
//! ```
//!
//! - Numbers: sliders (linear, logarithmic, stepped, strict, with typed
//!   limits, with `=expressions`) and number chips. Drag a value sideways
//!   to scrub it (Shift fine, Cmd/Ctrl coarse, Option/Alt in round
//!   numbers), click it to type, Tab to the next one, double click a rail for its default.
//! - Choices: switches, segmented controls, dropdowns, buttons, a color.
//!   Tab stops at the segments (the arrow keys move the choice) and at
//!   each button (Enter or Space press it); the Enabled switch turns the
//!   small segments, the round buttons and the split button off.
//! - Text: one-line and multi-line boxes, captions, notes and help.
//!
//! The widgets keep no state: each shows the value it is given and reports
//! a change, and the view below stores it. `gpui_glass::bind::Bind` makes
//! each row's handler from the line that stores the value.

mod common;

use gpui_glass::bind::Bind;
use gpui_glass::color_picker::{color_swatch, hex_text};
use gpui_glass::glass::GlassPanel;
use gpui_glass::help::Help;
use gpui_glass::icons::{Assets, Glyph};
use gpui_glass::theme;
use gpui_glass::units::Unit;
use gpui_glass::widgets::{
    self, ButtonLook, NumberField, Pressable, Segmented, SliderEdit, SliderRow, SliderSpec,
    SplitButton,
};
use gpui_glass::window_frame;
use gpui_kit::*;

const GAIN_HELP: Help = Help {
    label: "Gain",
    text: "A slider's name can explain itself. With a guide address set, \
           the tooltip ends in a button that opens this page.",
    page: "widgets.html#gain",
};

const BLEND_HELP: Help = Help {
    label: "Blend",
    text: "How this layer is combined with the ones under it.",
    page: "widgets.html#blend",
};

const UNITS_HELP: Help = Help {
    label: "Units of the fields above",
    text: "A caption can carry help too.",
    page: "widgets.html#units",
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Align {
    Left,
    Center,
    Right,
}

struct Widgets {
    // numbers
    gain: f64,
    frequency: f64,
    count: f64,
    fraction: f64,
    reach: f64,
    width: f64,
    /// The `=expression` kept for `width`, if one was typed.
    width_expression: Option<String>,
    position: [f64; 3],
    angle: f64,
    length_m: f64,
    // choices
    enabled: bool,
    align: Align,
    blend: usize,
    quality: usize,
    preset: usize,
    tint: [u8; 3],
    snap: bool,
    presses: u32,
    merge_action: &'static str,
    // text
    name: String,
    notes: String,
    shot: common::Shot,
}

/// The options of the dropdown rows.
fn options(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

impl Widgets {
    fn new() -> Self {
        Widgets {
            gain: 0.5,
            frequency: 440.0,
            count: 8.0,
            fraction: 0.25,
            reach: 12.0,
            width: 6.0,
            width_expression: Some("= 2 * 3".into()),
            position: [12.5, -4.0, 0.0],
            angle: 45.0,
            length_m: 0.0125,
            enabled: true,
            align: Align::Center,
            blend: 0,
            quality: 1,
            preset: 2,
            tint: [0x4F, 0xD1, 0xE0],
            snap: false,
            presses: 0,
            merge_action: "Choose a merge action",
            name: "Layer 1".into(),
            notes: "Two lines\nof notes.".into(),
            shot: common::Shot::default(),
        }
    }

    fn numbers(&self, cx: &mut Context<Self>) -> Div {
        let axis = |i: usize, name: &'static str, cx: &mut Context<Self>| {
            div().flex_1().child(
                NumberField::new(("position", i), name, self.position[i], |v| {
                    format!("{v:.1}")
                })
                .prefix_color(theme::AXIS_COLORS[i])
                .step(0.1)
                .on_change(cx.bind_value(move |w, v| w.position[i] = v)),
            )
        };
        let chip = |label: &'static str, field: NumberField, cx: &App| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(theme::sizes(cx).space_l)
                .h(theme::sizes(cx).row_h)
                .child(widgets::field_label(label, cx))
                .child(div().w(theme::scaled(130.0, cx)).flex_none().child(field))
        };
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(widgets::eyebrow("Sliders", cx))
            .child(
                SliderRow::new(
                    "gain",
                    "Gain",
                    self.gain,
                    SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}")).with_default(0.5),
                )
                .help(GAIN_HELP)
                .on_change(cx.bind_value(|w, v| w.gain = v)),
            )
            .child(
                SliderRow::new(
                    "frequency",
                    "Logarithmic",
                    self.frequency,
                    // a unit writes the readout and reads "2 kHz" typed into it
                    SliderSpec::with_unit(20.0, 20_000.0, Unit::HERTZ.decimals(0))
                        .log()
                        .with_default(440.0),
                )
                .on_change(cx.bind_value(|w, v| w.frequency = v)),
            )
            .child(
                SliderRow::new(
                    "count",
                    "Stepped by 1",
                    self.count,
                    SliderSpec::new(1.0, 16.0, |v| format!("{v:.0}")).step(1.0),
                )
                .on_change(cx.bind_value(|w, v| w.count = v)),
            )
            .child(
                SliderRow::new(
                    "fraction",
                    "Strict: 0 to 100%",
                    self.fraction,
                    SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0)).strict(),
                )
                .on_change(cx.bind_value(|w, v| w.fraction = v)),
            )
            .child(
                SliderRow::new(
                    "reach",
                    "Typed up to 1000",
                    self.reach,
                    SliderSpec::with_unit(1.0, 40.0, Unit::METER.decimals(0)).limits(1.0, 1000.0),
                )
                .on_change(cx.bind_value(|w, v| w.reach = v)),
            )
            .child(
                SliderRow::new(
                    "width",
                    "Keeps =2*3+1",
                    self.width,
                    SliderSpec::new(0.0, 20.0, |v| format!("{v:.2}")),
                )
                // every row takes an expression; this one keeps it, which
                // holds the slider still until a number is typed
                .formula(self.width_expression.clone())
                .on_change(
                    cx.bind(|w, e: SliderEdit| e.store(&mut w.width, &mut w.width_expression)),
                ),
            )
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("Number chips", cx))
            .child(
                div()
                    .flex()
                    .gap(theme::sizes(cx).space_s)
                    .child(axis(0, "x", cx))
                    .child(axis(1, "y", cx))
                    .child(axis(2, "z", cx)),
            )
            .child(chip(
                "Angle, snaps to 45",
                NumberField::with_unit("angle", "", self.angle, Unit::DEGREE)
                    .range(-360.0, 360.0)
                    .step(0.5)
                    .snap(45.0)
                    .on_change(cx.bind_value(|w, v| w.angle = v)),
                cx,
            ))
            .child(chip(
                "Length, any unit typed",
                // the model holds meters; the chip picks the prefix it
                // shows and reads "12 cm", "0.5 in" or "40 um"
                NumberField::with_unit("length", "", self.length_m, Unit::METER.auto())
                    .drag_speed(1e-4)
                    .on_change(cx.bind_value(|w, v| w.length_m = v)),
                cx,
            ))
            .child(widgets::help_caption("units", UNITS_HELP, cx))
    }

    fn choices(&self, cx: &mut Context<Self>) -> Div {
        let blends = options(&["Normal", "Multiply", "Screen", "Overlay"]);
        let qualities = options(&["Draft", "Good", "Best"]);
        let presets = options(&[
            "Studio, three lights",
            "Overcast sky",
            "Golden hour, low sun",
            "Night, one lamp",
        ]);
        let glyphs = [Glyph::Play, Glyph::Pause, Glyph::Step, Glyph::Reset];
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_m)
            .child(widgets::eyebrow("Switch and segments", cx))
            .child(widgets::switch_row(
                "enabled",
                "Enabled",
                self.enabled,
                cx.bind(|w, on| w.enabled = on),
                cx,
            ))
            .child(
                Segmented::new(
                    "align",
                    self.align,
                    &[
                        (Align::Left, "Left"),
                        (Align::Center, "Center"),
                        (Align::Right, "Right"),
                    ],
                )
                .on_change(cx.bind(|w, v| w.align = v)),
            )
            .child(
                div().flex().child(
                    Segmented::new(
                        "align-compact",
                        self.align,
                        &[
                            (Align::Left, "L"),
                            (Align::Center, "C"),
                            (Align::Right, "R"),
                        ],
                    )
                    .compact()
                    .disabled(!self.enabled)
                    .height(26.0)
                    .on_change(cx.bind(|w, v| w.align = v)),
                ),
            )
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("Dropdowns", cx))
            .child(widgets::help_choice_row(
                "blend",
                BLEND_HELP,
                self.blend,
                &blends,
                cx.bind(|w, i| w.blend = i),
                cx,
            ))
            .child(widgets::choice_row(
                "quality",
                "Quality",
                self.quality,
                &qualities,
                cx.bind(|w, i| w.quality = i),
                cx,
            ))
            .child(widgets::choice_block(
                "preset",
                "Lighting preset",
                self.preset,
                &presets,
                cx.bind(|w, i| w.preset = i),
                cx,
            ))
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("Buttons and a color", cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::sizes(cx).space_s)
                    .children(glyphs.into_iter().enumerate().map(|(i, glyph)| {
                        widgets::icon_button(
                            ("transport", i),
                            glyph,
                            34.0,
                            // the white look marks the chosen one
                            if i == 0 {
                                ButtonLook::Selected
                            } else {
                                ButtonLook::Chip
                            },
                            cx.press(|w| w.presses += 1),
                            cx,
                        )
                        .disabled(!self.enabled)
                    }))
                    .child(widgets::toolbar_divider(cx))
                    .child(widgets::tool_button(
                        "snap",
                        Glyph::Crosshair,
                        self.snap,
                        cx.press(|w| w.snap = !w.snap),
                        cx,
                    ))
                    .child(widgets::chip_button(
                        "apply",
                        "Apply",
                        cx.press(|w| w.presses += 1),
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(theme::sizes(cx).control_h)
                    .child(widgets::field_label(
                        format!("Tint {}", hex_text(self.tint)),
                        cx,
                    ))
                    .child(color_swatch(
                        "tint",
                        self.tint,
                        cx.bind(|w, rgb| w.tint = rgb),
                    )),
            )
            .child(widgets::caption(
                format!("{} button presses so far.", self.presses),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::sizes(cx).space_m)
                    .child(
                        SplitButton::new("merge", "Merge", cx.press(|w| w.merge_action = "Merge"))
                            .item(
                                "Merge and delete branch",
                                cx.press(|w| w.merge_action = "Merge and delete branch"),
                            )
                            .item(
                                "Rebase and merge",
                                cx.press(|w| w.merge_action = "Rebase and merge"),
                            )
                            .item(
                                "Squash and merge",
                                cx.press(|w| w.merge_action = "Squash and merge"),
                            )
                            .disabled(!self.enabled),
                    )
                    .child(widgets::caption(self.merge_action, cx)),
            )
    }

    fn text(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_m)
            .child(widgets::eyebrow("Text boxes", cx))
            .child(
                widgets::text_row("name", "Name", &self.name, cx.bind(|w, t| w.name = t))
                    .placeholder("A name for this layer"),
            )
            .child(widgets::text_area_row(
                "notes",
                "Notes",
                &self.notes,
                3,
                cx.bind(|w, t| w.notes = t),
            ))
            .child(widgets::caption(
                format!(
                    "\"{}\", {} characters of notes.",
                    self.name,
                    self.notes.chars().count()
                ),
                cx,
            ))
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("Words", cx))
            .child(widgets::field_label("A row label, 13 px", cx))
            .child(widgets::caption("A caption, 11 px and muted.", cx))
            .child(widgets::note(
                "A note is a caption that runs to a few lines of explanation \
                 under the rows it is about.",
                cx,
            ))
            .child(widgets::warn_note("A warning takes the warning color.", cx))
            .child(widgets::help_label("blend-help", BLEND_HELP, cx))
    }
}

impl Render for Widgets {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        let room = f32::from(window_frame::content(window, cx).size.height) - 2.0 * theme::EDGE;
        let step = WIDTH + 2.0 * theme::PANEL_PAD + theme::GAP;
        let panel = |i: usize, title: &'static str, body: Div| {
            common::place(
                theme::EDGE + i as f32 * step,
                theme::EDGE,
                GlassPanel::<()>::new(title, WIDTH, title)
                    .max_height(room)
                    .body(body),
            )
        };
        let (numbers, choices, text) = (self.numbers(cx), self.choices(cx), self.text(cx));
        common::root(cx)
            .child(panel(0, "Numbers", numbers))
            .child(panel(1, "Choices", choices))
            .child(panel(2, "Text", text))
    }
}

/// Content width of each panel.
const WIDTH: f32 = 290.0;

fn main() {
    common::run(
        "gpui-glass: widgets",
        [1020.0, 720.0],
        Assets::new(),
        // with a guide's address, help tooltips end in a `?` button
        |_| gpui_glass::help::set_docs_base("https://example.org/guide"),
        |_, _| Widgets::new(),
    );
}
