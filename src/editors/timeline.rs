use super::*;
use crate::{
    corners, drag,
    theme::{self, fade},
    widgets::ChangeHandler,
};
use std::rc::Rc;

/// A named interval in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    /// Label drawn inside the interval.
    pub name: SharedString,
    /// Start and end time.
    pub span: [f64; 2],
}
/// A row of intervals with independent keyframe times.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// Label at the left edge.
    pub name: SharedString,
    /// Later regions draw above earlier ones.
    pub regions: Vec<Region>,
    /// Key times, in seconds.
    pub keys: Vec<f64>,
}
impl Track {
    /// Start a named row.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            regions: vec![],
            keys: vec![],
        }
    }
    /// Append a region in seconds.
    pub fn region(mut self, name: impl Into<SharedString>, start: f64, end: f64) -> Self {
        self.regions.push(Region {
            name: name.into(),
            span: [start, end],
        });
        self
    }
    /// Append keyframe times in seconds.
    pub fn keys(mut self, times: impl IntoIterator<Item = f64>) -> Self {
        self.keys.extend(times);
        self
    }
}
/// All tracks share a playhead and snap spacing, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    duration: f64,
    tracks: Vec<Track>,
    playhead: f64,
    step: Option<f64>,
}
impl Timeline {
    /// Reject nonfinite or nonpositive durations and empty, reversed or
    /// out-of-bounds intervals. Key times must be within the duration.
    pub fn new(duration: f64, tracks: Vec<Track>) -> Option<Self> {
        let valid = |t: &f64| (0.0..=duration).contains(t);
        if !duration.is_finite()
            || duration <= 0.
            || tracks.iter().any(|t| {
                !t.keys.iter().all(valid)
                    || t.regions
                        .iter()
                        .any(|r| !r.span.iter().all(valid) || r.span[0] >= r.span[1])
            })
        {
            return None;
        }
        Some(Self {
            duration,
            tracks,
            playhead: 0.,
            step: None,
        })
    }
    /// Positive seconds per step, otherwise free movement.
    pub fn snap(mut self, step: f64) -> Self {
        self.step =
            (step > 0. && step.is_finite() && (self.duration / step).is_finite()).then_some(step);
        self
    }
    /// Move the playhead from a playback clock, without snapping.
    pub fn seek(&mut self, time: f64) {
        if time.is_finite() {
            self.playhead = time.clamp(0., self.duration);
        }
    }
    /// Current time in seconds.
    pub fn playhead(&self) -> f64 {
        self.playhead
    }
    /// Total time in seconds.
    pub fn duration(&self) -> f64 {
        self.duration
    }
    /// Rows in display order.
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }
    fn snapped(&self, t: f64) -> f64 {
        self.step
            .map_or(t, |s| (t / s).round() * s)
            .clamp(0., self.duration)
    }
    fn apply(&mut self, grab: Grab, t: f64) {
        match grab {
            Grab::Head => self.playhead = self.snapped(t),
            Grab::Key(i, k) => self.tracks[i].keys[k] = self.snapped(t),
            Grab::Region(i, j, offset) => {
                let [a, b] = self.tracks[i].regions[j].span;
                let len = b - a;
                let from = self.snapped(t - offset).min(self.duration - len);
                self.tracks[i].regions[j].span = [from, (from + len).min(self.duration)];
            }
        }
    }
}
#[derive(Clone, Copy)]
enum Grab {
    Head,
    Key(usize, usize),
    Region(usize, usize, f64),
}

