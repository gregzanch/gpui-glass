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
//! Words fade too, unless they are a [`LiquidText`]: that bends with the
//! drop it is in, as [`MorphStyle::text`] says.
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
use std::time::{Duration, Instant};

use gpui_kit::*;

use crate::motion::{child_id, lerp};

mod droplets;
mod drops;
#[cfg(test)]
mod drops_tests;
mod fluid;
mod light;
mod plan;
mod shell;
mod style;
mod text;
#[cfg(test)]
mod text_tests;
mod water;
// gpui test windows need its test-support
#[cfg(all(test, feature = "test-support"))]
mod tests;

pub use droplets::{Droplet, Droplets};
use fluid::Rect;
use plan::{Course, Outline, Painted, Pose, Rest};
pub(crate) use plan::{Kind, Look};
use shell::{enter, scope, Held, PartNow, Probe, Scope, View};
pub(crate) use shell::{flying, note, Shelled};
pub use style::{MorphAlone, MorphEase, MorphStyle, MorphText};
pub use text::{add_text_outlines, LiquidText};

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
    /// How they move, if not as the rest do.
    style: Option<MorphStyle>,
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
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Morphs {
    pairs: Vec<Pair>,
    style: MorphStyle,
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
        self,
        from: impl IntoIterator<Item = A>,
        to: impl IntoIterator<Item = B>,
    ) -> Self
    where
        A: Into<ElementId>,
        B: Into<ElementId>,
    {
        self.pair(from, to, None)
    }

    /// [`morph`](Self::morph) for parts that move in a `style` of their
    /// own. Its `seconds` and `alone` are not used: all parts of a change
    /// share its time.
    pub fn morph_with<A, B>(
        self,
        from: impl IntoIterator<Item = A>,
        to: impl IntoIterator<Item = B>,
        style: MorphStyle,
    ) -> Self
    where
        A: Into<ElementId>,
        B: Into<ElementId>,
    {
        self.pair(from, to, Some(style.sound()))
    }

    fn pair<A: Into<ElementId>, B: Into<ElementId>>(
        mut self,
        from: impl IntoIterator<Item = A>,
        to: impl IntoIterator<Item = B>,
        style: Option<MorphStyle>,
    ) -> Self {
        self.pairs.push(Pair {
            from: from.into_iter().map(Into::into).collect(),
            to: to.into_iter().map(Into::into).collect(),
            style,
        });
        self
    }

    /// How the parts move, [`MorphStyle::classic`] unless told. It has a
    /// time and a stickiness of its own, so [`seconds`](Self::seconds) and
    /// [`stretch`](Self::stretch) count only when they come after it.
    pub fn style(mut self, style: MorphStyle) -> Self {
        self.style = style.sound();
        self
    }

    /// How long the change takes, in seconds: [`MORPH_S`] unless told. At
    /// 0 the next view is there at once.
    pub fn seconds(mut self, seconds: f32) -> Self {
        self.style.seconds = seconds;
        self
    }

    /// How far two shapes still hold on to each other, in points:
    /// [`STRETCH`] unless told. More is stickier; at 0 they only overlap.
    pub fn stretch(mut self, points: f32) -> Self {
        self.style.neck = if points.is_finite() {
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
    /// The view the change is from and how far it has come, when the app
    /// says so itself.
    held: Option<(K, f32)>,
    outlines: bool,
    on_frame: Option<OnFrame>,
}

type OnFrame = Box<dyn FnOnce(MorphFrame, &mut Window, &mut App)>;

/// What a frame of a change took: [`ViewTransition::on_frame`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorphFrame {
    /// How far the change has come, 0 to 1 in time.
    pub progress: f32,
    /// How many shapes the transition drew.
    pub shapes: usize,
    /// How many points their outlines have.
    pub points: usize,
    /// The time it took to work the shapes out. Drawing the two views is
    /// not in it. Nothing for a frame that stands still.
    pub took: Duration,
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
            held: None,
            outlines: false,
            on_frame: None,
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

    /// [`morph`](Self::morph) in a style of its own: [`Morphs::morph_with`].
    pub fn morph_with<A, B>(
        self,
        from: impl IntoIterator<Item = A>,
        to: impl IntoIterator<Item = B>,
        style: MorphStyle,
    ) -> Self
    where
        A: Into<ElementId>,
        B: Into<ElementId>,
    {
        ViewTransition {
            morphs: self.morphs.morph_with(from, to, style),
            ..self
        }
    }

    /// How the parts move: [`Morphs::style`].
    pub fn morph_style(self, style: MorphStyle) -> Self {
        ViewTransition {
            morphs: self.morphs.style(style),
            ..self
        }
    }

    /// Hold the change from the view `from` at `t`, 0 to 1, instead of
    /// letting time run: for a gesture, or to look at one frame. At 0 the
    /// view `from` is on show, at 1 the one the key names. Once this is no
    /// longer called the change goes on from where it was held, to the view
    /// the key names then: give `from` as the key to let it go back.
    ///
    /// It holds with less motion asked for too, since it is the user who
    /// moves it.
    pub fn progress(mut self, from: K, t: f32) -> Self {
        self.held = Some((
            from,
            if t.is_finite() {
                t.clamp(0.0, 1.0)
            } else {
                1.0
            },
        ));
        self
    }

    /// Mark the points of the outlines during a change, in one color for a
    /// shape on its own and in another where shapes have run together.
    pub fn show_outlines(mut self, show: bool) -> Self {
        self.outlines = show;
        self
    }

    /// Hear what each frame of a change took. Called while it is drawn, so
    /// do not change what is on show from it without a reason to stop.
    pub fn on_frame(mut self, f: impl FnOnce(MorphFrame, &mut Window, &mut App) + 'static) -> Self {
        self.on_frame = Some(Box::new(f));
        self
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
    /// Whether it turned round: it then goes back over the way it was
    /// planned with, which is not the one from here to there.
    turned: bool,
    leaving: Measured,
    arriving: Measured,
    /// Where the first view was when this change cut another short.
    carried: Option<Rc<Carried>>,
    plan: Option<Rc<Plan>>,
    /// The shapes drawn last, and where on the way that was.
    drawn: Option<(f32, Rc<Vec<Painted>>)>,
}

/// A view as last laid out.
#[derive(Clone, Default)]
struct Measured {
    parts: Rc<Vec<Rest>>,
    height: Rc<Cell<f32>>,
}

/// A view caught on its way.
struct Carried {
    parts: Vec<(ElementId, Rect, Vec<Look>)>,
    poses: Vec<(ElementId, Pose)>,
    shapes: Rc<Vec<Painted>>,
    /// How much of the view could be seen.
    alpha: f32,
}

/// Who goes where, worked out once and kept while nothing it depends on
/// changes.
struct Plan {
    morphs: Morphs,
    courses: Vec<Course>,
    /// How far each part of the first view was from its place when the
    /// change set off.
    moved: Vec<[f32; 2]>,
}

impl Plan {
    fn new(morphs: &Morphs, start: &[Rest], end: &[Rest], carried: Option<&Carried>) -> Plan {
        let mut moved = vec![[0.0; 2]; start.len()];
        let mut start = start.to_vec();
        for (rest, moved) in start.iter_mut().zip(&mut moved) {
            let there = carried.and_then(|c| c.parts.iter().find(|(id, ..)| *id == rest.id));
            if let Some((_, frame, looks)) = there {
                let ([x, y], [rx, ry]) = (frame.center(), rest.frame.center());
                *moved = [x - rx, y - ry];
                rest.frame = *frame;
                rest.looks.clone_from(looks);
            }
        }
        let mut groups = plan::groups(&morphs.pairs, &morphs.style, &start, end);
        for (i, rest) in start.iter().enumerate() {
            // one that was caught on its way fades where that was, and not
            // where it rests
            let caught = carried.is_some_and(|c| c.parts.iter().any(|(id, ..)| *id == rest.id));
            if caught && !groups.iter().any(|g| g.from.contains(&i)) {
                groups.push(plan::Group {
                    from: vec![i],
                    to: Vec::new(),
                    same: false,
                    style: morphs.style,
                });
            }
        }
        Plan {
            courses: groups
                .into_iter()
                .map(|group| Course::new(group, &start, end))
                .collect(),
            morphs: morphs.clone(),
            moved,
        }
    }

    /// Where the parts of one of the two views are at `p` of the way: the
    /// first one's if `first`. `alpha` is what the first view started with.
    fn poses(&self, first: bool, parts: &[Rest], p: f32, alpha: f32) -> Vec<(ElementId, Pose)> {
        let mut poses = Vec::new();
        for course in &self.courses {
            let group = course.group();
            for &i in if first { &group.from } else { &group.to } {
                let (Some(mut pose), Some(rest)) = (course.pose(first, i, p), parts.get(i)) else {
                    continue;
                };
                if first {
                    let [x, y] = self.moved[i];
                    pose.offset = [pose.offset[0] + x, pose.offset[1] + y];
                    pose.alpha *= alpha;
                }
                poses.push((rest.id.clone(), pose));
            }
        }
        poses
    }
}

impl Plan {
    /// The water that the part called `name` of one of the two views is
    /// seen through at `p` of the way: the first one's if `first`.
    fn water(&self, first: bool, parts: &[Rest], name: &ElementId, p: f32) -> Option<water::Water> {
        let i = parts.iter().position(|rest| rest.id == *name)?;
        let mut courses = self.courses.iter();
        courses.find_map(|course| course.water(first, i, parts[i].frame, p))
    }
}

/// Whether two measurements are the same but for rounding.
fn alike(a: &[Rest], b: &[Rest]) -> bool {
    let near = |a: Rect, b: Rect| {
        let [x, y, w, h] = [a.x - b.x, a.y - b.y, a.w - b.w, a.h - b.h].map(f32::abs);
        x.max(y).max(w).max(h) < 0.01
    };
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            a.id == b.id
                && near(a.frame, b.frame)
                && a.looks.len() == b.looks.len()
                && a.looks.iter().zip(&b.looks).all(|(a, b)| {
                    let there = Look { rect: b.rect, ..*a };
                    near(a.rect, b.rect) && there == *b
                })
        })
}

