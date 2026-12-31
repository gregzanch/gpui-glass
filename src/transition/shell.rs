//! How a control tells a transition what it is made of.
//!
//! While a change is under way the view being drawn, and the part inside
//! it, are at the top of a stack that a control can ask ([`flying`]). A
//! control that paints its own shapes calls [`note`] for each and leaves
//! out those it answers `true` for; one built from a styled element calls
//! [`Shelled::shell`]. At rest there is nothing on the stack and both do
//! nothing.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::*;

use super::fluid::Rect;
use super::plan::{Kind, Look, Pose, Rest};
use super::text::Seen;
use super::water::Water;

/// One of the two views of a change, while a frame of it is drawn.
pub(super) struct View {
    /// The parts that are on their way, and where.
    poses: Vec<(ElementId, Pose)>,
    /// The transition's top left corner in the window.
    pub origin: Cell<Point<Pixels>>,
    /// Every part of the view, as measured this frame.
    pub found: RefCell<Vec<Rest>>,
    /// What the parts on their way hold, to be painted over the shapes.
    pub held: RefCell<Vec<Held>>,
    /// The text that bends, to be painted over that.
    pub texts: RefCell<Vec<Seen>>,
    /// The water a part is seen through, by its name.
    water: Option<AskWater>,
}

type AskWater = Box<dyn Fn(&ElementId) -> Option<Water>>;

impl View {
    pub fn new(poses: Vec<(ElementId, Pose)>) -> View {
        View {
            poses,
            origin: Cell::default(),
            found: RefCell::default(),
            held: RefCell::default(),
            texts: RefCell::default(),
            water: None,
        }
    }

    /// With `water` to ask for what a part is seen through. Only text asks,
    /// so a view without any costs nothing.
    pub fn through(self, water: impl Fn(&ElementId) -> Option<Water> + 'static) -> View {
        View {
            water: Some(Box::new(water)),
            ..self
        }
    }
}

/// A part of a view, while a frame of it is drawn.
pub struct PartNow {
    pub(super) view: Rc<View>,
    name: ElementId,
    /// Where it is, if it is on its way.
    pub(super) pose: Option<Pose>,
    /// What to take off a place in the window to have it beside the
    /// transition's corner, with the part at rest.
    pub(super) shift: Cell<Point<Pixels>>,
    looks: RefCell<Vec<Look>>,
}

impl PartNow {
    /// The record of the part called `name` in the view being drawn. `None`
    /// at rest, and for a part inside another, which moves with it.
    pub(super) fn begin(name: &ElementId) -> Option<Rc<PartNow>> {
        let Some(Scope::View(view)) = top() else {
            return None;
        };
        let pose = view.poses.iter().find(|(id, _)| id == name);
        let pose = pose.map(|&(_, pose)| pose);
        Some(Rc::new(PartNow {
            view,
            name: name.clone(),
            pose,
            shift: Cell::default(),
            looks: RefCell::default(),
        }))
    }

    pub(super) fn name(&self) -> &ElementId {
        &self.name
    }

    /// The water it is seen through, if it is on its way and text bends.
    pub(super) fn water(&self) -> Option<Water> {
        self.pose?;
        self.view.water.as_ref()?(&self.name)
    }

    /// The part has been placed: `frame` is where it rests.
    pub(super) fn finish(&self, frame: Rect) {
        self.view.found.borrow_mut().push(Rest {
            id: self.name.clone(),
            frame,
            looks: self.looks.take(),
        });
    }
}

/// What a part on its way holds, ready to be painted over the shapes.
pub struct Held {
    pub(super) content: AnyElement,
    pub(super) mask: ContentMask<Pixels>,
    /// The ids of the elements it is in, which gpui wants back in place
    /// when it is painted.
    pub(super) ids: Vec<ElementId>,
}

#[derive(Clone)]
pub(super) enum Scope {
    View(Rc<View>),
    Part(Rc<PartNow>),
}

thread_local! {
    // gpui draws on one thread, and nested draws finish before the outer one
    static STACK: RefCell<Vec<Scope>> = const { RefCell::new(Vec::new()) };
}

/// Takes its scope off the stack when dropped, whatever happened meanwhile.
pub(super) struct Entered;

impl Drop for Entered {
    fn drop(&mut self) {
        STACK.with_borrow_mut(|stack| stack.pop());
    }
}

pub(super) fn enter(scope: Scope) -> Entered {
    STACK.with_borrow_mut(|stack| stack.push(scope));
    Entered
}

