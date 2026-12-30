//! View transitions: when a panel switches from one view to another, the
//! controls of the first flow into the controls of the second.
//!
//! [`ViewTransition`] draws the view its key names. When the key changes it
//! draws both views for a moment, and the parts the app has named move
//! from where they were to where they go: several run together into one,
//! one splits into several, and what they hold crossfades on top.
//!
//! ```no_run
//! use gpui_glass::prelude::*;
//!
//! struct Mixer {
//!     sending: bool,
//!     gain: f64,
//! }
//!
//! impl Mixer {
//!     fn view(&mut self, sending: bool, cx: &mut Context<Self>) -> Div {
//!         let page = div().flex().flex_col().gap(pt(8.0, cx));
//!         if sending {
//!             return page.child(
//!                 widgets::primary_button("send", "Send", |_, _| {}, cx).morph_part("send"),
//!             );
//!         }
//!         page.child(widgets::chip_button("copy", "Copy", |_, _| {}, cx).morph_part("copy"))
//!             .child(widgets::chip_button("paste", "Paste", |_, _| {}, cx).morph_part("paste"))
//!     }
//! }
//!
//! impl Render for Mixer {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         ViewTransition::new("mixer", self.sending)
//!             // the two chips become the one button, and back
//!             .morph(["copy", "paste"], ["send"])
//!             .view(cx.processor(|this, sending, _, cx| this.view(sending, cx)))
//!     }
//! }
//! ```
//!
//! # Which part becomes which
//!
//! - [`morph_part`](MorphPart::morph_part) names a part of a view. It works
//!   on any element.
//! - [`morph`](ViewTransition::morph) says which parts become which, many
//!   to one, one to many or many to many. It holds in both directions.
//! - A part with the same name in both views needs no `morph`: it moves to
//!   its new place and does not fade.
//! - Everything else fades out with its view, or in with the next one.
//!
//! # What flows
//!
//! The controls of this crate say what they are made of (a button its box, a
//! slider its rail, fill and handle), and each kind of shape flows into its
//! own kind. An element of the app's own says it with
//! [`morph_shape`](MorphPart::morph_shape); without it, it moves and
//! crossfades but has no outline to run together with others.
//!
//! gpui has no shaders of an app's own and cannot blur an element, so the
//! outline is worked out on the processor and painted as a path, and what a
//! part holds fades without a blur. Nothing is worked out between changes.
//!
//! # While it runs
//!
//! The view that leaves is drawn from the app's state as it is now, takes
//! no presses, and is gone after [`MORPH_S`]. The next view takes them from
//! the start. A change back to the view that is leaving turns round from
//! where it is; a change to a third view finishes the one under way at
//! once. With less motion asked for (`App::reduce_motion`) the next view is
//! simply there.

use std::cell::Cell;
use std::fmt::Debug;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::*;

use crate::motion::{child_id, ease_in_out, lerp};

mod fluid;
mod plan;
mod shell;
// gpui test windows need its test-support
#[cfg(all(test, feature = "test-support"))]
mod tests;

use fluid::Rect;
use plan::{Course, Outline, Painted, Pose, Rest};
pub(crate) use plan::{Kind, Look};
use shell::{enter, scope, Held, PartNow, Probe, Scope, View};
pub(crate) use shell::{flying, note, Shelled};

/// How long one view takes to become the next, in seconds.
pub const MORPH_S: f32 = 0.5;

/// How far two shapes still hold on to each other, in points: two edges
/// half of this apart are bridged.
pub const STRETCH: f32 = 28.0;

/// The longest step the first frame of a change may take, in seconds.
/// Drawing a view for the first time can be slow, and the change would
/// otherwise start part of the way in.
const FIRST_STEP: f32 = 1.0 / 30.0;

/// How far past its own bounds a transition still draws, in points: room
/// for a focus ring and for an outline that swells.
const BLEED: f32 = 8.0;

/// Parts that become other parts.
#[derive(Clone, Debug, PartialEq)]
struct Pair {
    from: Vec<ElementId>,
    to: Vec<ElementId>,
}

/// Which parts become which, and how: what a [`ViewTransition`] is told
/// with its own methods, on its own, for the tabs of
/// [`Panels`](crate::panels::Panels::morphs).
///
/// ```
/// use gpui_glass::transition::Morphs;
///
/// let morphs = Morphs::new()
///     .morph(["copy", "paste", "clear"], ["send"])
///     .morph(["level"], ["left", "right"])
///     .seconds(0.4);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Morphs {
    pairs: Vec<Pair>,
    seconds: f32,
    stretch: f32,
}

