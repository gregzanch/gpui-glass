use super::*;
use crate::{
    corners, drag,
    theme::{self, fade},
    widgets::ChangeHandler,
};
use std::rc::Rc;

/// Node index and port index on its input or output side, both zero-based.
pub type Port = (usize, usize);

/// A directed connection. One output can feed several inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Connection {
    /// Source node and output.
    pub from: Port,
    /// Destination node and input.
    pub to: Port,
}

/// A processing block. Port types are exact, case-sensitive names.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Short title.
    pub name: SharedString,
    /// Normalized top-left position within the available travel.
    pub position: [f32; 2],
    /// Input types, top to bottom.
    pub inputs: Vec<SharedString>,
    /// Output types, top to bottom.
    pub outputs: Vec<SharedString>,
}
impl Node {
    /// Start a block without ports.
    pub fn new(name: impl Into<SharedString>, position: [f32; 2]) -> Self {
        Self {
            name: name.into(),
            position: position.map(unit),
            inputs: vec![],
            outputs: vec![],
        }
    }
    /// Append an input of this type.
    pub fn input(mut self, kind: impl Into<SharedString>) -> Self {
        self.inputs.push(kind.into());
        self
    }
    /// Append an output of this type.
    pub fn output(mut self, kind: impl Into<SharedString>) -> Self {
        self.outputs.push(kind.into());
        self
    }
}

fn unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0., 1.)
    } else {
        0.
    }
}

/// A typed, acyclic graph. Indices are stable for the lifetime of the graph.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeGraph {
    nodes: Vec<Node>,
    edges: Vec<Connection>,
}
impl NodeGraph {
    /// Build an unconnected graph.
    pub fn new(nodes: Vec<Node>) -> Self {
        Self {
            nodes,
            edges: vec![],
        }
    }
    /// Blocks in insertion order.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }
    /// Current wires.
    pub fn connections(&self) -> &[Connection] {
        &self.edges
    }
    /// Replace the wire at `to`. Invalid indices, type mismatch and
    /// cycles return false without disturbing the previous connection.
    pub fn connect(&mut self, from: Port, to: Port) -> bool {
        let Some(kind) = self.nodes.get(from.0).and_then(|n| n.outputs.get(from.1)) else {
            return false;
        };
        if self.nodes.get(to.0).and_then(|n| n.inputs.get(to.1)) != Some(kind) {
            return false;
        }
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![to.0];
        while let Some(node) = stack.pop() {
            if node == from.0 {
                return false;
            }
            if !seen[node] {
                seen[node] = true;
                stack.extend(
                    self.edges
                        .iter()
                        .filter(|e| e.from.0 == node)
                        .map(|e| e.to.0),
                );
            }
        }
        self.disconnect(to);
        self.edges.push(Connection { from, to });
        true
    }
    /// Remove the wire at this input, if present.
    pub fn disconnect(&mut self, to: Port) -> bool {
        let n = self.edges.len();
        self.edges.retain(|e| e.to != to);
        self.edges.len() != n
    }
}

/// Drag a block, or drag from an output to an input to wire them.
/// Click a connected input alone to unplug it.
#[derive(IntoElement)]
pub struct NodeEditor {
    id: ElementId,
    graph: NodeGraph,
    change: ChangeHandler<NodeGraph>,
    height: f32,
}
impl NodeEditor {
    /// Display the graph and report moves and edits.
    pub fn new(
        id: impl Into<ElementId>,
        graph: &NodeGraph,
        change: impl Fn(NodeGraph, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            graph: graph.clone(),
            change: Rc::new(change),
            height: 200.,
        }
    }
    /// Height in points.
    pub fn height(mut self, h: f32) -> Self {
        if h.is_finite() {
            self.height = h.clamp(96., 4096.);
        }
        self
    }
}