/// Run `f` with `scope` on top.
pub(super) fn scope<R>(scope: Scope, f: impl FnOnce() -> R) -> R {
    let _in = enter(scope);
    f()
}

fn top() -> Option<Scope> {
    STACK.with_borrow(|stack| stack.last().cloned())
}

/// The part being drawn now, during a change.
pub(super) fn part_now() -> Option<Rc<PartNow>> {
    match top() {
        Some(Scope::Part(part)) => Some(part),
        _ => None,
    }
}

/// Whether what is being drawn now is a view that a change is under way
/// for.
pub(crate) fn flying() -> bool {
    STACK.with_borrow(|stack| !stack.is_empty())
}

/// `bounds` beside `origin`.
pub(super) fn beside(bounds: Bounds<Pixels>, origin: Point<Pixels>) -> Rect {
    let at = bounds.origin - origin;
    Rect::new(
        f32::from(at.x),
        f32::from(at.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height),
    )
}

/// Tell the part being placed about one of its shapes, at `bounds` in the
/// window (`look.rect` is filled in here). Call while prepainting.
///
/// # Returns
///
/// Whether the transition draws the shape this frame, so that the control
/// must not.
pub(crate) fn note(bounds: Bounds<Pixels>, look: Look) -> bool {
    let Some(Scope::Part(part)) = top() else {
        return false;
    };
    part.looks.borrow_mut().push(Look {
        rect: beside(bounds, part.shift.get()),
        ..look
    });
    part.pose.is_some() && !look.own
}

/// A styled element whose fill and edge a transition can take over.
pub(crate) trait Shelled: Styled + ParentElement + Sized {
    /// Call after the element's fill, edge and corners are set, and before
    /// its first child. `border` is the width of a border added after this
    /// (the focus ring's), which the fill reaches under.
    fn shell(mut self, kind: Kind, border: Pixels) -> Self {
        if !flying() {
            return self;
        }
        let style = self.style();
        let fill = style.background.take();
        // the border keeps its width, and so the content its place
        let edge_w = style.border_widths.top.map(length).unwrap_or_default();
        let edge = style
            .border_color
            .filter(|_| edge_w > 0.0)
            .map(Rgba::from)
            .unwrap_or_default();
        if edge.a > 0.0 {
            style.border_color = Some(transparent_black());
        }
        let look = Look {
            kind,
            rect: Rect::default(),
            radius: style.corner_radii.top_left.map(length).unwrap_or_default(),
            fill: fill
                .and_then(|Fill::Color(color)| color.as_solid())
                .map(Rgba::from)
                .unwrap_or_default(),
            edge,
            edge_w: if edge.a > 0.0 { edge_w } else { 0.0 },
            own: false,
        };
        self.child(Shell {
            look,
            reach: border.max(px(edge_w)),
        })
    }
}

impl<E: Styled + ParentElement> Shelled for E {}

/// A length in points. The crate gives its corners and borders in points;
/// a rem is gpui's 16.
fn length(length: AbsoluteLength) -> f32 {
    f32::from(length.to_pixels(px(16.0)))
}

/// The fill and edge taken off a [`Shelled`] element, as its first child.
struct Shell {
    look: Look,
    /// How far past the padding box it reaches: the border's width.
    reach: Pixels,
}

impl Element for Shell {
    type RequestLayoutState = ();
    /// Whether to leave the drawing to the transition.
    type PrepaintState = bool;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: Position::Absolute,
            inset: Edges::all(px(0.0).into()),
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) -> bool {
        note(bounds.extend(Edges::all(self.reach)), self.look)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        taken: &mut bool,
        window: &mut Window,
        _: &mut App,
    ) {
        if *taken {
            return;
        }
        let Look {
            radius,
            fill,
            edge,
            edge_w,
            ..
        } = self.look;
        window.paint_quad(quad(
            bounds.extend(Edges::all(self.reach)),
            Corners::all(px(radius)),
            fill,
            Edges::all(px(edge_w)),
            edge,
            BorderStyle::Solid,
        ));
    }
}

/// An element that reports a box it goes on drawing itself. It is laid out
/// as if it were the element.
pub(super) struct Probe {
    pub content: AnyElement,
    pub looks: Option<LooksIn>,
}

/// The shapes an element draws, each with its place in the window, given
/// the element's bounds.
type LooksIn = Box<dyn FnOnce(Bounds<Pixels>) -> Vec<(Bounds<Pixels>, Look)>>;

impl Element for Probe {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.content.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(looks) = self.looks.take() {
            for (at, look) in looks(bounds) {
                note(at, look);
            }
        }
        self.content.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.paint(window, cx);
    }
}
