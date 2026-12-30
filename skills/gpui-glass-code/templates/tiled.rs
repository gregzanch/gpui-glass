//! A tiled window: controls at the left, a plot, values under it.
//!
//! The app is a weight on a spring. Keep the shape, replace the spring:
//! the numbered comments say what goes where.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_glass::app_layout::LayoutSizes;
use gpui_glass::prelude::*;

// 1. The domain: plain Rust, no gpui.

/// Seconds against millimeters: ready for a plot, and cheap to share.
type Curve = Rc<[[f64; 2]]>;

/// Where the weight is over time, and how far it can still swing.
fn swing(spring: &Spring) -> (Curve, Curve) {
    let turn = std::f64::consts::TAU * spring.rate;
    let times = || (0..=1000).map(|i| f64::from(i) * 0.005);
    let left = |t: f64| spring.reach * (-spring.damping * turn * t).exp();
    let wave = |t: f64| match spring.start {
        Start::Pulled => (turn * t).cos(),
        Start::Pushed => (turn * t).sin(),
    };
    (
        times().map(|t| [t, left(t) * wave(t)]).collect(),
        times().map(|t| [t, left(t)]).collect(),
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Start {
    Pulled,
    Pushed,
}

#[derive(Clone, PartialEq)]
struct Spring {
    rate: f64,    // Hz
    damping: f64, // 0..1
    reach: f64,   // mm
    start: Start,
}

const DEFAULT: Spring = Spring {
    rate: 1.0,
    damping: 0.05,
    reach: 20.0,
    start: Start::Pulled,
};

/// Names of the ready-made springs, and their rates in Hz.
const PRESETS: [(&str, f64); 3] = [("Clock", 1.0), ("Door", 0.4), ("Watch", 4.0)];

// 2. The view: everything the window shows is a field here.

struct Main {
    name: String,
    spring: Spring,
    envelope: bool,
    saved: Vec<String>,
    /// Worked out from `spring` in `solve`, never in `render`.
    points: Curve,
    fading: Curve,
    sizes: Entity<LayoutSizes>,
}

impl Main {
    /// `file` keeps the section sizes between runs. A test passes `None`.
    fn new(file: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let line = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
        let line = line.unwrap_or_default();
        let sizes = cx.new(|_| LayoutSizes::from_pref(line.trim()).unwrap_or_default());
        // `revision` changes when a drag ends, not on each step of it
        let mut stored = sizes.read(cx).revision();
        cx.observe(&sizes, move |_, sizes, cx| {
            let sizes = sizes.read(cx);
            if sizes.revision() != stored {
                stored = sizes.revision();
                if let Some(file) = &file {
                    if let Err(e) = std::fs::write(file, sizes.to_pref()) {
                        eprintln!("the layout was not saved: {e}");
                    }
                }
            }
        })
        .detach();

        let mut main = Main {
            name: String::new(),
            spring: DEFAULT,
            envelope: true,
            saved: Vec::new(),
            points: Rc::new([]),
            fading: Rc::new([]),
            sizes,
        };
        main.solve();
        main
    }

    /// Every handler that changes `spring` calls this.
    fn solve(&mut self) {
        (self.points, self.fading) = swing(&self.spring);
    }

    // 3. One method for each part of the window. It returns its own type.

    fn controls(&self, cx: &mut Context<Self>) -> Div {
        let spring = &self.spring;
        // a dropdown always shows one of its options
        let mut presets = vec!["Custom".to_string()];
        presets.extend(PRESETS.iter().map(|(name, _)| name.to_string()));
        let preset = PRESETS.iter().position(|(_, rate)| *rate == spring.rate);

        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(
                widgets::text_row(
                    "name",
                    "Name",
                    &self.name,
                    cx.bind(|main, text| main.name = text),
                )
                .placeholder("Untitled"),
            )
            .child(widgets::choice_row(
                "preset",
                "Preset",
                preset.map_or(0, |i| i + 1),
                &presets,
                cx.bind(|main, i: usize| {
                    if i > 0 {
                        main.spring.rate = PRESETS[i - 1].1;
                        main.solve();
                    }
                }),
                cx,
            ))
            .child(
                SliderRow::new(
                    "rate",
                    "Rate",
                    spring.rate,
                    SliderSpec::with_unit(0.1, 10.0, Unit::HERTZ)
                        .log()
                        .with_default(DEFAULT.rate),
                )
                .on_change(cx.bind_value(|main, v| {
                    main.spring.rate = v;
                    main.solve();
                })),
            )
            .child(
                // 0..1 in the model, shown as 0 to 100 %
                SliderRow::new(
                    "damping",
                    "Damping",
                    spring.damping,
                    SliderSpec::with_unit(0.0, 1.0, Unit::FRACTION_AS_PERCENT)
                        .with_default(DEFAULT.damping),
                )
                .on_change(cx.bind_value(|main, v| {
                    main.spring.damping = v;
                    main.solve();
                })),
            )
            .child(widgets::field_label("Reach", cx))
            .child(
                NumberField::with_unit("reach", "", spring.reach, Unit::new("mm").up_to(1))
                    .on_change(cx.bind_value(|main, v| {
                        main.spring.reach = v;
                        main.solve();
                    })),
            )
            .child(
                Segmented::new(
                    "start",
                    spring.start,
                    &[(Start::Pulled, "Pulled"), (Start::Pushed, "Pushed")],
                )
                .on_change(cx.bind(|main, start| {
                    main.spring.start = start;
                    main.solve();
                })),
            )
            .child(widgets::switch_row(
                "envelope",
                "Envelope",
                self.envelope,
                cx.bind(|main, on| main.envelope = on),
                cx,
            ))
            .child(
                // `.disabled` comes last
                widgets::primary_button(
                    "save",
                    "Save spring",
                    cx.press(|main| main.saved.push(main.name.clone())),
                    cx,
                )
                .disabled(self.name.trim().is_empty()),
            )
            .child(widgets::chip_button(
                "reset",
                "Reset",
                cx.press(|main| {
                    main.spring = DEFAULT;
                    main.solve();
                }),
                cx,
            ))
            .child(widgets::caption(format!("{} saved", self.saved.len()), cx))
    }

    fn plot(&self) -> Plot {
        let plot = Plot::new("swing")
            .series(Series::shared("Weight", self.points.clone()))
            .x_label("Time (s)")
            .y_label("Position (mm)")
            .fill();
        if self.envelope {
            plot.series(Series::shared("Envelope", self.fading.clone()).dashed())
        } else {
            plot
        }
    }

    fn values(&self, cx: &mut Context<Self>) -> Div {
        let lowest = self.points.iter().map(|p| p[1]).fold(0.0, f64::min);
        div()
            .flex()
            .flex_col()
            .child(readout(
                "Period",
                format!("{:.2} s", 1.0 / self.spring.rate),
                cx,
            ))
            .child(readout("Lowest point", format!("{lowest:.1} mm"), cx))
    }
}

/// A row of your own: a label and a value on one line, as tall as a switch
/// row. Its sizes and colors all come from the theme.
fn readout(label: &'static str, value: String, cx: &App) -> Div {
    let s = theme::sizes(cx);
    div()
        .h(s.row_h)
        .flex()
        .items_center()
        .justify_between()
        .gap(s.space_m)
        .child(widgets::field_label(label, cx))
        .child(
            div()
                .font_family(theme::FONT_MONO)
                .text_size(pt(theme::TEXT_BODY, cx))
                .text_color(pal(cx).ink)
                .child(value),
        )
}

// 4. The window: sections with fixed places, and dividers between them.

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // for the debug dump, which does not name the density itself
        gpui_glass::debug::record(cx, "density", settings::get(cx).density.key());
        app::root(cx).child(
            Layout::row("app")
                .sizes(&self.sizes) // on the outermost layout only
                .child(
                    Section::new("controls")
                        .title("Spring")
                        .size(300.0)
                        .content(self.controls(cx)),
                )
                .child(
                    Layout::column("right")
                        .child(
                            Section::new("plot")
                                .title("Swing")
                                .no_scroll() // what has `.fill()` needs this
                                .content(self.plot()),
                        )
                        .child(
                            Section::new("values")
                                .title("Values")
                                .size(140.0)
                                .content(self.values(cx)),
                        ),
                ),
        )
    }
}

