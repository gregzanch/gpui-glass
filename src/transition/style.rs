//! How a change moves: every number a [`ViewTransition`](super::ViewTransition)
//! can be tuned with, and a few good sets of them.

use super::{MORPH_S, STRETCH};
use crate::motion::{ease_in_out, lerp};

/// How wide the light on a rim is unless told, in points.
const RIM: f32 = 1.5;

/// The lights and shadows on a shape at one point of the way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Lights {
    pub shine: f32,
    pub glint: f32,
    pub backlight: f32,
    pub shade: f32,
    pub shadow: f32,
    /// Where the light is, in degrees clockwise from above.
    pub from: f32,
    pub rim: f32,
    pub reach: f32,
    pub far: f32,
    pub soft: f32,
}

impl Lights {
    /// Whether there is any: a shape with none can be a plain box.
    pub fn any(&self) -> bool {
        self.shine + self.glint + self.backlight + self.shade + self.shadow > 0.0
    }

    /// The way to the light, one point long.
    pub fn way(&self) -> [f32; 2] {
        let (sin, cos) = self.from.to_radians().sin_cos();
        [sin, -cos]
    }
}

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

/// What the words of a [`LiquidText`](super::LiquidText) do while the part
/// they are in turns into another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MorphText {
    /// They keep their shape and fade, as any other content does.
    #[default]
    Fade,
    /// Whole letters are carried along by the water. It works with every
    /// font and costs no more than the text at rest.
    Drift,
    /// The letters themselves bend, as if they were seen through the drop.
    /// It needs the outlines of the font: see
    /// [`add_text_outlines`](super::add_text_outlines). Letters it has none
    /// for drift.
    Lens,
    /// As `Lens`, and the old words turn into the new ones where a ring of
    /// water runs out across them, instead of all at once.
    Wave,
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
    /// backwards, and only `seconds`, `neck`, `fade`, `alone`, the lights
    /// and shadows, and what is about text have a say.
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
    /// gone at both ends of the change, and so are the other lights and the
    /// shadows below.
    pub shine: f32,
    /// Where the light comes from, in degrees clockwise from straight
    /// above. The rim, the glint, the shade and the shadow all follow it.
    pub light: f32,
    /// How wide the light on the rim is, in points.
    pub rim: f32,
    /// How far across the shape the light on the rim reaches, 0 to 1.
    pub rim_reach: f32,
    /// How bright the glint is, 0 to 1: a crescent just inside the rim on
    /// the side of the light.
    pub glint: f32,
    /// How bright the light is that comes out on the far side, 0 to 1, as
    /// it does from a drop of water.
    pub backlight: f32,
    /// How dark the inside is on the side away from the light, 0 to 1.
    pub shade: f32,
    /// How dark the shadow is that a moving shape casts, 0 to 1.
    pub shadow: f32,
    /// How far the shadow falls, in points.
    pub shadow_far: f32,
    /// How soft the edge of the shadow is, in points.
    pub shadow_soft: f32,
    /// What the words of a [`LiquidText`](super::LiquidText) do. The six
    /// numbers after this are for them alone.
    pub text: MorphText,
    /// How well a block of text keeps to the shape it is in, 0 to 1: at 1
    /// it is pressed together and drawn out with it.
    pub squeeze: f32,
    /// How strongly the curved edge of a drop bends the text behind it, in
    /// points. Above 0 the middle is magnified, below 0 it is made smaller.
    /// It is held to what does not fold the text over itself.
    pub refraction: f32,
    /// How far in from the edge the drop is curved, in points.
    pub lens: f32,
    /// How far the ring that runs across the text moves it, in points.
    pub ripple: f32,
    /// The length of the waves of that ring, in points.
    pub ripple_length: f32,
    /// How far the bent text comes apart into colors, 0 to 1.
    pub dispersion: f32,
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
            text: MorphText::Fade,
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
            light: 0.0,
            rim: RIM,
            rim_reach: 0.6,
            glint: 0.0,
            backlight: 0.0,
            shade: 0.0,
            shadow: 0.0,
            shadow_far: 6.0,
            shadow_soft: 16.0,
            text: MorphText::Lens,
            squeeze: 0.8,
            refraction: 5.0,
            lens: 40.0,
            ripple: 2.5,
            ripple_length: 48.0,
            dispersion: 0.25,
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
            refraction: 9.0,
            lens: 70.0,
            ripple: 1.5,
            ripple_length: 90.0,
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
            ripple: 1.5,
            dispersion: 0.0,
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
            light -360.0 360.0
            rim 0.25 12.0
            rim_reach 0.05 1.0
            glint 0.0 1.0
            backlight 0.0 1.0
            shade 0.0 1.0
            shadow 0.0 1.0
            shadow_far 0.0 60.0
            shadow_soft 0.0 60.0
            squeeze 0.0 1.0
            refraction -40.0 40.0
            lens 4.0 200.0
            ripple 0.0 40.0
            ripple_length 8.0 400.0
            dispersion 0.0 1.0
        }
    }

    /// The lights and shadows, `by` as strong as they get.
    pub(super) fn lights(&self, by: f32) -> Lights {
        // what is too faint to see is not worth a path
        let strong = |v: f32| if v * by > 0.004 { v * by } else { 0.0 };
        Lights {
            shine: strong(self.shine),
            glint: strong(self.glint),
            backlight: strong(self.backlight),
            shade: strong(self.shade),
            shadow: strong(self.shadow),
            from: self.light,
            rim: self.rim,
            reach: self.rim_reach,
            far: self.shadow_far,
            soft: self.shadow_soft,
        }
    }

    /// How far past a shape its shadow can be seen, in points.
    pub(super) fn cast(&self) -> f32 {
        if self.shadow > 0.0 {
            self.shadow_far + self.shadow_soft
        } else {
            0.0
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
