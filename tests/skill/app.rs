use std::rc::Rc;

use gpui_glass::prelude::*;
use gpui_glass::table::Cell;

#[derive(Clone, Copy, PartialEq)]
enum Wave {
    Sine,
    Pulse,
}

struct Run {
    name: String,
    peak_db: f64,
}

/// The view: everything the window shows is a field here.
struct Main {
    cutoff: f64, // Hz
    wave: Wave,
    muted: bool,
    runs: Rc<Vec<Run>>, // shared with the table, not copied on every draw
    chosen: Option<usize>,
}

impl Main {
    fn new() -> Self {
        Main {
            cutoff: 1000.0,
            wave: Wave::Sine,
            muted: false,
            runs: Rc::new(Vec::new()),
            chosen: None,
        }
    }

    fn controls(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(
                SliderRow::new(
                    "cutoff",
                    "Cutoff",
                    self.cutoff,
                    SliderSpec::with_unit(20.0, 20_000.0, Unit::HERTZ)
                        .log()
                        .with_default(1000.0),
                )
                .on_change(cx.bind_value(|main, v| main.cutoff = v)),
            )
            .child(
                Segmented::new(
                    "wave",
                    self.wave,
                    &[(Wave::Sine, "Sine"), (Wave::Pulse, "Pulse")],
                )
                .on_change(cx.bind(|main, wave| main.wave = wave)),
            )
            .child(widgets::switch_row(
                "muted",
                "Muted",
                self.muted,
                cx.bind(|main, on| main.muted = on),
                cx,
            ))
            .child(widgets::chip_button(
                "reset",
                "Reset",
                cx.press(|main| main.cutoff = 1000.0),
                cx,
            ))
    }

    fn table(&self, cx: &mut Context<Self>) -> Table {
        let runs = self.runs.clone();
        Table::new("runs")
            .column(Column::new("Run").sortable())
            .column(Column::new("Peak").right().sortable())
            .rows(runs.len(), move |row, col| match col {
                0 => Cell::text(runs[row].name.clone()),
                _ => Cell::number(runs[row].peak_db, format!("{:.1} dB", runs[row].peak_db)),
            })
            .selected(self.chosen)
            .on_select(cx.bind(|main, row| main.chosen = row))
            .empty_text("No runs yet")
            .fill()
    }
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx).child(
            Layout::row("app")
                .child(
                    Section::new("controls")
                        .title("Controls")
                        .size(280.0)
                        .content(self.controls(cx)),
                )
                .child(
                    Section::new("runs")
                        .title("Runs")
                        .no_scroll() // the table scrolls itself
                        .content(self.table(cx)),
                ),
        )
    }
}

fn main() {
    GlassApp::new("Filter")
        .setup(|cx| settings::init(cx, InterfaceSettings::default()))
        .run(|_, _| Main::new());
}