impl Default for Morphs {
    fn default() -> Self {
        Morphs {
            pairs: Vec::new(),
            seconds: MORPH_S,
            stretch: STRETCH,
        }
    }
}

impl Morphs {
    /// Only parts with the same name in both views, over [`MORPH_S`].
    pub fn new() -> Self {
        Self::default()
    }

    /// The parts named `from` become the parts named `to`, and the other
    /// way round when the change goes back. With more on one side, the
    /// longer list is shared out in order: of `["a", "b", "c"]` to
    /// `["x", "y"]`, `a` and `b` become `x` and `c` becomes `y`.
    ///
    /// A name that is in neither view is passed over, so one list of these
    /// can serve any number of views. The first pair that finds a part has
    /// it.
    pub fn morph<A, B>(
        mut self,
        from: impl IntoIterator<Item = A>,
        to: impl IntoIterator<Item = B>,
    ) -> Self
    where
        A: Into<ElementId>,
        B: Into<ElementId>,
    {
        self.pairs.push(Pair {
            from: from.into_iter().map(Into::into).collect(),
            to: to.into_iter().map(Into::into).collect(),
        });
        self
    }

    /// How long the change takes, in seconds: [`MORPH_S`] unless told. At
    /// 0 the next view is there at once.
    pub fn seconds(mut self, seconds: f32) -> Self {
        self.seconds = seconds;
        self
    }

    /// How far two shapes still hold on to each other, in points:
    /// [`STRETCH`] unless told. More is stickier; at 0 they only overlap.
    pub fn stretch(mut self, points: f32) -> Self {
        self.stretch = if points.is_finite() {
            points.clamp(0.0, 200.0)
        } else {
            STRETCH
        };
        self
    }
}

type ViewFn<K> = Box<dyn Fn(K, &mut Window, &mut App) -> AnyElement>;

/// Where a transition gets its views from.
enum Source<K> {
    Empty,
    /// Asked for a view by its key.
    Ask(ViewFn<K>),
    /// The view on show and, during a change, the one that leaves, drawn by
    /// a caller that keeps track of `busy`.
    Drawn {
        shown: AnyElement,
        leaving: Option<(K, AnyElement)>,
        busy: Arc<AtomicBool>,
    },
}

/// Draws one of several views, and turns the one into the other when the
/// choice changes. See the [module](self).
#[derive(IntoElement)]
pub struct ViewTransition<K: Clone + PartialEq + Debug + 'static> {
    id: ElementId,
    key: K,
    morphs: Morphs,
    source: Source<K>,
    style: StyleRefinement,
}

impl<K: Clone + PartialEq + Debug + 'static> ViewTransition<K> {
    /// Show the view that `key` names: a tab, a page, a step. `id` is
    /// unique among its siblings, like an element id, and keeps the state
    /// of the change.
    ///
    /// Each view is drawn under an id made of its key's `Debug` text, so
    /// two views may use the same ids for different things.
    pub fn new(id: impl Into<ElementId>, key: K) -> Self {
        ViewTransition {
            id: id.into(),
            key,
            morphs: Morphs::default(),
            source: Source::Empty,
            style: StyleRefinement::default(),
        }
    }

    /// The parts named `from` become the parts named `to`:
    /// [`Morphs::morph`].
    pub fn morph<A, B>(
        self,
        from: impl IntoIterator<Item = A>,
        to: impl IntoIterator<Item = B>,
    ) -> Self
    where
        A: Into<ElementId>,
        B: Into<ElementId>,
    {
        ViewTransition {
            morphs: self.morphs.morph(from, to),
            ..self
        }
    }

    /// How long the change takes, in seconds: [`Morphs::seconds`].
    pub fn seconds(self, seconds: f32) -> Self {
        ViewTransition {
            morphs: self.morphs.seconds(seconds),
            ..self
        }
    }

    /// How sticky the shapes are, in points: [`Morphs::stretch`].
    pub fn stretch(self, points: f32) -> Self {
        ViewTransition {
            morphs: self.morphs.stretch(points),
            ..self
        }
    }

    /// Take all of that from `morphs`, in place of what was said before.
    pub fn morphs(self, morphs: Morphs) -> Self {
        ViewTransition { morphs, ..self }
    }

    /// How to draw the view a key names. During a change it is called for
    /// both views in each frame, so the one that leaves must still be
    /// drawable. `cx.processor(|this, key, window, cx| ..)` makes one from
    /// a method of the app's view.
    pub fn view<E: IntoElement>(
        mut self,
        view: impl Fn(K, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.source = Source::Ask(Box::new(move |key, window, cx| {
            view(key, window, cx).into_any_element()
        }));
        self
    }

    /// The view on show and the one that leaves, already drawn (inside
    /// [`drawing`]). `busy` is kept true while the one that leaves is
    /// wanted in the next frame.
    pub(crate) fn drawn(
        mut self,
        shown: AnyElement,
        leaving: Option<(K, AnyElement)>,
        busy: Arc<AtomicBool>,
    ) -> Self {
        self.source = Source::Drawn {
            shown,
            leaving,
            busy,
        };
        self
    }
}

