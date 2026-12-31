//! How a change moves: every number a [`ViewTransition`](super::ViewTransition)
//! can be tuned with, and a few good sets of them.

use super::{MORPH_S, STRETCH};
use crate::motion::{ease_in_out, lerp};

/// How the parts of a view speed up and slow down on their way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MorphEase {
    /// The same speed all the way.
    Linear,
    /// Starts and stops gently.
    #[default]
    Gentle,
    /// Starts at once and slows down into its place.
    Quick,
}

impl MorphEase {
    pub(super) fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            MorphEase::Linear => t,
            MorphEase::Gentle => ease_in_out(t),
            MorphEase::Quick => 1.0 - (1.0 - t).powi(3),
        }
    }
}

/// What a named part does that has no part to turn into, or to come from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MorphAlone {
    /// It fades where it is.
    #[default]
    Fade,
    /// It fades and slides a little, up into its place and on up out of it.
    Slide,
    /// It fades as its shape grows from its middle, or shrinks to it.
    Scale,
    /// It buds off the part nearest to it that is changing, or runs into
    /// it. With none in its view it does what `Scale` does.
    Bud,
}

/// How the parts of one view turn into those of the next.
///
/// Start from [`classic`](Self::classic), [`rain`](Self::rain),
/// [`syrup`](Self::syrup) or [`snappy`](Self::snappy) and change what you
/// like. End a literal with one of them, so that it still compiles when a
/// later version adds a field:
///
/// ```
/// use gpui_glass::transition::{MorphStyle, Morphs};
///
/// let style = MorphStyle { neck: 42.0, wobble: 7.0, ..MorphStyle::rain() };
/// let morphs = Morphs::new().morph(["copy", "paste"], ["send"]).style(style);
/// ```
///
/// Times other than `seconds` are shares of the whole change, 0 to 1.
/// Lengths are in points. A number out of range is held to the nearest one
/// that works, and one that is not a number takes its value from `rain`.
/// `cargo run --example morph_lab` has a slider for each of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorphStyle {
    /// How long the change takes, in seconds. At 0 the next view is there
    /// at once.
    pub seconds: f32,
    /// Whether shapes move as drops of water do. Without it they blend
    /// evenly from the one view to the other, a split is a merge run
    /// backwards, and only `seconds`, `neck`, `fade`, `alone` and `shine`
    /// have a say.
    pub drops: bool,
    /// How parts speed up and slow down on the way.
    pub ease: MorphEase,
    /// When drops that merge touch.
    pub meet: f32,
    /// When a drop that splits comes apart.
    pub pinch: f32,
    /// The share of the time after that, or of the whole move of a part
    /// that goes alone, that is left for the wobble.
    pub settle: f32,
    /// How far apart in time the drops of a group arrive, or leave.
    pub stagger: f32,
    /// How far the back of a part on its way trails its front.
    pub lag: f32,
    /// How far a part swings out of the straight line on its way, in
    /// points. Below 0 it swings to the other side.
    pub arc: f32,
    /// The gap across which two drops reach for each other, in points. A
    /// neck forms over it when `neck` is more than twice as much.
    pub join: f32,
    /// The gap at which a drop that splits lets go, in points. More than
    /// `join`, as with water.
    pub release: f32,
    /// How thick the neck between two drops is: the distance over which
    /// their outlines blend, in points.
    pub neck: f32,
    /// How long a neck takes to open, and what is left of one to draw back.
    pub snap: f32,
    /// How round a part is drawn up on its way: 0 keeps its shape, 1 makes
    /// it a ball.
    pub roundness: f32,
    /// How well drops keep their area as they run together.
    pub volume: f32,
    /// The size across of the small drop left behind when a neck breaks, in
    /// points. 0 for none.
    pub bead: f32,
    /// How far the edge of a drop swings after it merged, split or arrived,
    /// in points.
    pub wobble: f32,
    /// How many times it swings.
    pub bounces: f32,
    /// How fast the swinging dies down.
    pub damping: f32,
    /// When what the parts of the old view hold has faded. What the new
    /// ones hold comes up as long before the end.
    pub fade: f32,
    /// How bright the light on the rim of a moving shape is, 0 to 1. It is
    /// gone at both ends of the change.
    pub shine: f32,
    /// What a named part with no partner does.
    pub alone: MorphAlone,
}