impl<K> Flight<K> {
    fn new(from: K, height: f32, now: Instant, carried: Option<Rc<Carried>>) -> Flight<K> {
        Flight {
            from,
            t: 0.0,
            last: now,
            measured: false,
            turned: false,
            leaving: Measured {
                height: Rc::new(Cell::new(height)),
                ..Measured::default()
            },
            arriving: Measured::default(),
            carried,
            plan: None,
            drawn: None,
        }
    }

    /// Go back the way it came.
    fn turn(&mut self, from: K) {
        self.from = from;
        self.t = 1.0 - self.t;
        self.turned = !self.turned;
        std::mem::swap(&mut self.leaving, &mut self.arriving);
    }

    /// How far along the way it was planned with it is.
    fn place(&self) -> f32 {
        if self.turned {
            1.0 - self.t
        } else {
            self.t
        }
    }

    /// How much of the first view could be seen at the start.
    fn first_alpha(&self) -> f32 {
        self.carried.as_ref().map_or(1.0, |c| c.alpha)
    }

    /// The plan for `morphs`, the one there is if it still holds.
    fn planned(&mut self, morphs: &Morphs) -> Rc<Plan> {
        if let Some(plan) = self.plan.as_ref().filter(|p| p.morphs == *morphs) {
            return plan.clone();
        }
        let (start, end) = if self.turned {
            (&self.arriving, &self.leaving)
        } else {
            (&self.leaving, &self.arriving)
        };
        let plan = Plan::new(morphs, &start.parts, &end.parts, self.carried.as_deref());
        self.drawn = None;
        self.plan.insert(Rc::new(plan)).clone()
    }