/// The look at the start. Set the variable to check the app at another scale
/// and density: `GLASS_SETTINGS="1|scale=1.25 density=compact" cargo run`.
/// An app that saves the look falls back on its saved line instead.
fn look() -> InterfaceSettings {
    std::env::var("GLASS_SETTINGS")
        .ok()
        .and_then(|line| InterfaceSettings::from_pref(&line))
        .unwrap_or_default()
}

fn main() {
    let file = std::env::home_dir().map(|home| home.join(".my-app-layout"));
    GlassApp::new("Spring")
        .size(1100.0, 700.0)
        .setup(|cx| settings::init(cx, look()))
        .run(move |_, cx| Main::new(file, cx));
}

// 5. The tests press the controls in a window that is never shown.
// Run them with `cargo test --features test-support`.

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use gpui_kit::test::TestQueryExt;

    fn open(cx: &mut TestAppContext) -> (Entity<Main>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
        });
        let (view, cx) = cx.add_window_view(|_, cx| Main::new(None, cx));
        cx.run_until_parked();
        (view, cx)
    }

    /// Press the middle of what has this label.
    fn press(label: &str, cx: &mut VisualTestContext) {
        let at = cx.update(|window, _| window.find_by_label(label).bounds().center());
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn a_spring_is_saved_once_it_has_a_name(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        press("Save spring", cx);
        assert!(view.read_with(cx, |main, _| main.saved.is_empty()));

        press("Untitled", cx); // a text box goes by its placeholder
        cx.simulate_input("Gate");
        press("Save spring", cx);
        assert_eq!(view.read_with(cx, |main, _| main.saved.clone()), ["Gate"]);
    }

    #[gpui_kit::test]
    fn a_change_works_the_curve_out_again(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let first = |cx: &mut VisualTestContext| view.read_with(cx, |main, _| main.points[0][1]);
        assert_eq!(first(cx), 20.0);
        press("Pushed", cx);
        assert_eq!(first(cx), 0.0);
        press("Reset", cx);
        assert_eq!(first(cx), 20.0);
    }
}