fn travel(n: &Node, b: Rect) -> (Pos, Pos) {
    let dims = point(
        px(128.).min(b.size.width * 0.65),
        px(32. + 22. * n.inputs.len().max(n.outputs.len()) as f32),
    );
    (
        dims,
        point(
            (b.size.width - dims.x - px(20.)).max(px(1.)),
            (b.size.height - dims.y - px(20.)).max(px(1.)),
        ),
    )
}
fn block(n: &Node, b: Rect) -> Rect {
    let (d, t) = travel(n, b);
    let origin = b.origin
        + point(
            px(10.) + t.x * unit(n.position[0]),
            px(10.) + t.y * unit(n.position[1]),
        );
    Bounds::new(origin, size(d.x, d.y))
}
fn port(b: Rect, output: bool, i: usize) -> Pos {
    point(
        if output { b.right() } else { b.left() },
        b.top() + px(39. + 22. * i as f32),
    )
}
#[derive(Default)]
struct Selection {
    source: Option<Port>,
    wire: Option<Pos>,
    invalid: bool,
    block: usize,
}
impl RenderOnce for NodeEditor {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            graph,
            change,
            height,
        } = self;
        let state = w.use_keyed_state(crate::motion::child_id(&id, "patch"), cx, |_, _| {
            Selection::default()
        });
        let graph = Rc::new(graph);
        let (paint, view) = (graph.clone(), state.clone());
        let (keys, key_change, key_state) = (graph.clone(), change.clone(), state.clone());
        let (drop_graph, drop_change, drop_state) = (graph.clone(), change.clone(), state.clone());
        let surface = drag::surface_with_release(
            &id,
            w,
            cx,
            move |b, grip, w, cx| {
                let p = pal(cx);
                let a = accent(cx);
                let pending = view.read(cx).source;
                let active = view.read(cx).block;
                if let (Some((i, j)), Some(end)) = (pending, view.read(cx).wire) {
                    if let Some(n) = paint.nodes.get(i) {
                        drag::stroke(w, a, 2., [port(block(n, b), true, j), end]);
                    }
                }
                for edge in &paint.edges {
                    let start = port(block(&paint.nodes[edge.from.0], b), true, edge.from.1);
                    let end = port(block(&paint.nodes[edge.to.0], b), false, edge.to.1);
                    drag::stroke(
                        w,
                        a,
                        2.,
                        (0..=32).map(|i| {
                            let t = i as f32 / 32.;
                            let u = 1. - t;
                            let f = t * t * (3. - 2. * t);
                            let bend = (end.x - start.x).abs().max(px(70.)) * 0.5;
                            point(
                                start.x + (end.x - start.x) * f + bend * (3. * t * u * (u - t)),
                                start.y + (end.y - start.y) * f,
                            )
                        }),
                    );
                }
                let style = theme::tokens(cx).corners;
                for (i, n) in paint.nodes.iter().enumerate() {
                    let rect = block(n, b);
                    corners::paint(
                        fill(rect, p.glass_rgb)
                            .corner_radii(px(8.))
                            .border_widths(px(1.))
                            .border_color(if i == active {
                                crate::motion::mix(a, p.ink, grip * 0.4)
                            } else {
                                p.glass_stroke
                            }),
                        style,
                        w,
                    );
                    corners::paint(
                        fill(
                            Bounds::new(rect.origin, size(rect.size.width, px(26.))),
                            fade(a, 0.12),
                        )
                        .corner_radii(px(7.)),
                        style,
                        w,
                    );
                    w.with_content_mask(Some(ContentMask { bounds: rect }), |w| {
                        label(
                            n.name.clone(),
                            rect.origin + point(px(10.), px(6.)),
                            p.ink,
                            w,
                            cx,
                        )
                    });
                    for (out, ports) in [(false, &n.inputs), (true, &n.outputs)] {
                        for (j, kind) in ports.iter().enumerate() {
                            let at = port(rect, out, j);
                            let color = if out { a } else { p.live };
                            if out && pending == Some((i, j)) {
                                drag::dot(w, at, 9., p.ink);
                            }
                            drag::dot(w, at, 5., color);
                            let text = shape(kind.clone(), p.ink_2, 10., w, cx);
                            let x = if out {
                                at.x - text.width() - px(10.)
                            } else {
                                at.x + px(10.)
                            };
                            let mid = rect.center().x;
                            let clip = if out {
                                Bounds::from_corners(point(mid, rect.top()), rect.bottom_right())
                            } else {
                                Bounds::from_corners(rect.origin, point(mid, rect.bottom()))
                            };
                            w.with_content_mask(Some(ContentMask { bounds: clip }), |w| {
                                draw(&text, point(x, at.y - px(7.)), 10., w, cx)
                            });
                        }
                    }
                }
                if view.read(cx).invalid {
                    label(
                        "Incompatible ports or cycle",
                        b.origin + point(px(8.), px(4.)),
                        p.warn,
                        w,
                        cx,
                    );
                }
            },
            move |e, b, w, cx| {
                let at = e.position;
                let source = state.read(cx).source;
                state.update(cx, |s, cx| {
                    s.source = None;
                    s.wire = None;
                    s.invalid = false;
                    cx.notify();
                });
                for (i, n) in graph.nodes.iter().enumerate().rev() {
                    let rect = block(n, b);
                    for j in 0..n.outputs.len() {
                        if near(at, port(rect, true, j)) {
                            state.update(cx, |s, cx| {
                                s.source = Some((i, j));
                                s.block = i;
                                cx.notify();
                            });
                            let drag = state.clone();
                            return Some(Rc::new(move |pos, _, _, cx| {
                                drag.update(cx, |s, cx| {
                                    s.wire = Some(pos);
                                    cx.notify();
                                });
                            }));
                        }
                    }
                    for j in 0..n.inputs.len() {
                        if near(at, port(rect, false, j)) {
                            let mut next = (*graph).clone();
                            let ok = match source {
                                Some(from) => next.connect(from, (i, j)),
                                None => next.disconnect((i, j)),
                            };
                            if ok {
                                change(next, w, cx);
                            } else if source.is_some() {
                                state.update(cx, |s, cx| {
                                    s.invalid = true;
                                    cx.notify();
                                });
                            }
                            return None;
                        }
                    }
                    if rect.contains(&at) {
                        state.update(cx, |s, cx| {
                            s.block = i;
                            cx.notify();
                        });
                        let grab = at - rect.origin;
                        let (change, graph) = (change.clone(), graph.clone());
                        return Some(Rc::new(move |pos, b, w, cx| {
                            let mut next = (*graph).clone();
                            let t = travel(&next.nodes[i], b).1;
                            let d = pos - b.origin - grab - point(px(10.), px(10.));
                            next.nodes[i].position = [unit(d.x / t.x), unit(d.y / t.y)];
                            change(next, w, cx);
                        }));
                    }
                }
                None
            },
            move |at, b, w, cx| {
                let Some(from) = drop_state.read(cx).source else {
                    return;
                };
                if drop_state.read(cx).wire.is_none() {
                    return;
                }
                let target = drop_graph
                    .nodes
                    .iter()
                    .enumerate()
                    .rev()
                    .find_map(|(i, n)| {
                        (0..n.inputs.len())
                            .find(|&j| near(at, port(block(n, b), false, j)))
                            .map(|j| (i, j))
                    });
                let mut next = (*drop_graph).clone();
                let connected = target.is_some_and(|to| next.connect(from, to));
                drop_state.update(cx, |s, cx| {
                    s.source = None;
                    s.wire = None;
                    s.invalid = target.is_some() && !connected;
                    cx.notify();
                });
                if connected {
                    drop_change(next, w, cx);
                }
            },
        );
        panel(id, "node-editor", height, cx)
            .child(surface)
            .on_key_down(move |e, w, cx| {
                let mut next = (*keys).clone();
                let i = key_state.read(cx).block;
                let count = next.nodes.len();
                let Some(n) = next.nodes.get_mut(i) else {
                    return;
                };
                match e.keystroke.key.as_str() {
                    "escape" => key_state.update(cx, |s, cx| {
                        s.source = None;
                        s.invalid = false;
                        cx.notify();
                    }),
                    "enter" => key_state.update(cx, |s, cx| {
                        s.block = (i + 1) % count;
                        cx.notify();
                    }),
                    key => {
                        let (axis, d) = match key {
                            "left" => (0, -0.02),
                            "right" => (0, 0.02),
                            "up" => (1, -0.02),
                            "down" => (1, 0.02),
                            _ => return,
                        };
                        n.position[axis] = unit(n.position[axis] + d);
                        key_change(next, w, cx);
                    }
                }
                cx.stop_propagation();
            })
    }
}