/// Run `f`, which builds the views of a change under way ahead of the
/// [`ViewTransition`] that will show them.
pub(crate) fn drawing<R>(f: impl FnOnce() -> R) -> R {
    scope(Scope::View(Rc::new(View::new(Vec::new()))), f)
}

impl<K: Clone + PartialEq + Debug + 'static> Styled for ViewTransition<K> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What a transition keeps between frames.
struct Kept<K> {
    shown: K,
    /// The shown view's height as last drawn at rest.
    height: Rc<Cell<f32>>,
    flight: Option<Flight<K>>,
}

/// A change under way.
struct Flight<K> {
    from: K,
    /// How far it has come, 0..1 in time.
    t: f32,
    last: Instant,
    /// Whether a frame of it has been drawn, so that both views are
    /// measured.
    measured: bool,
    leaving: Measured,
    arriving: Measured,
}

/// A view as last laid out.
#[derive(Clone, Default)]
struct Measured {
    parts: Vec<Rest>,
    height: Rc<Cell<f32>>,
}

/// One frame of a change.
struct Moment<K> {
    from: K,
    t: f32,
    leaving: Measured,
    arriving: Measured,
}

impl<K: Clone + PartialEq> Kept<K> {
    /// Take the frame at `now` showing `key`, and say where a change under
    /// way stands. `None` is a view at rest.
    fn step(&mut self, key: &K, now: Instant, seconds: f32) -> Option<Moment<K>> {
        if seconds.is_nan() || seconds <= 0.0 {
            self.shown = key.clone();
            self.flight = None;
            return None;
        }
        if self.shown != *key {
            let from = std::mem::replace(&mut self.shown, key.clone());
            match &mut self.flight {
                Some(flight) if flight.from == *key => {
                    // back to where it came from: the same way, turned round
                    flight.from = from;
                    flight.t = 1.0 - flight.t;
                    std::mem::swap(&mut flight.leaving, &mut flight.arriving);
                }
                _ => {
                    let leaving = Measured {
                        height: Rc::new(Cell::new(self.height.get())),
                        ..Measured::default()
                    };
                    self.flight = Some(Flight {
                        from,
                        t: 0.0,
                        last: now,
                        measured: false,
                        leaving,
                        arriving: Measured::default(),
                    });
                }
            }
        }
        let flight = self.flight.as_mut()?;
        let step = now.saturating_duration_since(flight.last).as_secs_f32();
        flight.last = now;
        flight.t += if flight.measured && flight.t == 0.0 {
            step.min(FIRST_STEP)
        } else {
            step
        } / seconds;
        if flight.t >= 1.0 {
            self.flight = None;
            return None;
        }
        Some(Moment {
            from: flight.from.clone(),
            t: flight.t,
            leaving: flight.leaving.clone(),
            arriving: flight.arriving.clone(),
        })
    }
}

