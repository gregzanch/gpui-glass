//! What becomes what, and where everything is at a point of the way.
//!
//! The two views are measured where they rest. The app's pairs are matched
//! to the parts that are there ([`groups`]), each group's shapes are
//! matched to each other ([`flows`]), and from then on a frame is a
//! function of one number: how far the change has come. It reads the same
//! backwards, which is what lets a change turn round on its way.

use gpui_kit::{ElementId, Rgba};

use super::drops::{glide, lie_across, pool, roundness};
use super::fluid::{blobs, Drop, Fluid, Loop, Rect};
use super::style::{Lights, MorphAlone, MorphStyle, MorphText};
use super::water::Water;
use super::Pair;
use crate::motion::{ease_in_out, lerp};

/// What a shape is to its control. Shapes flow into shapes of their own
/// kind: a slider's handle into the handles of two sliders. Drawn in this
/// order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    /// The box of a button, a field or a card.
    Body,
    /// The rail of a slider, the track of a switch.
    Track,
    /// The part of a track that is filled.
    Fill,
    /// What glows round a handle.
    Halo,
    /// The handle.
    Handle,
}

/// One shape of a control, where it rests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub kind: Kind,
    /// Beside the transition's corner; filled in when it is reported.
    pub(super) rect: Rect,
    pub radius: f32,
    pub fill: Rgba,
    pub edge: Rgba,
    /// Width of the edge, drawn along the inside.
    pub edge_w: f32,
    /// Whether the control goes on drawing this itself while it moves (a
    /// stock component whose fill cannot be taken over). The flowing shape
    /// then comes up as the control fades.
    pub own: bool,
}

impl Look {
    /// A filled shape that the transition draws in the control's place.
    pub fn new(kind: Kind, radius: f32, fill: Rgba) -> Look {
        Look {
            kind,
            rect: Rect::default(),
            radius,
            fill,
            edge: Rgba::default(),
            edge_w: 0.0,
            own: false,
        }
    }

    /// A filled shape that the control goes on drawing.
    pub fn own(kind: Kind, radius: f32, fill: Rgba) -> Look {
        Look {
            own: true,
            ..Look::new(kind, radius, fill)
        }
    }

    /// With an edge, 1 point wide.
    pub fn edged(self, edge: Rgba) -> Look {
        Look {
            edge,
            edge_w: if edge.a > 0.0 { 1.0 } else { 0.0 },
            ..self
        }
    }
}

/// A part of a view, where it rests.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Rest {
    pub id: ElementId,
    pub frame: Rect,
    pub looks: Vec<Look>,
}

/// Parts of the view that leaves and the parts of the next view they
/// become, as places in the two lists.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Group {
    pub from: Vec<usize>,
    pub to: Vec<usize>,
    /// The same part in both views: it moves, and does not fade.
    pub same: bool,
    /// How it moves.
    pub style: MorphStyle,
}

/// Match `pairs` to the parts on either side. A pair holds in both
/// directions; one with nothing on a side is left out, and so is a part an
/// earlier pair has taken. Parts with the same name in both views that no
/// pair has taken go to each other. What is left has a group of its own
/// with nothing on the other side, unless it only fades. `style` is for
/// all that have none of their own.
pub(super) fn groups(pairs: &[Pair], style: &MorphStyle, old: &[Rest], new: &[Rest]) -> Vec<Group> {
    let (mut old_free, mut new_free) = (vec![true; old.len()], vec![true; new.len()]);
    let find = |ids: &[ElementId], rests: &[Rest], free: &[bool]| -> Vec<usize> {
        let mut found: Vec<usize> = Vec::new();
        for id in ids {
            let at = rests.iter().position(|r| r.id == *id);
            if let Some(i) = at.filter(|&i| free[i] && !found.contains(&i)) {
                found.push(i);
            }
        }
        found
    };
    let mut groups = Vec::new();
    for Pair {
        from,
        to,
        style: own,
    } in pairs
    {
        for (a, b) in [(from, to), (to, from)] {
            let from = find(a, old, &old_free);
            let to = find(b, new, &new_free);
            if from.is_empty() || to.is_empty() {
                continue;
            }
            from.iter().for_each(|&i| old_free[i] = false);
            to.iter().for_each(|&i| new_free[i] = false);
            let same = from.len() == 1 && to.len() == 1 && old[from[0]].id == new[to[0]].id;
            let style = own.unwrap_or(*style);
            groups.push(Group {
                from,
                to,
                same,
                style,
            });
            break;
        }
    }
    for (i, rest) in old.iter().enumerate() {
        if !old_free[i] {
            continue;
        }
        let twin = new.iter().position(|r| r.id == rest.id);
        if let Some(j) = twin.filter(|&j| new_free[j]) {
            (old_free[i], new_free[j]) = (false, false);
            groups.push(Group {
                from: vec![i],
                to: vec![j],
                same: true,
                style: *style,
            });
        }
    }
    if style.alone != MorphAlone::Fade {
        let paired = groups.len();
        for (leaves, rests, free) in [(true, old, &old_free), (false, new, &new_free)] {
            for i in (0..rests.len()).filter(|&i| free[i]) {
                lonely(&mut groups, paired, style, leaves, rests, i);
            }
        }
    }
    groups
}

/// Find part `i`, which has no partner, something to do. `paired` is how
/// many of the groups have two sides.
fn lonely(
    groups: &mut Vec<Group>,
    paired: usize,
    style: &MorphStyle,
    leaves: bool,
    rests: &[Rest],
    i: usize,
) {
    if style.alone == MorphAlone::Bud {
        let [x, y] = rests[i].frame.center();
        let far = |group: &Group| {
            let side = if leaves { &group.from } else { &group.to };
            let all = side.iter().map(|&j| {
                let [a, b] = rests[j].frame.center();
                (a - x).hypot(b - y)
            });
            all.fold(f32::INFINITY, f32::min)
        };
        // one that stays itself cannot also become something else
        let near = groups[..paired]
            .iter_mut()
            .filter(|g| !g.same)
            .min_by(|a, b| far(a).total_cmp(&far(b)));
        if let Some(group) = near {
            let side = if leaves {
                &mut group.from
            } else {
                &mut group.to
            };
            side.push(i);
            return;
        }
    }
    let (from, to) = if leaves {
        (vec![i], Vec::new())
    } else {
        (Vec::new(), vec![i])
    };
    groups.push(Group {
        from,
        to,
        same: false,
        style: *style,
    });
}