    /// The view that is arriving, as it is now, for a change that sets off
    /// from it.
    fn caught(&self) -> Option<Rc<Carried>> {
        let (plan, p) = (self.plan.as_ref()?, self.place());
        let first = self.turned;
        let parts = &self.arriving.parts;
        let mut held = Vec::new();
        for course in &plan.courses {
            let group = course.group();
            for &i in if first { &group.from } else { &group.to } {
                if let (Some((frame, looks)), Some(rest)) = (course.now(first, i, p), parts.get(i))
                {
                    held.push((rest.id.clone(), frame, looks));
                }
            }
        }
        let fade = plan.morphs.style.fade;
        Some(Rc::new(Carried {
            parts: held,
            poses: plan.poses(first, parts, p, self.first_alpha()),
            shapes: self
                .drawn
                .as_ref()
                .map(|(_, s)| s.clone())
                .unwrap_or_default(),
            alpha: plan::arriving_alpha(self.t, fade),
        }))
    }

    /// Take what the views measured, and forget a plan it does not fit.
    fn measure(&mut self, leaving: Vec<Rest>, arriving: Vec<Rest>) {
        for (kept, found) in [
            (&mut self.leaving.parts, leaving),
            (&mut self.arriving.parts, arriving),
        ] {
            if !alike(kept, &found) {
                *kept = Rc::new(found);
                self.plan = None;
            }
        }
        self.measured = true;
    }
}

