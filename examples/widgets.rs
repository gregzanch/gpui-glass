//! Every row a panel is built from, in three panels.
//!
//! ```text
//! cargo run --example widgets
//! ```
//!
//! - Numbers: sliders (linear, logarithmic, stepped, strict, with typed
//!   limits, with `=expressions`) and number chips. Drag a value sideways
//!   to scrub it (Shift fine, Cmd/Ctrl coarse), click it to type, Tab to
//!   the next one, double click a rail for its default.
//! - Choices: switches, segmented controls, dropdowns, buttons, a color.
//! - Text: one-line and multi-line boxes, captions, notes and help.
//!
//! The widgets keep no state: each shows the value it is given and reports
//! a change, and the view below stores it.

mod common;

use gpui_glass::color_picker::{color_swatch, hex_text};
use gpui_glass::glass::GlassPanel;
use gpui_glass::help::Help;
use gpui_glass::icons::{Assets, Glyph};
use gpui_glass::theme;
use gpui_glass::widgets::{
    self, ButtonLook, NumberField, Segmented, SliderEdit, SliderRow, SliderSpec,
};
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

/// The example's expression language: `=` then numbers joined by `+` and
/// `*`, products first. An app plugs its own in the same way.
fn evaluate(text: &str) -> Result<f64, String> {
    let body = text.trim().trim_start_matches('=');
    let number = |term: &str| {
        term.trim()
            .parse::<f64>()
            .map_err(|_| format!("\"{}\" is not a number", term.trim()))
    };
    body.split('+')
        .map(|product| product.split('*').map(number).product::<Result<f64, _>>())
        .sum()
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
            name: "Layer 1".into(),
            notes: "Two lines\nof notes.".into(),
            shot: common::Shot::default(),
        }
    }

    /// A handler that stores a value in the view and redraws.
    fn set<T: 'static>(
        cx: &mut Context<Self>,
        f: impl Fn(&mut Widgets, T) + 'static,
    ) -> impl Fn(T, &mut Window, &mut App) + 'static {
        let view = cx.entity();
        move |value, _, cx| {
            view.update(cx, |w, cx| {
                f(w, value);
                cx.notify();
            })
        }
    }

    fn numbers(&self, cx: &mut Context<Self>) -> Div {
        // a slider or chip reports a `SliderEdit`; most rows want its value
        let value = |cx: &mut Context<Self>, f: fn(&mut Widgets, f64)| {
            Self::set(cx, move |w, e: SliderEdit| f(w, e.value))
        };
        let axis = |i: usize, name: &'static str, cx: &mut Context<Self>| {
            div().flex_1().child(
                NumberField::new(("position", i), name, self.position[i], |v| {
                    format!("{v:.1}")
                })
                .prefix_color(theme::AXIS_COLORS[i])
                .step(0.1)
                .on_change(Self::set(cx, move |w, e: SliderEdit| {
                    w.position[i] = e.value
                })),
            )
        };
        let chip = |label: &'static str, field: NumberField, cx: &App| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .h(px(30.0))
                .child(widgets::field_label(label, cx))
                .child(div().w(px(130.0)).flex_none().child(field))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(widgets::eyebrow("Sliders", cx))
            .child(
                SliderRow::new(
                    "gain",
                    "Gain",
                    self.gain,
                    SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}")).with_default(0.5),
                )
                .help(GAIN_HELP)
                .on_change(value(cx, |w, v| w.gain = v)),
            )
            .child(
                SliderRow::new(
                    "frequency",
                    "Logarithmic",
                    self.frequency,
                    SliderSpec::new(20.0, 20_000.0, |v| format!("{v:.0} Hz"))
                        .log()
                        .with_default(440.0),
                )
                .on_change(value(cx, |w, v| w.frequency = v)),
            )
            .child(
                SliderRow::new(
                    "count",
                    "Stepped by 1",
                    self.count,
                    SliderSpec::new(1.0, 16.0, |v| format!("{v:.0}")).step(1.0),
                )
                .on_change(value(cx, |w, v| w.count = v)),
            )
            .child(
                SliderRow::new(
                    "fraction",
                    "Strict: 0 to 100%",
                    self.fraction,
                    SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0)).strict(),
                )
                .on_change(value(cx, |w, v| w.fraction = v)),
            )
            .child(
                SliderRow::new(
                    "reach",
                    "Typed up to 1000",
                    self.reach,
                    SliderSpec::new(1.0, 40.0, |v| format!("{v:.0} m")).limits(1.0, 1000.0),
                )
                .on_change(value(cx, |w, v| w.reach = v)),
            )
            .child(
                SliderRow::new(
                    "width",
                    "Takes =2*3+1",
                    self.width,
                    SliderSpec::new(0.0, 20.0, |v| format!("{v:.2}")),
                )
                .expression(self.width_expression.clone(), evaluate)
                .on_change(Self::set(cx, |w, e: SliderEdit| {
                    w.width = e.value;
                    // `Some(..)` replaces the kept expression, `None` leaves it
                    if let Some(expression) = e.expression {
                        w.width_expression = expression;
                    }
                })),
            )
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("Number chips", cx))
            .child(
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(axis(0, "x", cx))
                    .child(axis(1, "y", cx))
                    .child(axis(2, "z", cx)),
            )
            .child(chip(
                "Angle, snaps to 45",
                NumberField::new("angle", "", self.angle, widgets::degrees_text)
                    .range(-360.0, 360.0)
                    .step(0.5)
                    .snap(45.0)
                    .on_change(value(cx, |w, v| w.angle = v)),
                cx,
            ))
            .child(chip(
                "Length, SI prefixes",
                NumberField::new("length", "", self.length_m, |v| {
                    format!("{:.2} mm", v * 1e3)
                })
                .drag_speed(1e-4)
                .number_parser(widgets::parse_si_meters)
                .on_change(value(cx, |w, v| w.length_m = v)),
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
        let press = |cx: &mut Context<Self>| {
            let view = cx.entity();
            move |_: &mut Window, cx: &mut App| {
                view.update(cx, |w, cx| {
                    w.presses += 1;
                    cx.notify();
                })
            }
        };
        let snap = cx.entity();
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(widgets::eyebrow("Switch and segments", cx))
            .child(widgets::switch_row(
                "enabled",
                "Enabled",
                self.enabled,
                Self::set(cx, |w, on| w.enabled = on),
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
                .on_change(Self::set(cx, |w, v| w.align = v)),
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
                    .height(26.0)
                    .on_change(Self::set(cx, |w, v| w.align = v)),
                ),
            )
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("Dropdowns", cx))
            .child(widgets::help_choice_row(
                "blend",
                BLEND_HELP,
                self.blend,
                &blends,
                Self::set(cx, |w, i| w.blend = i),
                cx,
            ))
            .child(widgets::choice_row(
                "quality",
                "Quality",
                self.quality,
                &qualities,
                Self::set(cx, |w, i| w.quality = i),
                cx,
            ))
            .child(widgets::choice_block(
                "preset",
                "Lighting preset",
                self.preset,
                &presets,
                Self::set(cx, |w, i| w.preset = i),
                cx,
            ))
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("Buttons and a color", cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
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
                            press(cx),
                            cx,
                        )
                    }))
                    .child(widgets::toolbar_divider(cx))
                    .child(widgets::tool_button(
                        "snap",
                        Glyph::Crosshair,
                        self.snap,
                        move |_, cx| {
                            snap.update(cx, |w, cx| {
                                w.snap = !w.snap;
                                cx.notify();
                            })
                        },
                        cx,
                    ))
                    .child(widgets::chip_button("apply", "Apply", press(cx), cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(34.0))
                    .child(widgets::field_label(
                        format!("Tint {}", hex_text(self.tint)),
                        cx,
                    ))
                    .child(color_swatch(
                        "tint",
                        self.tint,
                        Self::set(cx, |w, rgb| w.tint = rgb),
                    )),
            )
            .child(widgets::caption(
                format!("{} button presses so far.", self.presses),
                cx,
            ))
    }

    fn text(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(widgets::eyebrow("Text boxes", cx))
            .child(
                widgets::text_row("name", "Name", &self.name, Self::set(cx, |w, t| w.name = t))
                    .placeholder("A name for this layer"),
            )
            .child(widgets::text_area_row(
                "notes",
                "Notes",
                &self.notes,
                3,
                Self::set(cx, |w, t| w.notes = t),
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
        let room = f32::from(window.viewport_size().height) - 2.0 * theme::EDGE;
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