/// Several things on one side that are one thing on the other.
#[derive(Clone, Debug, PartialEq)]
struct Flow<T> {
    many: Vec<T>,
    one: T,
    /// The many are in the view that leaves: they merge. Else they split.
    merging: bool,
}

impl<T> Flow<T> {
    /// How far the many have come toward the one, for a change that has
    /// come `t` of its way.
    fn joined_at(&self, t: f32) -> f32 {
        if self.merging {
            t
        } else {
            1.0 - t
        }
    }
}

/// Share `from` out among `to`, in order: each of the shorter list takes a
/// run of the longer one.
fn flows<T: Copy>(from: &[T], to: &[T]) -> Vec<Flow<T>> {
    let merging = from.len() >= to.len();
    let (long, short) = if merging { (from, to) } else { (to, from) };
    if short.is_empty() {
        return Vec::new();
    }
    let mut flows: Vec<Flow<T>> = short
        .iter()
        .map(|&one| Flow {
            many: Vec::new(),
            one,
            merging,
        })
        .collect();
    for (i, &item) in long.iter().enumerate() {
        flows[i * short.len() / long.len()].many.push(item);
    }
    flows
}

/// 0 up to `a`, 1 from `b` on, and a gentle way between.
pub(super) fn smooth(a: f32, b: f32, t: f32) -> f32 {
    let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 at both ends of the way and 1 in the middle.
pub(super) fn swell(t: f32) -> f32 {
    (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin().max(0.0)
}

/// `a` to `b`, mixed as light (by what each covers), so that a clear color
/// adds nothing of its own.
fn blend(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let alpha = lerp(a.a, b.a, t);
    if alpha <= 0.0 {
        return Rgba { a: 0.0, ..b };
    }
    let channel = |x: f32, y: f32| lerp(x * a.a, y * b.a, t) / alpha;
    Rgba {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: alpha,
    }
}

pub(super) fn mean(colors: impl ExactSizeIterator<Item = Rgba> + Clone) -> Rgba {
    let n = colors.len().max(1) as f32;
    let alpha: f32 = colors.clone().map(|c| c.a).sum();
    if alpha <= 0.0 {
        return Rgba::default();
    }
    let sum = |of: fn(&Rgba) -> f32| colors.clone().map(|c| of(&c) * c.a).sum::<f32>() / alpha;
    Rgba {
        r: sum(|c| c.r),
        g: sum(|c| c.g),
        b: sum(|c| c.b),
        a: alpha / n,
    }
}

fn faded(color: Rgba, by: f32) -> Rgba {
    Rgba {
        a: color.a * by,
        ..color
    }
}

/// Where the many are when they have come `u` of the way to the one. With
/// `side_by_side` they first take a slice each of its place and then each
/// spreads over all of it, so that boxes arrive as neighbors and end as
/// one. A rail or a handle would be flattened by that: those go straight
/// there and sink into each other.
fn converge(many: &[Rect], one: Rect, u: f32, side_by_side: bool) -> Vec<Rect> {
    converge_by(many, one, u, ease_in_out(u), side_by_side)
}

/// [`converge`] with `move_t` of the way made.
fn converge_by(many: &[Rect], one: Rect, u: f32, move_t: f32, side_by_side: bool) -> Vec<Rect> {
    if many.len() == 1 || !side_by_side {
        return many.iter().map(|r| r.toward(one, move_t)).collect();
    }
    let across = lie_across(many.iter().copied());
    let length = |r: Rect| if across { r.w } else { r.h }.max(1.0);
    // slices go to them in the order they sit in, whatever their order here
    let mut order: Vec<usize> = (0..many.len()).collect();
    let place = |r: Rect| r.center()[if across { 0 } else { 1 }];
    order.sort_by(|&a, &b| place(many[a]).total_cmp(&place(many[b])));
    let total: f32 = many.iter().map(|&r| length(r)).sum();
    let filled = smooth(0.5, 1.0, u);
    let mut at = many.to_vec();
    let mut used = 0.0;
    for i in order {
        let share = length(many[i]) / total;
        let slice = if across {
            Rect::new(one.x + one.w * used, one.y, one.w * share, one.h)
        } else {
            Rect::new(one.x, one.y + one.h * used, one.w, one.h * share)
        };
        used += share;
        at[i] = many[i].toward(slice.toward(one, filled), move_t);
    }
    at
}

/// How much a rail thickens on its way, in points: a thin line has no body
/// to flow with, so it gathers into one.
const GATHER: f32 = 7.0;
/// How much shorter a rail that splits or merges gets on its way.
const DRAW_IN: f32 = 0.22;

/// A shape to draw, all of it in one color.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Painted {
    pub outline: Outline,
    pub fill: Rgba,
    pub edge: Rgba,
    pub edge_w: f32,
    pub lights: Lights,
    /// How many drops it is made of.
    pub drops: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Outline {
    /// A rounded rectangle on its own.
    Box(Drop),
    /// Drops that have run together: the outline, and the line the edge is
    /// drawn up to.
    Lines(Vec<Loop>, Vec<Loop>),
}

/// A look, the part it is of and that part's frame.
type Shape = (usize, Look, Rect);

/// The drop a look is, where it rests.
fn at_rest(look: &Look) -> Drop {
    Drop {
        rect: look.rect,
        radius: look.radius.min(look.rect.short() * 0.5),
    }
}

/// Drops on their way, before they are colored in.
struct Moving {
    drops: Vec<Drop>,
    fluid: Fluid,
    /// How far they have come toward the one, for their colors.
    near: f32,
    /// The area each stands for, if the outline is held to it.
    areas: Vec<f32>,
}

impl Flow<Shape> {
    /// Where the drops are at `t`.
    fn moving(&self, t: f32, same: bool, style: &MorphStyle) -> Moving {
        let one = self.one.1;
        let boxes = one.kind == Kind::Body;
        if !style.drops || (!boxes && self.many.len() > 1) {
            return self.blending(t, style);
        }
        let rests: Vec<Drop> = self.many.iter().map(|(_, l, _)| at_rest(l)).collect();
        let last = at_rest(&one);
        if let [only] = rests[..] {
            let (from, to) = if self.merging {
                (only, last)
            } else {
                (last, only)
            };
            // a handle is round already and a rail has no body to draw up
            let drop = glide(&from, &to, t, same || !boxes, style);
            return Moving {
                drops: vec![drop],
                fluid: Fluid::new(vec![drop], 0.0),
                near: self.joined_at(style.travel(t)),
                areas: Vec::new(),
            };
        }
        let pool = pool(&rests, &last, self.merging, t, style);
        Moving {
            fluid: pool.fluid(),
            near: pool.near,
            areas: pool.areas,
            drops: pool.drops,
        }
    }

    /// The drops at `t` when they blend evenly: all there is without
    /// `drops`, and what rails and handles do with it, which have to stay
    /// on each other.
    fn blending(&self, t: f32, style: &MorphStyle) -> Moving {
        let (u, move_t) = if style.drops {
            let u = self.joined_at(style.travel(t));
            (u, u)
        } else {
            let u = self.joined_at(t);
            (u, ease_in_out(u))
        };
        let bulge = swell(u);
        let several = self.many.len() > 1;
        let (_, one, one_frame) = self.one;
        let boxes = one.kind == Kind::Body;
        let frames: Vec<Rect> = self.many.iter().map(|(.., frame)| *frame).collect();
        let frames = converge_by(&frames, one_frame, u, move_t, boxes);
        let rects: Vec<Rect> = self.many.iter().map(|(_, look, _)| look.rect).collect();
        let mut rects = converge_by(&rects, one.rect, u, move_t, boxes);
        if several && !boxes {
            for (rect, frame) in rects.iter_mut().zip(&frames) {
                // drawn in toward the middle of its part, handle and all
                let middle = frame.center()[0];
                let [x, _] = rect.center();
                let shrink = 1.0 - DRAW_IN * bulge;
                let thin = rect.h < GATHER && rect.w > rect.h * 2.0;
                let w = if rect.w > rect.h * 2.0 {
                    rect.w * shrink
                } else {
                    rect.w
                };
                let h = rect.h + if thin { (GATHER - rect.h) * bulge } else { 0.0 };
                let [cx, cy] = [middle + (x - middle) * shrink, rect.center()[1]];
                *rect = Rect::new(cx - w * 0.5, cy - h * 0.5, w, h);
            }
        }
        let drops: Vec<Drop> = rects
            .iter()
            .zip(&self.many)
            .map(|(&rect, (_, look, _))| {
                // the corner as a share of the side, so that a pill stays
                // one at every size on the way
                let share = lerp(roundness(&at_rest(look)), roundness(&at_rest(&one)), move_t);
                Drop {
                    rect,
                    radius: rect.short() * share,
                }
            })
            .collect();
        let mut fluid = Fluid::new(drops.clone(), style.neck * bulge);
        if boxes {
            fluid = fluid.boxed();
        }
        Moving {
            drops,
            fluid,
            near: u,
            areas: Vec::new(),
        }
    }

    /// The shapes at `t`. `same` says that the part stays itself, so a look
    /// it draws itself needs no other.
    fn paint(&self, t: f32, style: &MorphStyle, same: bool, out: &mut Vec<Painted>) {
        let Moving {
            drops,
            fluid,
            near: u,
            areas,
        } = self.moving(t, same, style);
        let (several, one) = (self.many.len() > 1, self.one.1);
        // neighbors must agree on a color before they touch
        let shades = |of: fn(&Look) -> Rgba| -> Vec<Rgba> {
            let shown = |look: &Look, near: f32, leaving: bool| {
                // a look the control still draws comes up as that fades
                if !look.own {
                    of(look)
                } else if same {
                    faded(of(look), 0.0)
                } else if style.drops {
                    // the control may be in its place long before it shows
                    let there = if leaving {
                        leaving_alpha(t, style.fade)
                    } else {
                        arriving_alpha(t, style.fade)
                    };
                    faded(of(look), 1.0 - there)
                } else {
                    faded(of(look), smooth(0.0, 0.3, near))
                }
            };
            let looks = self.many.iter().map(|(_, look, _)| look);
            let many: Vec<Rgba> = looks.map(|look| shown(look, u, self.merging)).collect();
            let all = mean(many.iter().copied());
            let end = shown(&one, 1.0 - u, !self.merging);
            many.iter()
                .map(|&c| {
                    let c = blend(c, all, smooth(0.0, 0.25, u));
                    blend(c, end, smooth(0.15, 0.9, u))
                })
                .collect()
        };
        let (mut fills, mut edges) = (shades(|l| l.fill), shades(|l| l.edge));
        let widths: Vec<f32> = self
            .many
            .iter()
            .map(|(_, look, _)| lerp(look.edge_w, one.edge_w, u))
            .collect();
        let clear = |c: Rgba| c.a <= 0.001;
        if fills.iter().chain(&edges).all(|&c| clear(c)) {
            return;
        }
        let edge_w = widths.iter().copied().fold(0.0, f32::max);
        let lit = one.kind == Kind::Body && !same;
        let lights = if lit {
            style.lights(swell(t))
        } else {
            Lights::default()
        };
        if !lights.any() && (!several || !fluid.joined()) && drops.len() == self.many.len() {
            for (i, drop) in drops.into_iter().enumerate() {
                out.push(Painted {
                    outline: Outline::Box(drop),
                    fill: fills[i],
                    edge: edges[i],
                    edge_w: widths[i],
                    lights,
                    drops: 1,
                });
            }
            return;
        }
        // a bead is made of what its neighbors are
        let (fill, edge) = (mean(fills.iter().copied()), mean(edges.iter().copied()));
        fills.resize(drops.len(), fill);
        edges.resize(drops.len(), edge);
        let rects: Vec<Rect> = drops.iter().map(|d| d.rect).collect();
        let (outer, inner) = fluid.outline(if edge.a > 0.001 { edge_w } else { 0.0 });
        for mut blob in blobs(outer, inner, &rects) {
            if !areas.is_empty() {
                let want = blob.drops.iter().map(|&i| areas[i]).sum();
                blob.hold(want, style.volume, &drops);
            }
            let of = |colors: &[Rgba]| mean(blob.drops.iter().map(|&i| colors[i]));
            out.push(Painted {
                fill: of(&fills),
                edge: of(&edges),
                edge_w,
                drops: blob.drops.len(),
                outline: Outline::Lines(blob.outer, blob.inner),
                lights,
            });
        }
    }

    /// Whether the change starts at the one, and where the one is.
    fn starts_as_one(&self) -> bool {
        !self.merging
    }
}

/// Where a part's own content is on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    /// How far from where it rests, in points.
    pub offset: [f32; 2],
    pub alpha: f32,
    /// What it is cut to, for a content larger than its shape.
    pub clip: Rect,
}

/// One group on its way.
#[derive(Debug, PartialEq)]
pub(super) struct Course {
    group: Group,
    shapes: Vec<Flow<Shape>>,
    /// Shapes with none of their kind on the other side: in which view,
    /// in which part, and the shape.
    alone: Vec<(bool, usize, Look)>,
    frames: Vec<Flow<(usize, Rect)>>,
    /// Whether the parts are boxes, which arrive side by side.
    boxes: bool,
    /// The parts of a group with one side only, and their frames.
    lone: Vec<(usize, Rect)>,
}

/// How far a part that slides in or out goes, in points.
const SLIDE: f32 = 16.0;

impl Course {
    pub fn new(group: Group, old: &[Rest], new: &[Rest]) -> Course {
        let of = |parts: &[usize], rests: &[Rest]| -> Vec<Shape> {
            parts
                .iter()
                .flat_map(|&i| rests[i].looks.iter().map(move |&l| (i, l, rests[i].frame)))
                .collect()
        };
        let mut from = of(&group.from, old);
        let mut to = of(&group.to, new);
        // a box and a rail are each what their control is made of, so when
        // that is all there is, one becomes the other
        let has = |looks: &[Shape], kind| looks.iter().any(|(_, l, _)| l.kind == kind);
        let bare_rail = |looks: &[Shape]| has(looks, Kind::Track) && !has(looks, Kind::Body);
        let boxed = |looks: &mut [Shape]| {
            for (_, look, _) in looks.iter_mut().filter(|(_, l, _)| l.kind == Kind::Track) {
                look.kind = Kind::Body;
            }
        };
        match (bare_rail(&from), bare_rail(&to)) {
            (true, false) if !has(&to, Kind::Track) => boxed(&mut from),
            (false, true) if !has(&from, Kind::Track) => boxed(&mut to),
            _ => {}
        }
        // a part that says nothing of its shape still has a place for the
        // others to go to, or to come from
        let place = |parts: &[usize], rests: &[Rest], there: &[Shape]| -> Vec<Shape> {
            let Some((_, like, _)) = there.iter().find(|(_, l, _)| l.kind == Kind::Body) else {
                return Vec::new();
            };
            let clear = |i: usize| Look {
                rect: rests[i].frame,
                fill: faded(like.fill, 0.0),
                edge: faded(like.edge, 0.0),
                own: false,
                ..*like
            };
            parts
                .iter()
                .map(|&i| (i, clear(i), rests[i].frame))
                .collect()
        };
        if from.is_empty() {
            from = place(&group.from, old, &to);
        } else if to.is_empty() {
            to = place(&group.to, new, &from);
        }
        let mut shapes = Vec::new();
        let mut alone = Vec::new();
        for kind in [
            Kind::Body,
            Kind::Track,
            Kind::Fill,
            Kind::Halo,
            Kind::Handle,
        ] {
            let pick = |looks: &[Shape]| -> Vec<Shape> {
                looks
                    .iter()
                    .copied()
                    .filter(|(_, l, _)| l.kind == kind)
                    .collect()
            };
            let (a, b) = (pick(&from), pick(&to));
            if a.is_empty() || b.is_empty() {
                alone.extend(a.iter().map(|&(i, l, _)| (true, i, l)));
                alone.extend(b.iter().map(|&(i, l, _)| (false, i, l)));
                continue;
            }
            shapes.extend(flows(&a, &b));
        }
        let frames = flows(
            &group
                .from
                .iter()
                .map(|&i| (i, old[i].frame))
                .collect::<Vec<_>>(),
            &group
                .to
                .iter()
                .map(|&i| (i, new[i].frame))
                .collect::<Vec<_>>(),
        );
        Course {
            lone: if group.from.is_empty() {
                let one = |&i: &usize| (i, new[i].frame);
                group.to.iter().map(one).collect()
            } else if group.to.is_empty() {
                let one = |&i: &usize| (i, old[i].frame);
                group.from.iter().map(one).collect()
            } else {
                Vec::new()
            },
            boxes: from.iter().chain(&to).any(|(_, l, _)| l.kind == Kind::Body),
            group,
            shapes,
            alone,
            frames,
        }
    }

    /// The shapes at `t`, in the order to draw them.
    pub fn paint(&self, t: f32) -> Vec<Painted> {
        let mut out = Vec::new();
        for flow in &self.shapes {
            flow.paint(t, &self.group.style, self.group.same, &mut out);
        }
        for (leaving, part, look) in self.alone.iter().filter(|(_, _, l)| !l.own) {
            let Some(pose) = self.pose(*leaving, *part, t) else {
                continue;
            };
            let [x, y] = pose.offset;
            // it shrinks away with its part's content, or grows with it
            let size = match self.group.style.alone {
                MorphAlone::Slide | MorphAlone::Fade if !self.lone.is_empty() => 1.0,
                _ => 0.6 + 0.4 * pose.alpha,
            };
            let [cx, cy] = look.rect.center();
            let (w, h) = (look.rect.w * size, look.rect.h * size);
            out.push(Painted {
                outline: Outline::Box(Drop {
                    rect: Rect::new(cx + x - w * 0.5, cy + y - h * 0.5, w, h),
                    radius: look.radius * size,
                }),
                fill: faded(look.fill, pose.alpha),
                edge: faded(look.edge, pose.alpha),
                edge_w: look.edge_w,
                lights: Lights::default(),
                drops: 1,
            });
        }
        out
    }

    /// What part `part` of the next view is made of at `t`: where it is,
    /// and every drop there is of it. For a change that sets off from the
    /// middle of this one. `leaving` asks for a part of the view that
    /// leaves instead.
    pub fn now(&self, leaving: bool, part: usize, t: f32) -> Option<(Rect, Vec<Look>)> {
        let frame = self.pose(leaving, part, t)?.clip;
        let mut looks = Vec::new();
        for flow in &self.shapes {
            let ones = flow.starts_as_one() == leaving;
            let moving = flow.moving(t, self.group.same, &self.group.style);
            for (i, (many, look, _)) in flow.many.iter().enumerate() {
                let (owner, end) = if ones {
                    (flow.one.0, &flow.one.1)
                } else {
                    (*many, look)
                };
                if owner != part {
                    continue;
                }
                let toward = |of: fn(&Look) -> Rgba| {
                    blend(of(look), of(&flow.one.1), smooth(0.0, 0.9, moving.near))
                };
                let drop = moving.drops[i];
                looks.push(Look {
                    rect: drop.rect,
                    radius: drop.radius,
                    fill: toward(|l| l.fill),
                    edge: toward(|l| l.edge),
                    ..*end
                });
            }
        }
        // kinds in the order they are drawn in
        looks.sort_by_key(|l| l.kind);
        Some((frame, looks))
    }

    /// Where part `part` of the view that leaves (or of the next one) is
    /// at `t`. `None` for a part that is not in the group.
    pub fn pose(&self, leaving: bool, part: usize, t: f32) -> Option<Pose> {
        let style = &self.group.style;
        for flow in &self.frames {
            let many = flow.merging == leaving;
            let place = if many {
                flow.many.iter().position(|&(p, _)| p == part)
            } else {
                (flow.one.0 == part).then_some(0)
            };
            let Some(place) = place else {
                continue;
            };
            let rests: Vec<Rect> = flow.many.iter().map(|(_, r)| *r).collect();
            let nows = self.frames_at(&rests, flow.one.1, flow.merging, t);
            let (rest, now) = if many {
                (rests[place], nows[place])
            } else {
                (flow.one.1, Rect::around(nows)?)
            };
            let ([x, y], [rx, ry]) = (now.center(), rest.center());
            // what no longer fits its shape goes before it sticks out of it,
            // but not a box of its own, which the shape stands in for
            let fits = if style.drops && !self.group.same && !self.owns(leaving, part) {
                let small = (now.w / rest.w.max(1.0)).min(now.h / rest.h.max(1.0));
                smooth(0.6, 0.97, small)
            } else {
                1.0
            };
            return Some(Pose {
                offset: [x - rx, y - ry],
                alpha: match (self.group.same, leaving) {
                    (true, true) => 0.0,
                    (true, false) => 1.0,
                    (false, true) => leaving_alpha(t, style.fade) * fits,
                    (false, false) => arriving_alpha(t, style.fade) * fits,
                },
                clip: now,
            });
        }
        self.pose_alone(leaving, part, t)
    }

    /// Whether a part goes on drawing a box itself.
    fn owns(&self, leaving: bool, part: usize) -> bool {
        self.shapes.iter().any(|flow| {
            let one = [flow.one];
            let side = if flow.merging == leaving {
                &flow.many[..]
            } else {
                &one[..]
            };
            side.iter().any(|(i, look, _)| *i == part && look.own)
        })
    }

    /// The frames of the many at `t`, as their shapes go.
    fn frames_at(&self, many: &[Rect], one: Rect, merging: bool, t: f32) -> Vec<Rect> {
        let style = &self.group.style;
        if !style.drops {
            let u = if merging { t } else { 1.0 - t };
            return converge(many, one, u, self.boxes);
        }
        // a frame has no corners, and it moves as a box with some would
        let drop = |rect: Rect| Drop {
            rect,
            radius: rect.short() * 0.3,
        };
        if let [only] = *many {
            let (from, to) = if merging { (only, one) } else { (one, only) };
            let stays = self.group.same || !self.boxes;
            return vec![glide(&drop(from), &drop(to), t, stays, style).rect];
        }
        if !self.boxes {
            let come = style.travel(t);
            let u = if merging { come } else { 1.0 - come };
            return converge_by(many, one, u, u, false);
        }
        let many: Vec<Drop> = many.iter().map(|&r| drop(r)).collect();
        let pool = pool(&many, &drop(one), merging, t, style);
        pool.drops[..many.len()].iter().map(|d| d.rect).collect()
    }

    /// Where a part of a group with nothing on the other side is.
    fn pose_alone(&self, leaving: bool, part: usize, t: f32) -> Option<Pose> {
        let (from, to) = (&self.group.from, &self.group.to);
        if !(if leaving { to } else { from }).is_empty() {
            return None;
        }
        let (_, rest) = self.lone.iter().find(|(p, _)| *p == part)?;
        let style = &self.group.style;
        let alpha = if leaving {
            leaving_alpha(t, style.fade)
        } else {
            arriving_alpha(t, style.fade)
        };
        let rise = match (style.alone, leaving) {
            (MorphAlone::Slide, true) => -SLIDE * (1.0 - alpha),
            (MorphAlone::Slide, false) => SLIDE * (1.0 - alpha),
            _ => 0.0,
        };
        Some(Pose {
            offset: [0.0, rise],
            alpha,
            clip: Rect::new(rest.x, rest.y + rise, rest.w, rest.h),
        })
    }

    pub fn group(&self) -> &Group {
        &self.group
    }

    /// The water that part `part` of one of the views is seen through at
    /// `t`, for the text in it, which rests in `rest`. `None` when text
    /// keeps its shape.
    pub fn water(&self, leaving: bool, part: usize, rest: Rect, t: f32) -> Option<Water> {
        let style = self.group.style;
        if style.text == MorphText::Fade {
            return None;
        }
        let now = self.pose(leaving, part, t)?.clip;
        let holds = |flow: &&Flow<Shape>| {
            let many = flow.merging == leaving;
            flow.one.1.kind == Kind::Body
                && if many {
                    flow.many.iter().any(|(i, ..)| *i == part)
                } else {
                    flow.one.0 == part
                }
        };
        let (drops, fluid, from, shared) = match self.shapes.iter().find(holds) {
            Some(flow) => {
                let moving = flow.moving(t, self.group.same, &style);
                let many = flow.many.iter().map(|(_, look, _)| look.rect);
                let from = if flow.merging && flow.many.len() == 1 {
                    flow.many[0].1.rect.center()
                } else if flow.merging {
                    // where they run into each other
                    Rect::around(moving.drops.iter().map(|d| d.rect))?.center()
                } else {
                    flow.one.1.rect.center()
                };
                let several = many.len() > 1;
                let shared = [several, several && flow.merging];
                (moving.drops, moving.fluid, from, shared)
            }
            // nothing said what shape it has: the text's own place will do
            None => {
                let drop = Drop {
                    rect: now,
                    radius: now.short() * 0.2,
                };
                (
                    vec![drop],
                    Fluid::new(vec![drop], 0.0),
                    now.center(),
                    [false; 2],
                )
            }
        };
        Some(Water::new(
            drops,
            fluid,
            style,
            t,
            [rest, now],
            from,
            shared,
            self.group.same,
        ))
    }
}

/// How much of what the view that leaves holds is left at `t`, when it has
/// all gone at `fade`.
pub(super) fn leaving_alpha(t: f32, fade: f32) -> f32 {
    1.0 - smooth(0.02, fade, t)
}

/// How much of the next view is there at `t`: the same way, run backwards.
pub(super) fn arriving_alpha(t: f32, fade: f32) -> f32 {
    leaving_alpha(1.0 - t, fade)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLASSIC: MorphStyle = MorphStyle::classic();

    fn body(rect: Rect, alpha: f32) -> Look {
        Look {
            kind: Kind::Body,
            rect,
            radius: 8.0,
            fill: Rgba {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: alpha,
            },
            edge: Rgba::default(),
            edge_w: 0.0,
            own: false,
        }
    }

    fn rest(id: &'static str, x: f32, y: f32, w: f32, h: f32) -> Rest {
        let frame = Rect::new(x, y, w, h);
        Rest {
            id: id.into(),
            frame,
            looks: vec![body(frame, 0.1)],
        }
    }

    fn pair(from: &[&'static str], to: &[&'static str]) -> Pair {
        Pair {
            from: from.iter().map(|&id| id.into()).collect(),
            to: to.iter().map(|&id| id.into()).collect(),
            style: None,
        }
    }

    fn three_and_one() -> (Vec<Rest>, Vec<Rest>) {
        (
            vec![
                rest("copy", 0.0, 0.0, 60.0, 26.0),
                rest("paste", 70.0, 0.0, 60.0, 26.0),
                rest("clear", 140.0, 0.0, 60.0, 26.0),
                rest("name", 0.0, 40.0, 200.0, 30.0),
            ],
            vec![
                rest("send", 0.0, 60.0, 200.0, 36.0),
                rest("name", 0.0, 0.0, 200.0, 30.0),
            ],
        )
    }

    #[test]
    fn a_pair_holds_both_ways_and_twins_find_each_other() {
        let (a, b) = three_and_one();
        let pairs = [pair(&["copy", "paste", "clear"], &["send"])];
        let there = groups(&pairs, &CLASSIC, &a, &b);
        assert_eq!(there.len(), 2);
        assert_eq!((&there[0].from, &there[0].to), (&vec![0, 1, 2], &vec![0]));
        assert!(!there[0].same);
        assert_eq!((&there[1].from, &there[1].to), (&vec![3], &vec![1]));
        assert!(there[1].same);
        let back = groups(&pairs, &CLASSIC, &b, &a);
        assert_eq!((&back[0].from, &back[0].to), (&vec![0], &vec![0, 1, 2]));
    }

    #[test]
    fn a_pair_takes_only_what_is_there_and_free() {
        let (a, b) = three_and_one();
        // a name that is nowhere, one named twice, and one taken before
        let pairs = [
            pair(&["copy", "gone", "copy"], &["send"]),
            pair(&["paste"], &["send"]),
            pair(&["paste"], &["nowhere"]),
        ];
        let found = groups(&pairs, &CLASSIC, &a, &b);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!((&found[0].from, &found[0].to), (&vec![0], &vec![0]));
        assert!(found[1].same);
        assert!(groups(&pairs, &CLASSIC, &[], &b).is_empty());
    }

    #[test]
    fn the_longer_side_is_shared_out_in_order() {
        let split = flows(&['a'], &['x', 'y']);
        assert_eq!(split.len(), 1);
        assert!(!split[0].merging);
        assert_eq!((split[0].one, &split[0].many), ('a', &vec!['x', 'y']));
        let shared = flows(&['a', 'b', 'c'], &['x', 'y']);
        assert_eq!((shared[0].one, &shared[0].many), ('x', &vec!['a', 'b']));
        assert_eq!((shared[1].one, &shared[1].many), ('y', &vec!['c']));
        assert!(flows::<char>(&[], &[]).is_empty());
        assert!(flows(&['a'], &[]).is_empty());
    }

    #[test]
    fn they_start_apart_meet_side_by_side_and_end_as_one() {
        let many = [
            Rect::new(140.0, 0.0, 60.0, 26.0),
            Rect::new(0.0, 0.0, 60.0, 26.0),
            Rect::new(70.0, 0.0, 60.0, 26.0),
        ];
        let one = Rect::new(0.0, 60.0, 210.0, 36.0);
        assert_eq!(converge(&many, one, 0.0, true), many);
        assert_eq!(converge(&many, one, 1.0, true), [one; 3]);
        // on the way they keep the order they sit in, whatever theirs here
        let mid = converge(&many, one, 0.6, true);
        assert!(mid[1].x < mid[2].x && mid[2].x < mid[0].x, "{mid:?}");
        // one above the other, they slice the one the other way
        let stacked = [
            Rect::new(0.0, 0.0, 200.0, 30.0),
            Rect::new(0.0, 60.0, 200.0, 30.0),
        ];
        let mid = converge(&stacked, one, 0.5, true);
        assert!(mid[0].bottom() <= mid[1].y + 1e-3, "{mid:?}");
        // a handle keeps its size all the way
        let round = [one.x, one.x + 40.0].map(|x| Rect::new(x, 0.0, 14.0, 14.0));
        let mid = converge(&round, round[0], 0.5, false);
        assert!(mid.iter().all(|r| (r.w, r.h) == (14.0, 14.0)), "{mid:?}");
    }

    fn course(old: &[Rest], new: &[Rest]) -> Course {
        let pairs = [pair(&["copy", "paste", "clear"], &["send"])];
        Course::new(groups(&pairs, &CLASSIC, old, new).remove(0), old, new)
    }

    #[test]
    fn the_shapes_begin_and_end_exactly_on_the_controls() {
        let (a, b) = three_and_one();
        let boxes = |painted: Vec<Painted>| -> Vec<(Rect, f32, f32)> {
            painted
                .into_iter()
                .map(|p| match p.outline {
                    Outline::Box(d) => (d.rect, d.radius, p.fill.a),
                    Outline::Lines(..) => panic!("still run together"),
                })
                .collect()
        };
        for (old, new) in [(&a, &b), (&b, &a)] {
            let course = course(old, new);
            for (t, rests, parts) in [
                (0.0, old, &course.group().from),
                (1.0, new, &course.group().to),
            ] {
                let painted = course.paint(t);
                if parts.len() == 3 {
                    let want: Vec<_> = parts.iter().map(|&i| (rests[i].frame, 8.0, 0.1)).collect();
                    assert_eq!(boxes(painted), want);
                } else {
                    // three drops in one place: one outline, on the control
                    assert_eq!(painted.len(), 1);
                    assert!((painted[0].fill.a - 0.1).abs() < 1e-6);
                    let Outline::Lines(outer, _) = &painted[0].outline else {
                        panic!("one shape");
                    };
                    let frame = rests[parts[0]].frame;
                    let edge = Drop {
                        rect: frame,
                        radius: 8.0,
                    };
                    assert_eq!(outer.len(), 1);
                    assert!(outer[0]
                        .iter()
                        .all(|p| edge.distance(p[0], p[1]).abs() < 0.15));
                }
            }
        }
    }

    #[test]
    fn a_change_reads_the_same_backwards() {
        let (a, b) = three_and_one();
        let (there, back) = (course(&a, &b), course(&b, &a));
        for t in [0.1, 0.35, 0.5, 0.8] {
            let (x, y) = (there.paint(t), back.paint(1.0 - t));
            assert_eq!(x.len(), y.len(), "at {t}");
            for (p, q) in x.iter().zip(&y) {
                assert!((p.fill.a - q.fill.a).abs() < 1e-4, "at {t}");
            }
            let (p, q) = (
                there.pose(true, 1, t).unwrap(),
                back.pose(false, 1, 1.0 - t).unwrap(),
            );
            assert!((p.offset[1] - q.offset[1]).abs() < 1e-3, "at {t}");
            assert!((p.alpha - q.alpha).abs() < 1e-5, "at {t}");
        }
    }

    #[test]
    fn three_buttons_are_one_shape_before_they_arrive() {
        let (a, b) = three_and_one();
        let course = course(&a, &b);
        assert_eq!(course.paint(0.02).len(), 3);
        let mid = course.paint(0.5);
        assert_eq!(mid.len(), 1, "{mid:?}");
        assert!(matches!(mid[0].outline, Outline::Lines(..)));
        assert!((mid[0].fill.a - 0.1).abs() < 1e-3, "no layer over another");
    }

    #[test]
    fn a_content_rides_its_shape_and_crossfades() {
        let (a, b) = three_and_one();
        let course = course(&a, &b);
        let start = course.pose(true, 0, 0.0).unwrap();
        assert_eq!((start.offset, start.alpha), ([0.0, 0.0], 1.0));
        let end = course.pose(false, 0, 1.0).unwrap();
        assert_eq!((end.offset, end.alpha), ([0.0, 0.0], 1.0));
        assert_eq!(course.pose(true, 0, 1.0).unwrap().alpha, 0.0);
        assert_eq!(course.pose(false, 0, 0.0).unwrap().alpha, 0.0);
        // the new label starts in the middle of the three
        assert!(course.pose(false, 0, 0.0).unwrap().offset[1] < -40.0);
        // the text box is not in this group
        assert_eq!(course.pose(true, 3, 0.5), None);
    }

    #[test]
    fn a_part_that_stays_does_not_fade() {
        let (a, b) = three_and_one();
        let group = groups(&[], &CLASSIC, &a, &b).remove(0);
        let course = Course::new(group, &a, &b);
        let pose = course.pose(false, 1, 0.5).unwrap();
        assert_eq!(pose.alpha, 1.0);
        assert_eq!(pose.offset[1], 20.0);
        assert_eq!(course.pose(true, 3, 0.5).unwrap().alpha, 0.0);
        // and a stock control that draws itself gets no second box
        let own = |mut rests: Vec<Rest>| {
            rests.iter_mut().for_each(|r| r.looks[0].own = true);
            rests
        };
        let (a, b) = (own(a), own(b));
        let course = Course::new(groups(&[], &CLASSIC, &a, &b).remove(0), &a, &b);
        assert!(course.paint(0.5).is_empty());
    }

    #[test]
    fn a_rail_becomes_a_box_and_its_handle_goes() {
        let frame = Rect::new(0.0, 0.0, 200.0, 40.0);
        let slider = Rest {
            id: "gain".into(),
            frame,
            looks: vec![
                Look {
                    kind: Kind::Track,
                    rect: Rect::new(7.0, 29.0, 186.0, 2.0),
                    radius: 1.0,
                    ..body(frame, 0.1)
                },
                Look {
                    kind: Kind::Handle,
                    rect: Rect::new(90.0, 23.0, 14.0, 14.0),
                    radius: 7.0,
                    ..body(frame, 1.0)
                },
            ],
        };
        let button = rest("send", 0.0, 0.0, 200.0, 36.0);
        let pairs = [pair(&["gain"], &["send"])];
        let (old, new) = ([slider], [button]);
        let course = Course::new(groups(&pairs, &CLASSIC, &old, &new).remove(0), &old, &new);
        let handles = |t: f32| course.paint(t).len();
        assert_eq!(handles(0.0), 2);
        let end = course.paint(1.0);
        let Outline::Box(drop) = &end[0].outline else {
            panic!("one box");
        };
        assert_eq!(drop.rect, new[0].frame);
        assert!((drop.radius - 8.0).abs() < 1e-3);
        assert_eq!(end[1].fill.a, 0.0, "the handle has gone");
    }

    #[test]
    fn a_part_with_no_shape_is_still_a_place_to_go() {
        let (a, _) = three_and_one();
        let words = Rest {
            looks: Vec::new(),
            ..rest("note", 0.0, 80.0, 200.0, 18.0)
        };
        let pairs = [pair(&["copy"], &["note"])];
        let new = [words];
        let course = Course::new(groups(&pairs, &CLASSIC, &a, &new).remove(0), &a, &new);
        let near = course.paint(0.8);
        assert_eq!(near.len(), 1);
        assert!(near[0].fill.a < 0.02, "the box goes as it arrives");
        assert!(course.paint(1.0).is_empty());
    }

    #[test]
    fn colors_mix_by_what_they_cover() {
        let white = Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.1,
        };
        let clear = Rgba::default();
        let half = blend(white, clear, 0.5);
        assert_eq!((half.r, half.a), (1.0, 0.05), "a clear color adds no black");
        assert_eq!(blend(clear, clear, 0.5).a, 0.0);
        assert_eq!(mean([white, white].into_iter()), white);
        assert_eq!(mean([clear].into_iter()), clear);
    }

    #[test]
    fn the_two_fades_mirror_each_other() {
        assert_eq!(
            (leaving_alpha(0.0, 0.55), leaving_alpha(1.0, 0.55)),
            (1.0, 0.0)
        );
        assert_eq!(
            (arriving_alpha(0.0, 0.55), arriving_alpha(1.0, 0.55)),
            (0.0, 1.0)
        );
        assert_eq!(leaving_alpha(0.3, 0.55), arriving_alpha(0.7, 0.55));
    }
    #[test]
    #[ignore = "timing only: cargo test --release morph_timing -- --ignored --nocapture"]
    fn morph_timing() {
        // the change of `examples/transition.rs`: three buttons to one, and
        // a slider with its rail, fill, halo and handle to two
        let shape = |kind, x: f32, y: f32, w: f32, h: f32| Look {
            kind,
            radius: 99.0,
            ..body(Rect::new(x, y, w, h), 0.5)
        };
        let slider = |id: &'static str, y: f32, t: f32| {
            let x = 7.0 + 264.0 * t;
            Rest {
                looks: vec![
                    shape(Kind::Track, 7.0, y + 30.0, 264.0, 2.0),
                    shape(Kind::Fill, 7.0, y + 30.0, 264.0 * t, 2.0),
                    shape(Kind::Halo, x - 11.0, y + 20.0, 22.0, 22.0),
                    shape(Kind::Handle, x - 7.0, y + 24.0, 14.0, 14.0),
                ],
                ..rest(id, 0.0, y, 278.0, 42.0)
            }
        };
        let old = [
            rest("copy", 0.0, 0.0, 54.0, 28.0),
            rest("paste", 62.0, 0.0, 58.0, 28.0),
            rest("clear", 128.0, 0.0, 55.0, 28.0),
            slider("level", 40.0, 0.6),
        ];
        let new = [
            rest("send", 0.0, 0.0, 278.0, 34.0),
            slider("left", 46.0, 0.35),
            slider("right", 96.0, 0.75),
        ];
        let pairs = [
            pair(&["copy", "paste", "clear"], &["send"]),
            pair(&["level"], &["left", "right"]),
        ];
        let lit = MorphStyle::rain();
        let styles = [
            ("classic", CLASSIC),
            ("rain", lit),
            ("rain, no light", MorphStyle { shine: 0.0, ..lit }),
            ("syrup", MorphStyle::syrup()),
        ];
        let (frames, rounds) = (30, 20);
        for (name, style) in styles {
            // what the transition does: the plan once, then a frame at a time
            let courses: Vec<Course> = groups(&pairs, &style, &old, &new)
                .into_iter()
                .map(|group| Course::new(group, &old, &new))
                .collect();
            let (mut worst, mut total) = (0.0f64, 0.0);
            for i in 0..frames {
                let t = (i as f32 + 0.5) / frames as f32;
                let start = std::time::Instant::now();
                for _ in 0..rounds {
                    for course in &courses {
                        std::hint::black_box(course.paint(t));
                    }
                }
                let ms = start.elapsed().as_secs_f64() * 1e3 / f64::from(rounds);
                worst = worst.max(ms);
                total += ms;
            }
            let mean = total / f64::from(frames);
            eprintln!("{name}: {mean:.3} ms a frame, {worst:.3} ms at worst");
        }
    }
}