impl<K: Clone + PartialEq> Kept<K> {
    /// Take the frame at `now` showing `key`, and say whether a change is
    /// under way. The view on show is `shown` after it.
    fn step(&mut self, key: &K, held: Option<(K, f32)>, now: Instant, seconds: f32) -> bool {
        if let Some((from, t)) = held {
            return self.hold(key, from, t, now);
        }
        if seconds.is_nan() || seconds <= 0.0 {
            self.shown = key.clone();
            self.flight = None;
            return false;
        }
        if self.shown != *key {
            let from = std::mem::replace(&mut self.shown, key.clone());
            match &mut self.flight {
                Some(flight) if flight.from == *key => flight.turn(from),
                other => {
                    let caught = other.as_ref().and_then(Flight::caught);
                    *other = Some(Flight::new(from, self.height.get(), now, caught));
                }
            }
        }
        let Some(flight) = self.flight.as_mut() else {
            return false;
        };
        let step = now.saturating_duration_since(flight.last).as_secs_f32();
        flight.last = now;
        flight.t += if flight.measured && flight.t == 0.0 {
            step.min(FIRST_STEP)
        } else {
            step
        } / seconds;
        if flight.t >= 1.0 {
            self.flight = None;
        }
        self.flight.is_some()
    }

    /// [`step`](Self::step) for a change that the app moves itself.
    fn hold(&mut self, key: &K, from: K, t: f32, now: Instant) -> bool {
        if from == *key || t <= 0.0 || t >= 1.0 {
            self.shown = if t <= 0.0 { from } else { key.clone() };
            self.flight = None;
            return false;
        }
        let same = |f: &Flight<K>| f.from == from && !f.turned && self.shown == *key;
        if !self.flight.as_ref().is_some_and(same) {
            self.flight = Some(Flight::new(from, self.height.get(), now, None));
            self.shown = key.clone();
        }
        if let Some(flight) = &mut self.flight {
            flight.last = now;
            // the first frame only measures, and shows where it sets off
            flight.t = if flight.measured { t } else { 0.0 };
        }
        true
    }
}