/// One view under its own id, reporting its height to `height`.
fn page<K: Debug>(key: &K, content: AnyElement, height: Rc<Cell<f32>>) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("{key:?}")))
        .w_full()
        .child(content)
        .child(
            canvas(
                move |bounds, _, _| height.set(f32::from(bounds.size.height)),
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
}

impl<K: Clone + PartialEq + Debug + 'static> RenderOnce for ViewTransition<K> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = self.key.clone();
        let kept = window.use_keyed_state(child_id(&self.id, "transition"), cx, |_, _| Kept {
            shown: key,
            height: Rc::default(),
            flight: None,
        });
        let now = cx.background_executor().now();
        let seconds = if cx.reduce_motion() {
            0.0
        } else {
            self.morphs.seconds
        };
        let (moment, height) = kept.update(cx, |kept, _| {
            let mut moment = kept.step(&self.key, now, seconds);
            if let Source::Drawn { leaving, busy, .. } = &self.source {
                // the change is over if the view it is from is not there
                let there = |m: &Moment<K>| leaving.as_ref().is_some_and(|(key, _)| *key == m.from);
                moment = moment.filter(there);
                if moment.is_none() {
                    kept.flight = None;
                }
                busy.store(moment.is_some(), Ordering::Relaxed);
            }
            (moment, kept.height.clone())
        });
        let mut source = self.source;
        let mut draw = |key: &K, leaves: bool, window: &mut Window, cx: &mut App| {
            let drawn = match &mut source {
                Source::Empty => None,
                Source::Ask(view) => Some(view(key.clone(), window, cx)),
                Source::Drawn { leaving, .. } if leaves => leaving.take().map(|(_, view)| view),
                Source::Drawn { shown, .. } => {
                    Some(std::mem::replace(shown, Empty.into_any_element()))
                }
            };
            drawn.unwrap_or_else(|| Empty.into_any_element())
        };
        let mut frame = div().id(self.id.clone()).relative().w_full();
        let Some(moment) = moment else {
            let content = draw(&self.key, false, window, cx);
            frame.style().refine(&self.style);
            return frame.child(page(&self.key, content, height));
        };
        window.request_animation_frame();

        let Moment {
            from,
            t,
            leaving,
            arriving,
        } = moment;
        let courses: Vec<Course> =
            plan::groups(&self.morphs.pairs, &leaving.parts, &arriving.parts)
                .into_iter()
                .map(|group| Course::new(group, &leaving.parts, &arriving.parts))
                .collect();
        // each part that takes part, and where it is now
        let poses = |leaves: bool, parts: &[Rest]| -> Vec<(ElementId, Pose)> {
            courses
                .iter()
                .flat_map(|course| {
                    let group = course.group();
                    let members = if leaves { &group.from } else { &group.to };
                    members.iter().filter_map(|&i| {
                        let pose = course.pose(leaves, i, t)?;
                        Some((parts[i].id.clone(), pose))
                    })
                })
                .collect()
        };
        let views = [
            Rc::new(View::new(poses(true, &leaving.parts))),
            Rc::new(View::new(poses(false, &arriving.parts))),
        ];
        let drawn = [
            (&from, true, &leaving, plan::leaving_alpha(t)),
            (&self.key, false, &arriving, plan::arriving_alpha(t)),
        ];
        let mut pages = Vec::with_capacity(2);
        for (view, (key, leaves, measured, alpha)) in views.iter().zip(drawn) {
            let content = scope(Scope::View(view.clone()), || draw(key, leaves, window, cx));
            pages.push(
                page(key, content, measured.height.clone())
                    .absolute()
                    .top_0()
                    .left_0()
                    .opacity(alpha)
                    .into_any_element(),
            );
        }
        let h = if arriving.height.get() > 0.0 {
            lerp(leaving.height.get(), arriving.height.get(), ease_in_out(t))
        } else {
            leaving.height.get()
        };
        // the height goes under the app's own style, which may fix it
        frame = frame.h(px(h));
        frame.style().refine(&self.style);
        height.set(h);
        frame.child(Stage {
            pages,
            views,
            shapes: courses
                .iter()
                .flat_map(|course| course.paint(t, self.morphs.stretch))
                .collect(),
            measured: Some(Box::new(move |leaving, arriving, cx| {
                kept.update(cx, |kept, _| {
                    if let Some(flight) = &mut kept.flight {
                        flight.leaving.parts = leaving;
                        flight.arriving.parts = arriving;
                        flight.measured = true;
                    }
                });
            })),
        })
    }
}

type OnMeasured = Box<dyn FnOnce(Vec<Rest>, Vec<Rest>, &mut App)>;

/// Both views of a change and the shapes between them. The views come
/// first, without the parts that are on their way; then the shapes; then
/// what those parts hold.
struct Stage {
    pages: Vec<AnyElement>,
    views: [Rc<View>; 2],
    shapes: Vec<Painted>,
    measured: Option<OnMeasured>,
}

