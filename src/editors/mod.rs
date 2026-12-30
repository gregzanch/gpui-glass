//! Direct manipulation editors. Positions on a node or curve canvas use
//! normalized coordinates, so the model is independent of window size.
use gpui_kit::*;

use crate::corners::{Skin, Skinned};
use crate::debug::{Mark, Marked};
use crate::drag::{Pos, Rect};
use crate::plot::paint::{draw, shape};
use crate::theme::{accent, pal};

mod curve;
mod nodes;
mod timeline;
pub use curve::{Curve, CurveEditor, Interpolation, Knot};
pub use nodes::{Connection, Node, NodeEditor, NodeGraph, Port};
pub use timeline::{Region, Timeline, TimelineEditor, Track};

fn panel(id: ElementId, name: &'static str, height: f32, cx: &App) -> Stateful<Div> {
    let a = accent(cx);
    div()
        .id(id)
        .debug_selector(move || name.into())
        .mark(Mark::group(name))
        .relative()
        .w_full()
        .h(px(height))
        .flex_none()
        .skin(
            Skin::new(px(8.))
                .fill(pal(cx).plot_bg)
                .edge(px(1.), pal(cx).hairline),
            cx,
        )
        .overflow_hidden()
        .cursor_crosshair()
        .tab_index(0)
        .focus_visible(move |d| d.border_color(a))
}

fn near(a: Pos, b: Pos) -> bool {
    (a.x - b.x).abs() <= px(8.) && (a.y - b.y).abs() <= px(8.)
}

fn label(text: impl Into<SharedString>, pos: Pos, color: Rgba, w: &mut Window, cx: &mut App) {
    let line = shape(text, color, 11., w, cx);
    draw(&line, pos, 11., w, cx);
}

fn fraction(at: Pos, b: Rect) -> [f32; 2] {
    [
        ((at.x - b.left()) / b.size.width.max(px(1.))).clamp(0., 1.),
        ((at.y - b.top()) / b.size.height.max(px(1.))).clamp(0., 1.),
    ]
}