#[cfg(test)]
mod tests {
    use super::{Grab, Timeline, Track};
    #[test]
    fn snap_and_clamp_preserve_length_and_other_tracks() {
        let mut t = Timeline::new(
            10.,
            vec![
                Track::new("one").region("Clip", 2., 5.),
                Track::new("two").keys([2.]),
            ],
        )
        .unwrap()
        .snap(0.5);
        t.apply(Grab::Head, 1.32);
        t.apply(Grab::Region(0, 0, 0.25), 9.);
        t.apply(Grab::Key(1, 0), 4.72);
        assert_eq!(t.playhead(), 1.5);
        assert_eq!(t.tracks()[0].regions[0].span, [7., 10.]);
        assert_eq!(t.tracks()[1].keys, [4.5]);
        assert!(Timeline::new(2., vec![Track::new("x").keys([f64::NAN])]).is_none());
    }
}
const ROW: f32 = 50.;
const RULER: f32 = 24.;
fn rail(b: Rect) -> (Pixels, Pixels) {
    let gutter = px(84.).min(b.size.width * 0.28);
    (
        b.left() + gutter,
        (b.size.width - gutter - px(10.)).max(px(1.)),
    )
}
/// A time ruler with draggable regions, a playhead, and keyframe lanes.
/// Double-click a key to remove it or the lane to add one.
#[derive(IntoElement)]
pub struct TimelineEditor {
    id: ElementId,
    model: Timeline,
    change: ChangeHandler<Timeline>,
}
impl TimelineEditor {
    /// Draw one row per track and report changes in seconds.
    pub fn new(
        id: impl Into<ElementId>,
        model: &Timeline,
        change: impl Fn(Timeline, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            model: model.clone(),
            change: Rc::new(change),
        }
    }
}
impl RenderOnce for TimelineEditor {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, model, change } = self;
        let height = RULER + ROW * model.tracks.len() as f32 + 6.;
        let model = Rc::new(model);
        let (paint, keys, key_change) = (model.clone(), model.clone(), change.clone());
        let duration = model.duration;
        let time = move |at: Pos, b: Rect| {
            let (left, width) = rail(b);
            duration * ((at.x - left) / width).clamp(0., 1.) as f64
        };
        let surface = drag::surface(
            &id,
            w,
            cx,
            move |b, grip, w, cx| {
                let p = pal(cx);
                let (left, width) = rail(b);
                let x = |t: f64| left + width * (t / duration) as f32;
                let count = (width.as_f32() / 72.).clamp(1., 12.) as usize;
                for i in 0..=count {
                    let t = duration * (i as f64 / count as f64);
                    drag::stroke(
                        w,
                        p.graticule,
                        1.,
                        [point(x(t), b.top()), point(x(t), b.bottom())],
                    );
                    if i < count {
                        label(
                            format!("{t:.2}s"),
                            point(x(t) + px(4.), b.top() + px(3.)),
                            p.muted,
                            w,
                            cx,
                        );
                    }
                }
                for (i, tr) in paint.tracks.iter().enumerate() {
                    let y = b.top() + px(RULER + ROW * i as f32);
                    let color = crate::plot::series_color(i, cx);
                    let gutter = Bounds::from_corners(point(b.left(), y), point(left, y + px(ROW)));
                    w.with_content_mask(Some(ContentMask { bounds: gutter }), |w| {
                        label(
                            tr.name.clone(),
                            point(b.left() + px(7.), y + px(6.)),
                            p.ink_2,
                            w,
                            cx,
                        )
                    });
                    let style = theme::tokens(cx).corners;
                    for region in &tr.regions {
                        let rect = Bounds::from_corners(
                            point(x(region.span[0]), y),
                            point(x(region.span[1]), y + px(26.)),
                        );
                        corners::paint(
                            fill(rect, fade(color, 0.25))
                                .border_widths(px(1.))
                                .border_color(color)
                                .corner_radii(px(5.)),
                            style,
                            w,
                        );
                        w.with_content_mask(Some(ContentMask { bounds: rect }), |w| {
                            label(
                                region.name.clone(),
                                rect.origin + point(px(6.), px(6.)),
                                p.ink,
                                w,
                                cx,
                            )
                        });
                    }
                    let y = y + px(37.);
                    drag::stroke(w, p.hairline, 1., [point(left, y), point(left + width, y)]);
                    for &t in &tr.keys {
                        let c = point(x(t), y);
                        drag::stroke(
                            w,
                            color,
                            2.,
                            [(0., -5.), (5., 0.), (0., 5.), (-5., 0.), (0., -5.)]
                                .map(|(x, y)| c + point(px(x), px(y))),
                        );
                    }
                }
                let head = x(paint.playhead);
                drag::stroke(
                    w,
                    p.ink,
                    1.5,
                    [point(head, b.top()), point(head, b.bottom())],
                );
                drag::dot(w, point(head, b.top() + px(5.)), 4. + grip, p.ink);
            },
            move |e, b, w, cx| {
                let (left, width) = rail(b);
                if e.position.x < left {
                    return None;
                }
                let y = (e.position.y - b.top()).as_f32() - RULER;
                let t = time(e.position, b);
                let mut grab = Grab::Head;
                if y >= 0. {
                    let i = (y / ROW) as usize;
                    let track = model.tracks.get(i)?;
                    if y % ROW >= 27. {
                        let key = track
                            .keys
                            .iter()
                            .position(|k| width * ((k - t) / duration).abs() as f32 <= px(7.));
                        if e.click_count >= 2 {
                            let mut next = (*model).clone();
                            if let Some(k) = key {
                                next.tracks[i].keys.remove(k);
                            } else {
                                next.tracks[i].keys.push(model.snapped(t));
                            }
                            change(next, w, cx);
                            return None;
                        }
                        if let Some(k) = key {
                            grab = Grab::Key(i, k);
                        }
                    } else if let Some((j, r)) = track
                        .regions
                        .iter()
                        .enumerate()
                        .rev()
                        .find(|(_, r)| t >= r.span[0] && t <= r.span[1])
                    {
                        grab = Grab::Region(i, j, t - r.span[0]);
                    }
                }
                let (model, change) = (model.clone(), change.clone());
                let update: drag::Move = Rc::new(move |at, b, w, cx| {
                    let mut next = (*model).clone();
                    next.apply(grab, time(at, b));
                    change(next, w, cx);
                });
                if matches!(grab, Grab::Head) {
                    update(e.position, b, w, cx);
                }
                Some(update)
            },
        );
        panel(id, "timeline-editor", height, cx)
            .child(surface)
            .on_key_down(move |e, w, cx| {
                let step = keys.step.unwrap_or(duration / 100.);
                let t = match e.keystroke.key.as_str() {
                    "left" => keys.playhead - step,
                    "right" => keys.playhead + step,
                    "home" => 0.,
                    "end" => duration,
                    _ => return,
                };
                let mut next = (*keys).clone();
                next.seek(t);
                key_change(next, w, cx);
                cx.stop_propagation();
            })
    }
}
