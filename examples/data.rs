//! A table, a tree and the small controls: the results of a make-believe
//! modal analysis of a test rig.
//!
//! ```text
//! cargo run --example data
//! ```
//!
//! Try it:
//!
//! - click a column header of the table to sort by it, again to turn the
//!   order round, a third time for the model's own order
//! - drag the edge of a header to make a column wider
//! - click a row, then move with the arrow keys
//! - click a branch of the tree to open it; the arrow keys work there too
//! - fold the groups of the inspector away by their headings

mod common;

use std::rc::Rc;
use std::sync::Arc;

use gpui_glass::app;
use gpui_glass::app_layout::{Layout, Section};
use gpui_glass::controls::{checkbox_row, progress_row, Collapsing};
use gpui_glass::icons::Assets;
use gpui_glass::table::{Cell, Column, Table};
use gpui_glass::theme::pal;
use gpui_glass::tree::{Tree, TreeItem};
use gpui_glass::widgets;
use gpui_kit::*;

/// One vibration mode of the rig.
struct Mode {
    shape: &'static str,
    /// Hz.
    frequency: f64,
    /// Percent of critical damping.
    damping: f64,
    /// Share of the mass that moves with it, 0 to 1.
    mass: f64,
}

/// A few hundred modes: the first handful named, the rest numbered.
fn modes() -> Vec<Mode> {
    const NAMED: [&str; 8] = [
        "First bending",
        "First torsion",
        "Sway",
        "Second bending",
        "Arm flap",
        "Plate drum",
        "Second torsion",
        "Arm lag",
    ];
    (0..240)
        .map(|i| {
            let n = i as f64;
            // a spread that is plainly not in order of any one column
            let wobble = ((n * 12.9898).sin() * 43_758.547).fract().abs();
            Mode {
                shape: NAMED.get(i).copied().unwrap_or("Local"),
                frequency: 18.4 * (1.0 + n).powf(1.35) * (0.9 + 0.2 * wobble),
                damping: 0.4 + 2.6 * ((n * 0.37).sin() * 0.5 + 0.5),
                mass: (0.42 / (1.0 + n * 0.6)) * (0.6 + 0.8 * wobble),
            }
        })
        .collect()
}

struct Results {
    picture: Arc<RenderImage>,
    modes: Rc<Vec<Mode>>,
    /// The selected mode, as a row of `modes`.
    mode: Option<usize>,
    /// The selected part, by its id in the tree.
    part: Option<SharedString>,
    damping: bool,
    prestress: bool,
    lumped: bool,
    shot: common::Shot,
}

impl Results {
    fn new() -> Self {
        Results {
            picture: common::rings(),
            modes: Rc::new(modes()),
            mode: Some(3),
            part: Some("rig/arm/tip".into()),
            damping: true,
            prestress: false,
            lumped: true,
            shot: common::Shot::default(),
        }
    }