impl Stage {
    fn mask(bounds: Bounds<Pixels>) -> ContentMask<Pixels> {
        ContentMask {
            bounds: bounds.extend(Edges::all(px(BLEED))),
        }
    }
}

impl Element for Stage {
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
        let mut ids = Vec::with_capacity(2);
        for (page, view) in self.pages.iter_mut().zip(&self.views) {
            let _in = enter(Scope::View(view.clone()));
            ids.push(page.request_layout(window, cx));
        }
        let style = Style {
            position: Position::Absolute,
            inset: Edges::all(px(0.0).into()),
            ..Style::default()
        };
        (window.request_layout(style, ids, cx), ())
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
        window.with_content_mask(Some(Self::mask(bounds)), |window| {
            for (i, (page, view)) in self.pages.iter_mut().zip(&self.views).enumerate() {
                view.origin.set(bounds.origin);
                {
                    let _in = enter(Scope::View(view.clone()));
                    page.prepaint(window, cx);
                }
                if i == 0 {
                    // over the view that leaves and under the next one:
                    // what is on its way out takes no presses
                    window.insert_hitbox(bounds, HitboxBehavior::BlockMouseExceptScroll);
                }
            }
        });
        if let Some(measured) = self.measured.take() {
            let [leaving, arriving] = &self.views;
            measured(leaving.found.take(), arriving.found.take(), cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let depth = ids(window).len();
        window.with_content_mask(Some(Self::mask(bounds)), |window| {
            for page in &mut self.pages {
                page.paint(window, cx);
            }
            for shape in self.shapes.drain(..) {
                paint_shape(shape, bounds.origin, window);
            }
            for view in &self.views {
                for mut held in view.held.take() {
                    let ids = &held.ids[depth.min(held.ids.len())..];
                    with_ids(ids, window, &mut |window| {
                        window.with_content_mask(Some(held.mask), |window| {
                            held.content.paint(window, cx);
                        })
                    });
                }
            }
        });
    }
}

/// The rectangle in the window of one kept beside `origin`.
fn placed(rect: Rect, origin: Point<Pixels>) -> Bounds<Pixels> {
    Bounds::new(
        origin + point(px(rect.x), px(rect.y)),
        size(px(rect.w), px(rect.h)),
    )
}

fn paint_shape(shape: Painted, origin: Point<Pixels>, window: &mut Window) {
    let Painted {
        outline,
        fill,
        edge,
        edge_w,
    } = shape;
    match outline {
        Outline::Box(drop) => window.paint_quad(quad(
            placed(drop.rect, origin),
            Corners::all(px(drop.radius)),
            fill,
            Edges::all(px(edge_w)),
            edge,
            BorderStyle::Solid,
        )),
        Outline::Lines(outer, inner) => {
            let path = |lines: &[&[fluid::Loop]]| {
                let mut path = PathBuilder::fill();
                // gpui fills by the even-odd rule: holes, and the inside of
                // an edge, are cut out
                for line in lines.iter().copied().flatten() {
                    let at = |p: &[f32; 2]| origin + point(px(p[0]), px(p[1]));
                    path.move_to(at(&line[0]));
                    line[1..].iter().for_each(|p| path.line_to(at(p)));
                    path.close();
                }
                path.build().ok()
            };
            if let Some(path) = path(&[&outer]).filter(|_| fill.a > 0.0) {
                window.paint_path(path, fill);
            }
            if edge.a > 0.0 && edge_w > 0.0 {
                if let Some(path) = path(&[&outer, &inner]) {
                    window.paint_path(path, edge);
                }
            }
        }
    }
}

/// How an element of the app's own looks to a transition: a box with round
/// corners. See [`MorphPart::morph_shape`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorphShape {
    /// The box's fill.
    pub fill: Rgba,
    /// The color of its edge, drawn 1 point wide along the inside. Clear
    /// for none.
    pub edge: Rgba,
    /// Its corner radius, in points.
    pub radius: f32,
}

/// Names for the parts of a view that [`ViewTransition`] moves.
pub trait MorphPart: IntoElement + Sized {
    /// Make this element a part named `name` of the view it is in: a
    /// [`ViewTransition`] can turn it into parts of the next view. It is
    /// laid out as if it were not there, and outside a transition does
    /// nothing. A name is used once in a view; a part inside another part
    /// moves with it.
    fn morph_part(self, name: impl Into<ElementId>) -> Part {
        Part {
            name: name.into(),
            content: Some(self.into_any_element()),
        }
    }