/// One frame of a change. What there are two of is for the view that
/// leaves and then for the next one.
struct Moment<K> {
    from: K,
    t: f32,
    measured: bool,
    leaving: Measured,
    arriving: Measured,
    poses: [Vec<(ElementId, Pose)>; 2],
    alphas: [f32; 2],
    shapes: Rc<Vec<Painted>>,
    /// Whether the shapes were worked out for this frame.
    fresh: bool,
    /// The way both views are on, how far along it they are and whether
    /// they go back over it. `None` until they are measured.
    way: Option<(Rc<Plan>, f32, bool)>,
    /// How much of the bending text in each view there is.
    words: [f32; 2],
}

impl<K: Clone> Flight<K> {
    /// Everything there is to know for this frame.
    fn frame(&mut self, morphs: &Morphs) -> Moment<K> {
        let p = self.place();
        let fade = morphs.style.fade;
        let mut alphas = [
            plan::leaving_alpha(self.t, fade),
            plan::arriving_alpha(self.t, fade),
        ];
        // there has to be text to see the bend on, so words stay longer and
        // are clearer than what else the parts hold; but two paragraphs over
        // each other are neither, so not by much
        let longer = (fade + 0.06).min(1.0);
        let mut words = [
            plan::leaving_alpha(self.t, longer).sqrt(),
            plan::arriving_alpha(self.t, longer).sqrt(),
        ];
        for alphas in [&mut alphas, &mut words] {
            alphas[usize::from(self.turned)] *= self.first_alpha();
        }
        let mut way = None;
        let (poses, shapes, fresh) = match (&self.carried, self.measured) {
            // nothing is known of the next view yet: the first stays as it
            // was caught
            (Some(carried), false) => (
                [carried.poses.clone(), Vec::new()],
                carried.shapes.clone(),
                false,
            ),
            _ => {
                let plan = self.planned(morphs);
                let alpha = self.first_alpha();
                let poses = [
                    plan.poses(!self.turned, &self.leaving.parts, p, alpha),
                    plan.poses(self.turned, &self.arriving.parts, p, alpha),
                ];
                let kept = self.drawn.as_ref().filter(|(at, _)| *at == p);
                let (shapes, fresh) = match kept {
                    Some((_, shapes)) => (shapes.clone(), false),
                    None => {
                        let shapes = plan.courses.iter().flat_map(|c| c.paint(p));
                        (Rc::new(shapes.collect::<Vec<_>>()), true)
                    }
                };
                self.drawn = Some((p, shapes.clone()));
                way = Some((plan, p, self.turned));
                (poses, shapes, fresh)
            }
        };
        Moment {
            from: self.from.clone(),
            t: self.t,
            measured: self.measured,
            leaving: self.leaving.clone(),
            arriving: self.arriving.clone(),
            poses,
            alphas,
            shapes,
            fresh,
            way,
            words,
        }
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
            self.morphs.style.seconds
        };
        let (shown, running, height) = kept.update(cx, |kept, _| {
            let mut running = kept.step(&self.key, self.held.clone(), now, seconds);
            if let Source::Drawn { leaving, busy, .. } = &self.source {
                // the change is over if the view it is from is not there
                let from = kept.flight.as_ref().map(|f| &f.from);
                running = running && leaving.as_ref().map(|(key, _)| key) == from;
                if !running {
                    kept.flight = None;
                }
                busy.store(running, Ordering::Relaxed);
            }
            (kept.shown.clone(), running, kept.height.clone())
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
        if !running {
            let content = draw(&shown, false, window, cx);
            frame.style().refine(&self.style);
            return frame.child(page(&shown, content, height));
        }
        let begun = Instant::now();
        let style = self.morphs.style;
        let now = kept.update(cx, |kept, _| {
            kept.flight
                .as_mut()
                .map(|flight| flight.frame(&self.morphs))
        });
        let Some(Moment {
            from,
            t,
            measured,
            leaving,
            arriving,
            poses,
            shapes,
            alphas,
            fresh,
            way,
            words,
        }) = now
        else {
            return frame;
        };
        // a change that is held stands still once both views are measured
        if self.held.is_none() || !measured {
            window.request_animation_frame();
        }
        if let Some(heard) = self.on_frame {
            let report = MorphFrame {
                progress: t,
                shapes: shapes.len(),
                points: shapes.iter().map(Painted::points).sum(),
                took: if fresh {
                    begun.elapsed()
                } else {
                    Duration::ZERO
                },
            };
            heard(report, window, cx);
        }
        // the view that leaves is the first of the way, unless it turned
        let turned = way.as_ref().is_some_and(|(.., turned)| *turned);
        let mut seen = [(!turned, &leaving), (turned, &arriving)].into_iter();
        let views = poses.map(|poses| {
            let view = View::new(poses);
            Rc::new(match (&way, seen.next()) {
                (Some((plan, p, _)), Some((first, measured))) => {
                    let (plan, p, parts) = (plan.clone(), *p, measured.parts.clone());
                    view.through(move |name| plan.water(first, &parts, name, p))
                }
                _ => view,
            })
        });
        let drawn = [
            (&from, true, &leaving, alphas[0]),
            (&shown, false, &arriving, alphas[1]),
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
            lerp(leaving.height.get(), arriving.height.get(), style.travel(t))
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
            shapes,
            outlines: self.outlines,
            bleed: BLEED
                + if style.drops {
                    style.wobble + style.arc.abs()
                } else {
                    0.0
                }
                + style.cast(),
            alphas,
            turned,
            words,
            measured: Some(Box::new(move |leaving, arriving, cx| {
                kept.update(cx, |kept, _| {
                    if let Some(flight) = &mut kept.flight {
                        flight.measure(leaving, arriving);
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
    shapes: Rc<Vec<Painted>>,
    /// Whether to mark the points of the outlines.
    outlines: bool,
    /// How far past its bounds it draws, in points.
    bleed: f32,
    /// How much of each view there is, and whether the one that leaves is
    /// the second of the way.
    alphas: [f32; 2],
    turned: bool,
    /// How much of the bending text in each there is.
    words: [f32; 2],
    measured: Option<OnMeasured>,
}

impl Stage {
    fn mask(&self, bounds: Bounds<Pixels>) -> ContentMask<Pixels> {
        ContentMask {
            bounds: bounds.extend(Edges::all(px(self.bleed))),
        }
    }

    /// Draw the text that bends, the old under the new.
    fn paint_texts(&self, origin: Point<Pixels>, window: &mut Window) {
        let [leaving, arriving] = [0, 1].map(|i| self.views[i].texts.take());
        // words that are in the same part of both views have nothing to
        // turn into: they are drawn once, and only move
        let kept = |text: &text::Seen, others: &[text::Seen]| {
            let same = |other: &text::Seen| other.part == text.part && other.text == text.text;
            text.water.same && others.iter().any(same)
        };
        for text in leaving.iter().filter(|text| !kept(text, &arriving)) {
            let show = text::Showing {
                alpha: self.alphas[0],
                words: self.words[0],
                second: self.turned,
                stays: false,
            };
            text::paint(text, show, origin, window);
        }
        for text in &arriving {
            let show = text::Showing {
                alpha: self.alphas[1],
                words: self.words[1],
                second: !self.turned,
                stays: kept(text, &leaving),
            };
            text::paint(text, show, origin, window);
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
        let mask = self.mask(bounds);
        window.with_content_mask(Some(mask), |window| {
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
        let mask = self.mask(bounds);
        window.with_content_mask(Some(mask), |window| {
            for page in &mut self.pages {
                page.paint(window, cx);
            }
            for shape in self.shapes.iter() {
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
            self.paint_texts(bounds.origin, window);
            if self.outlines {
                for shape in self.shapes.iter() {
                    mark_points(shape, bounds.origin, window, cx);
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

impl Painted {
    /// How many points its outline has; none for a plain box.
    fn points(&self) -> usize {
        match &self.outline {
            Outline::Box(_) => 0,
            Outline::Lines(outer, inner) => outer.iter().chain(inner).map(Vec::len).sum(),
        }
    }
}

/// Dots on the points of a shape's outline, or on the corners of a box.
fn mark_points(shape: &Painted, origin: Point<Pixels>, window: &mut Window, cx: &App) {
    let p = crate::theme::pal(cx);
    let mut dot = |[x, y]: [f32; 2], color: Rgba| {
        let r = 1.25;
        let at = placed(Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), origin);
        window.paint_quad(quad(
            at,
            Corners::all(px(r)),
            color,
            Edges::default(),
            transparent_black(),
            BorderStyle::Solid,
        ));
    };
    match &shape.outline {
        Outline::Box(d) => {
            let r = d.rect;
            for at in [
                [r.x, r.y],
                [r.right(), r.y],
                [r.right(), r.bottom()],
                [r.x, r.bottom()],
            ] {
                dot(at, p.blue);
            }
        }
        Outline::Lines(outer, _) => {
            let color = if shape.drops > 1 { p.warn } else { p.blue };
            outer.iter().flatten().for_each(|&at| dot(at, color));
        }
    }
}

fn paint_shape(shape: &Painted, origin: Point<Pixels>, window: &mut Window) {
    let Painted {
        outline,
        fill,
        edge,
        edge_w,
        lights,
        ..
    } = shape;
    let (fill, edge, edge_w) = (*fill, *edge, *edge_w);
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
            let rim = lights.any().then(|| light::Rim::new(outer));
            if let Some(rim) = &rim {
                light::paint_shadow(rim, lights, origin, window);
            }
            if let Some(path) = path(&[outer]).filter(|_| fill.a > 0.0) {
                window.paint_path(path, fill);
            }
            if edge.a > 0.0 && edge_w > 0.0 {
                if let Some(path) = path(&[outer, inner]) {
                    window.paint_path(path, edge);
                }
            }
            if let Some(rim) = &rim {
                light::paint_lights(rim, lights, origin, window);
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

/// A box of the app's own that a transition can draw in its place.
pub trait MorphBox: Styled + ParentElement + Sized {
    /// Let a [`ViewTransition`] take over this element's fill and border
    /// while it moves, as it does with the crate's buttons: only what is
    /// inside fades, and the box flows. Call it after the fill, the border
    /// and the corners are set and before the first child. At rest it
    /// changes nothing.
    ///
    /// The fill has to be one color and the border as wide on all sides.
    /// For an element that cannot do without its box, such as one of
    /// another crate, say what it looks like with
    /// [`morph_shape`](MorphPart::morph_shape).
    ///
    /// ```no_run
    /// use gpui_glass::prelude::*;
    ///
    /// # fn card(cx: &App) -> impl IntoElement {
    /// div()
    ///     .p(px(12.0))
    ///     .rounded(px(12.0))
    ///     .bg(pal(cx).chip)
    ///     .morph_box()
    ///     .child("A card")
    ///     .morph_part("card")
    /// # }
    /// ```
    fn morph_box(self) -> Self {
        // the box needs something to sit in
        let boxed = if flying() { self.relative() } else { self };
        boxed.shell(Kind::Body, px(0.0))
    }
}

impl<E: Styled + ParentElement> MorphBox for E {}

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
        // gpui puts an element on a whole device pixel: move it by as much
        // here, or it would seem to rest a little beside its place
        let scale = window.scale_factor().max(0.01);
        let offset = offset.map(|v| px((v * scale).round() / scale));
        let offset = point(offset[0], offset[1]);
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
            bounds: placed(pose.clip, origin).extend(Edges::all(px(if pose.alpha >= 1.0 {
                4.0
            } else {
                0.0
            }))),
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
