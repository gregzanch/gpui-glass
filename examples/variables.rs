//! Workspace variables, and fields that use them.
//!
//! ```text
//! cargo run --example variables
//! ```
//!
//! - Variables: a list the whole app shares. Drag a number sideways to
//!   change it (Shift fine, Cmd/Ctrl coarse, Option/Alt in round numbers),
//!   double click any cell to type. A value can use the other variables.
//! - Speaker: sliders and number chips that hold `=expressions`. They
//!   cannot be dragged while they do, and follow the variables. Click one
//!   and type: names are offered, Tab takes the first, the arrows choose.
//!   A plain number makes it an ordinary slider again.
//!
//! The list is kept between runs in the file `GLASS_VARIABLES` names, if
//! it is set.

mod common;

use gpui_glass::bind::Bind;
use gpui_glass::glass::GlassPanel;
use gpui_glass::icons::Assets;
use gpui_glass::theme;
use gpui_glass::units::Unit;
use gpui_glass::variables::{self, Variables, VariablesPanel};
use gpui_glass::widgets::{self, NumberField, SliderEdit, SliderRow, SliderSpec};
use gpui_glass::window_frame;
use gpui_kit::*;

/// Names the file that keeps the list.
const FILE: &str = "GLASS_VARIABLES";

/// A value, and the expression that gives it if one was typed.
struct Kept {
    value: f64,
    expression: Option<String>,
}

impl Kept {
    /// The value is worked out from the expression when it is first drawn.
    fn from(expression: &str) -> Self {
        Kept {
            value: 0.0,
            expression: Some(expression.into()),
        }
    }

    fn store(&mut self, edit: SliderEdit) {
        edit.store(&mut self.value, &mut self.expression);
    }
}

struct Speaker {
    crossover: Kept,
    wavelength: Kept,
    diameter: Kept,
    gain: Kept,
    angle: Kept,
    shot: common::Shot,
    _saves: Subscription,
}

impl Speaker {
    fn new(cx: &mut Context<Self>) -> Self {
        let saves = variables::observe(cx, |list, _| {
            let Some(file) = std::env::var_os(FILE) else {
                return;
            };
            if let Err(e) = std::fs::write(&file, list.to_pref()) {
                eprintln!("{}: {e}", file.display());
            }
        });
        Speaker {
            crossover: Kept::from("=f * 1000"),
            wavelength: Kept::from("=c / (f * 1000)"),
            diameter: Kept::from("=max(d, 20 mm) * 2"),
            gain: Kept {
                value: 0.4,
                expression: None,
            },
            angle: Kept::from("=atan(d / 0.2 m)"),
            shot: common::Shot::default(),
            _saves: saves,
        }
    }

    fn fields(&self, cx: &mut Context<Self>) -> Div {
        let s = theme::sizes(cx);
        let chip = |label: &'static str, field: NumberField, cx: &App| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(s.space_l)
                .h(s.row_h)
                .child(widgets::field_label(label, cx))
                .child(div().w(theme::scaled(130.0, cx)).flex_none().child(field))
        };
        div()
            .flex()
            .flex_col()
            .gap(s.space_s)
            .child(
                SliderRow::new(
                    "crossover",
                    "Crossover",
                    self.crossover.value,
                    SliderSpec::with_unit(20.0, 100_000.0, Unit::HERTZ.auto()).log(),
                )
                .formula(self.crossover.expression.clone())
                .on_change(cx.bind(|w, e| w.crossover.store(e))),
            )
            .child(
                SliderRow::new(
                    "gain",
                    "Gain",
                    self.gain.value,
                    SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}")),
                )
                .formula(self.gain.expression.clone())
                .on_change(cx.bind(|w, e| w.gain.store(e))),
            )
            .child(
                SliderRow::new(
                    "angle",
                    "Half angle",
                    self.angle.value,
                    SliderSpec::with_unit(0.0, 90.0, Unit::DEGREE.decimals(1)),
                )
                .formula(self.angle.expression.clone())
                .on_change(cx.bind(|w, e| w.angle.store(e))),
            )
            .child(widgets::hairline(cx))
            .child(chip(
                "Wavelength",
                NumberField::with_unit("wavelength", "", self.wavelength.value, Unit::METER.auto())
                    .formula(self.wavelength.expression.clone())
                    .on_change(cx.bind(|w, e| w.wavelength.store(e))),
                cx,
            ))
            .child(chip(
                "Diameter",
                NumberField::with_unit("diameter", "", self.diameter.value, Unit::METER.auto())
                    .formula(self.diameter.expression.clone())
                    .on_change(cx.bind(|w, e| w.diameter.store(e))),
                cx,
            ))
            .child(widgets::note(
                "Click a value and type = to use the variables, or a number \
                 to have the slider back.",
                cx,
            ))
    }
}

impl Render for Speaker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        let room = f32::from(window_frame::content(window, cx).size.height) - 2.0 * theme::EDGE;
        let second = theme::EDGE + LIST + 2.0 * theme::PANEL_PAD + theme::GAP;
        let list = GlassPanel::<()>::new("variables-panel", LIST, "Variables")
            .max_height(room)
            .body(VariablesPanel::new("variables"));
        let fields = GlassPanel::<()>::new("speaker", FIELDS, "Speaker")
            .max_height(room)
            .body(self.fields(cx));
        common::root(cx)
            .child(common::place(theme::EDGE, theme::EDGE, list))
            .child(common::place(second, theme::EDGE, fields))
    }
}

/// Content widths of the two panels.
const LIST: f32 = 440.0;
const FIELDS: f32 = 280.0;

/// The list of the last run, or one to start from.
fn first_list() -> Variables {
    let saved = std::env::var_os(FILE)
        .and_then(|file| std::fs::read_to_string(file).ok())
        .and_then(|line| Variables::from_pref(&line));
    if let Some(list) = saved {
        return list;
    }
    let mut list = Variables::new();
    for (name, value, note) in [
        ("f", "32 Hz", "Lowest note"),
        ("c", "343 m/s", "Speed of sound in air at 20 degrees"),
        ("d", "6.5 in", "Cone diameter"),
        ("lowest", "c / f", "Wavelength of the lowest note"),
        ("area", "pi * (d / 2)^2", ""),
    ] {
        if let Err(e) = list.add(name, value, note) {
            eprintln!("{name}: {e}");
        }
    }
    list
}

fn main() {
    common::run(
        "gpui-glass: variables",
        [840.0, 440.0],
        Assets::new(),
        |cx| variables::change(cx, |list| *list = first_list()),
        |_, cx| Speaker::new(cx),
    );
}