    /// Say what box this element draws, so that its outline can flow. For
    /// an element of the app's own inside a part, or for the part itself
    /// (`.morph_shape(..).morph_part(..)`); the crate's controls do it
    /// themselves. The element keeps drawing its box, which fades as the
    /// flowing one comes up.
    fn morph_shape(self, shape: MorphShape) -> AnyElement {
        probe(self, move |bounds| {
            vec![(
                bounds,
                Look::own(Kind::Body, shape.radius, shape.fill).edged(shape.edge),
            )]
        })
    }
}

impl<E: IntoElement> MorphPart for E {}

/// `element`, with the shapes it goes on drawing itself reported to a
/// transition: `looks` gives them, each with where it is in the window,
/// from the element's bounds. At rest it is just the element.
pub(crate) fn probe(
    element: impl IntoElement,
    looks: impl FnOnce(Bounds<Pixels>) -> Vec<(Bounds<Pixels>, Look)> + 'static,
) -> AnyElement {
    if !flying() {
        return element.into_any_element();
    }
    Probe {
        content: element.into_any_element(),
        looks: Some(Box::new(looks)),
    }
    .into_any_element()
}

/// A named part of a view: [`MorphPart::morph_part`].
pub struct Part {
    name: ElementId,
    content: Option<AnyElement>,
}

impl Element for Part {
    /// The part's record, if a change is under way.
    type RequestLayoutState = Option<Rc<PartNow>>;
    /// Whether it is painted by the transition, over the shapes.
    type PrepaintState = Option<Held>;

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
    ) -> (LayoutId, Self::RequestLayoutState) {
        let now = PartNow::begin(&self.name);
        let _in = now.clone().map(|now| enter(Scope::Part(now)));
        let content = self.content.as_mut().expect("laid out before it is held");
        (content.request_layout(window, cx), now)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        now: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Held> {
        let content = self.content.as_mut()?;
        let Some(now) = now else {
            content.prepaint(window, cx);
            return None;
        };
        let origin = now.view.origin.get();
        let offset = now.pose.map_or([0.0; 2], |pose| pose.offset);
        let offset = point(px(offset[0]), px(offset[1]));
        now.shift.set(origin + offset);
        {
            let _in = enter(Scope::Part(now.clone()));
            window.with_element_offset(offset, |window| content.prepaint(window, cx));
        }
        now.finish(shell::beside(bounds, origin));
        let pose = now.pose?;
        // what is larger than its shape is cut to it, with a little room
        // for a focus ring
        let mask = ContentMask {
            bounds: placed(pose.clip, origin).extend(Edges::all(px(4.0))),
        };
        let content = self.content.take()?;
        let content = if pose.alpha >= 1.0 {
            content
        } else {
            // only a div can set the opacity of what is inside it
            let mut faded = div()
                .size_0()
                .opacity(pose.alpha)
                .child(Laid(content))
                .into_any_element();
            let room = size(AvailableSpace::MinContent, AvailableSpace::MinContent);
            faded.prepaint_as_root(bounds.origin, room, window, cx);
            faded
        };
        Some(Held {
            content,
            mask,
            ids: Vec::new(),
        })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        now: &mut Self::RequestLayoutState,
        held: &mut Option<Held>,
        window: &mut Window,
        cx: &mut App,
    ) {
        match (held.take(), now) {
            (Some(mut held), Some(now)) => {
                held.mask = held.mask.intersect(&window.content_mask());
                held.ids = ids(window);
                now.view.held.borrow_mut().push(held);
            }
            _ => {
                if let Some(content) = &mut self.content {
                    content.paint(window, cx);
                }
            }
        }
    }
}

/// The ids of the elements being drawn now, the outermost first.
fn ids(window: &mut Window) -> Vec<ElementId> {
    window.with_global_id("here".into(), |ids, _| ids[..ids.len() - 1].to_vec())
}

/// Run `f` inside elements with these `ids`.
fn with_ids(ids: &[ElementId], window: &mut Window, f: &mut dyn FnMut(&mut Window)) {
    match ids {
        [] => f(window),
        [id, rest @ ..] => window.with_id(id.clone(), |window| with_ids(rest, window, f)),
    }
}

/// An element that is laid out and placed already, to be painted inside
/// another.
struct Laid(AnyElement);

impl Element for Laid {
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
        (window.request_layout(Style::default(), [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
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
        self.0.paint(window, cx);
    }
}