impl Default for MorphStyle {
    /// [`MorphStyle::classic`].
    fn default() -> Self {
        Self::classic()
    }
}

impl MorphStyle {
    /// An even blend from the one view to the other.
    pub const fn classic() -> Self {
        MorphStyle {
            seconds: MORPH_S,
            drops: false,
            neck: STRETCH,
            fade: 0.55,
            shine: 0.0,
            alone: MorphAlone::Fade,
            ..Self::rain()
        }
    }

    /// Raindrops on a window: they drift together, snap into one as they
    /// touch and wobble; they stretch, pinch off and spring back.
    pub const fn rain() -> Self {
        MorphStyle {
            seconds: 0.8,
            drops: true,
            ease: MorphEase::Gentle,
            meet: 0.42,
            pinch: 0.46,
            settle: 0.45,
            stagger: 0.15,
            lag: 0.18,
            arc: 0.0,
            join: 5.0,
            release: 14.0,
            neck: 36.0,
            snap: 0.08,
            roundness: 0.5,
            volume: 1.0,
            bead: 5.0,
            wobble: 5.0,
            bounces: 2.0,
            damping: 3.0,
            fade: 0.5,
            shine: 0.35,
            alone: MorphAlone::Scale,
        }
    }

    /// Something thick: long necks that part slowly, and hardly a wobble.
    pub const fn syrup() -> Self {
        MorphStyle {
            seconds: 1.2,
            meet: 0.38,
            pinch: 0.66,
            settle: 0.2,
            release: 26.0,
            neck: 64.0,
            snap: 0.28,
            roundness: 0.7,
            bead: 0.0,
            wobble: 1.5,
            bounces: 1.0,
            ..Self::rain()
        }
    }

    /// Short and dry, for a change that is made often.
    pub const fn snappy() -> Self {
        MorphStyle {
            seconds: 0.4,
            ease: MorphEase::Quick,
            meet: 0.34,
            pinch: 0.38,
            settle: 0.4,
            stagger: 0.0,
            lag: 0.12,
            join: 4.0,
            release: 9.0,
            neck: 26.0,
            roundness: 0.3,
            bead: 0.0,
            wobble: 2.5,
            bounces: 1.5,
            shine: 0.0,
            ..Self::rain()
        }
    }

    /// The same with every number in the range that works.
    pub(super) fn sound(self) -> Self {
        let plain = Self::rain();
        let hold = |v: f32, or: f32, lo: f32, hi: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        macro_rules! held {
            ($($field:ident $lo:literal $hi:literal)*) => {
                MorphStyle { $($field: hold(self.$field, plain.$field, $lo, $hi),)* ..self }
            };
        }
        held! {
            meet 0.05 0.9
            pinch 0.05 0.9
            settle 0.0 0.9
            stagger 0.0 0.8
            lag 0.0 0.7
            arc -400.0 400.0
            join 0.0 60.0
            release 0.0 80.0
            neck 0.0 200.0
            snap 0.005 0.6
            roundness 0.0 1.0
            volume 0.0 1.0
            bead 0.0 40.0
            wobble 0.0 40.0
            bounces 0.0 12.0
            damping 0.0 20.0
            fade 0.05 1.0
            shine 0.0 1.0
        }
    }

    /// How far a part that goes alone has come at `t`.
    pub(super) fn travel(&self, t: f32) -> f32 {
        if self.drops {
            self.ease.at(t / (1.0 - self.settle))
        } else {
            ease_in_out(t)
        }
    }

    /// The swing at `t` of the way through the wobble, in points: nothing
    /// at both ends, and first inward.
    pub(super) fn swing(&self, t: f32) -> f32 {
        if t <= 0.0 || t >= 1.0 {
            return 0.0;
        }
        let turns = std::f32::consts::TAU * self.bounces * t;
        // whatever is left at the end is let out, so that it lands
        let out = lerp(1.0, 0.0, ((t - 0.6) / 0.4).max(0.0));
        self.wobble * (-self.damping * t).exp() * turns.sin() * out
    }
}