    /// A handler that stores a value in the view and redraws.
    fn set<T: 'static>(
        cx: &mut Context<Self>,
        f: impl Fn(&mut Results, T) + 'static,
    ) -> impl Fn(T, &mut Window, &mut App) + 'static {
        let view = cx.entity();
        move |value, _, cx| {
            view.update(cx, |results, cx| {
                f(results, value);
                cx.notify();
            })
        }
    }

    fn table(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let modes = self.modes.clone();
        let warn = pal().warn;
        Table::new("modes")
            .column(Column::new("#").width(52.0).right().sortable())
            .column(Column::new("Shape").width(150.0).sortable())
            .column(Column::new("Frequency").width(110.0).right().sortable())
            .column(Column::new("Damping").width(96.0).right().sortable())
            .column(Column::new("Mass").width(84.0).right().sortable())
            .rows(modes.len(), move |row, col| {
                let mode = &modes[row];
                match col {
                    0 => Cell::number(row as f64 + 1.0, format!("{}", row + 1)).muted(),
                    1 => Cell::text(mode.shape),
                    2 => Cell::number(mode.frequency, format!("{:.1} Hz", mode.frequency)),
                    3 => {
                        let cell = Cell::number(mode.damping, format!("{:.2} %", mode.damping));
                        // lightly damped modes are the ones to watch
                        if mode.damping < 0.6 {
                            cell.color(warn)
                        } else {
                            cell
                        }
                    }
                    _ => Cell::number(mode.mass, format!("{:.1} %", mode.mass * 100.0)),
                }
            })
            .selected(self.mode)
            .on_select(Self::set(cx, |results, row| results.mode = row))
            .striped()
            .fill()
    }

    fn tree(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // rebuilt from the model on every draw; the tree keeps what is
        // open by id
        let items = vec![
            TreeItem::new("rig", "Test rig")
                .expanded(true)
                .child(
                    TreeItem::new("rig/arm", "Arm")
                        .expanded(true)
                        .child(TreeItem::new("rig/arm/root", "Root fitting"))
                        .child(TreeItem::new("rig/arm/spar", "Spar"))
                        .child(TreeItem::new("rig/arm/tip", "Tip mass")),
                )
                .child(
                    TreeItem::new("rig/plate", "Base plate")
                        .child(TreeItem::new("rig/plate/skin", "Skin"))
                        .child(TreeItem::new("rig/plate/ribs", "Ribs")),
                )
                .child(TreeItem::new("rig/mounts", "Mounts").disabled(true)),
            TreeItem::new("sensors", "Sensors")
                .child(TreeItem::new("sensors/a1", "Accelerometer 1"))
                .child(TreeItem::new("sensors/a2", "Accelerometer 2"))
                .child(TreeItem::new("sensors/s1", "Strain gauge")),
        ];
        Tree::new("parts", items)
            .selected(self.part.clone())
            .on_select(Self::set(cx, |results, id| results.part = Some(id)))
            .detail(|entry| {
                let count = entry.item().children.len();
                (count > 0).then(|| format!("{count}").into())
            })
            .fill()
    }

    fn inspector(&self, cx: &mut Context<Self>) -> Div {
        let picked = self.mode.and_then(|row| Some((row, self.modes.get(row)?)));
        div()
            .flex()
            .flex_col()
            .child(
                Collapsing::new("solver", "Solver")
                    .child(checkbox_row(
                        "damping",
                        "Include damping",
                        self.damping,
                        Self::set(cx, |results, on| results.damping = on),
                    ))
                    .child(checkbox_row(
                        "prestress",
                        "Prestress from gravity",
                        self.prestress,
                        Self::set(cx, |results, on| results.prestress = on),
                    ))
                    .child(checkbox_row(
                        "lumped",
                        "Lumped mass",
                        self.lumped,
                        Self::set(cx, |results, on| results.lumped = on),
                    )),
            )
            .child(widgets::hairline())
            .child(
                Collapsing::new("run", "Run")
                    .detail("2 of 3")
                    .child(progress_row("mesh", "Mesh", 1.0).color(pal().live))
                    .child(progress_row("solve", "Eigenvalues", 0.62))
                    .child(progress_row("export", "Export", 0.0).text("waiting")),
            )
            .child(widgets::hairline())
            .child(
                Collapsing::new("mode", "Selected mode").child(match picked {
                    Some((row, mode)) => widgets::note(format!(
                        "Mode {} ({}) at {:.1} Hz, {:.2} % damping, moving {:.1} % of the mass.",
                        row + 1,
                        mode.shape,
                        mode.frequency,
                        mode.damping,
                        mode.mass * 100.0
                    )),
                    None => widgets::note("Click a row of the table."),
                }),
            )
            .child(widgets::hairline())
            .child(
                Collapsing::new("part", "Selected part")
                    .closed()
                    .child(widgets::note(match &self.part {
                        Some(id) => format!("Part id: {id}"),
                        None => "Click a row of the tree.".into(),
                    })),
            )
    }
}

impl Render for Results {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        let layout = Layout::row("app")
            .child(
                Section::new("model")
                    .title("Model")
                    .size(250.0)
                    .no_scroll()
                    .content(self.tree(cx)),
            )
            .child(
                Section::new("modes")
                    .title("Modes")
                    .no_scroll()
                    .content(self.table(cx)),
            )
            .child(
                Section::new("inspector")
                    .title("Inspector")
                    .size(280.0)
                    .content(self.inspector(cx)),
            );
        app::root()
            .child(common::scene(self.picture.clone(), common::PICTURE))
            .child(layout)
    }
}

fn main() {
    common::run(
        "gpui-glass: data",
        [1180.0, 640.0],
        Assets::new(),
        |_| {},
        |_, _| Results::new(),
    );
}
