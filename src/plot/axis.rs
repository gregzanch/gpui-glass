//! The axes of a [`Plot`](super::Plot): how values are placed along them,
//! where the ticks go and how values read.

/// How an axis spreads its values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AxisScale {
    /// Equal steps of the value.
    #[default]
    Linear,
    /// Equal steps of its base-10 logarithm. Values at or under zero have
    /// no place on it and leave a gap in their line.
    Log,
}

impl AxisScale {
    /// Where `value` sits along the axis: the value itself, or its
    /// logarithm. `None` for a value the axis cannot place (not finite, or
    /// not positive on a log axis).
    pub fn place(self, value: f64) -> Option<f64> {
        match self {
            AxisScale::Linear => value.is_finite().then_some(value),
            AxisScale::Log => (value.is_finite() && value > 0.0).then(|| value.log10()),
        }
    }

    /// The value at axis position `at`: the inverse of [`place`](Self::place).
    pub fn value(self, at: f64) -> f64 {
        match self {
            AxisScale::Linear => at,
            AxisScale::Log => 10f64.powf(at),
        }
    }
}

/// `span` scaled by `factor` about the point `at` of the way along it,
/// kept between a billionth of and a thousand times `home`'s length (an
/// hour of sound still zooms to single samples).
pub(crate) fn zoomed(span: [f64; 2], home: [f64; 2], at: f64, factor: f64) -> [f64; 2] {
    let length = span[1] - span[0];
    let whole = (home[1] - home[0]).abs().max(f64::MIN_POSITIVE);
    let next = (length * factor).clamp(whole * 1e-9, whole * 1e3);
    let pivot = span[0] + at * length;
    [pivot - at * next, pivot + (1.0 - at) * next]
}

/// `span` moved by `by` of its own length.
pub(crate) fn panned(span: [f64; 2], by: f64) -> [f64; 2] {
    let length = span[1] - span[0];
    [span[0] + by * length, span[1] + by * length]
}

/// Whether two bounds define a usable nonzero range.
pub(super) fn valid_range([lo, hi]: [f64; 2]) -> bool {
    lo < hi && (hi - lo).is_finite()
}

/// Bin in a validated range split into `count` equal parts. Include the rightmost
/// edge, and correct roundoff at interior boundaries (e.g. 0.29 in 100 bins).
pub(super) fn bin([lo, hi]: [f64; 2], count: usize, v: f64) -> Option<usize> {
    if !(lo..=hi).contains(&v) {
        return None;
    }
    let i = (((v - lo) / (hi - lo) * count as f64) as usize).min(count - 1);
    let edge = |j: usize| lo + (hi - lo) * (j as f64 / count as f64);
    Some(if i + 1 < count && v >= edge(i + 1) {
        i + 1
    } else if i > 0 && v < edge(i) {
        i - 1
    } else {
        i
    })
}

/// The smallest and largest of `values`, if there are any.
pub(crate) fn extent(values: impl Iterator<Item = f64>) -> Option<[f64; 2]> {
    values.fold(None, |range, v| match range {
        None => Some([v, v]),
        Some([lo, hi]) => Some([lo.min(v), hi.max(v)]),
    })
}

/// `range` with a twentieth of its length added at each end, so a line
/// does not run along the frame. No data shows 0 to 1; a single value sits
/// in the middle of a span around it.
pub(crate) fn padded(range: Option<[f64; 2]>) -> [f64; 2] {
    match range {
        None => [0.0, 1.0],
        Some([lo, hi]) if hi > lo => {
            let pad = (hi - lo) * 0.05;
            [lo - pad, hi + pad]
        }
        Some([v, _]) => {
            let pad = if v == 0.0 { 0.5 } else { v.abs() * 0.05 };
            [v - pad, v + pad]
        }
    }
}

/// A grid line of an axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// Where it sits ([`AxisScale::place`]).
    pub at: f64,
    /// The distance between neighboring labelled ticks, in the axis'
    /// values: what [`tick_text`] rounds to. 0 where they are not evenly
    /// spaced (the decades of a log axis).
    pub step: f64,
    /// Major ticks carry a label; minor ones only a fainter line.
    pub major: bool,
}

/// The ticks of an axis showing `span` (axis positions): about `most` of
/// them labelled, and on a linear axis `steps` steps from each labelled
/// tick to the next (1 for none between; a log axis has its own lines
/// between the decades).
pub fn ticks(scale: AxisScale, span: [f64; 2], most: usize, steps: usize) -> Vec<Tick> {
    match scale {
        AxisScale::Linear => {
            let step = nice_step(span[1] - span[0], most);
            let steps = steps.clamp(1, 10);
            let mut out = Vec::new();
            // one labelled tick before the span, so the lines before the
            // first label inside it are there too
            let first = (span[0] / step - 1e-9).ceil() as i64 - 1;
            for (k, at) in nice_ticks(span[0], span[1], most).into_iter().enumerate() {
                if k == 0 && steps > 1 {
                    let before = first as f64 * step;
                    out.extend(between(before, step, steps, span));
                }
                out.push(Tick {
                    at,
                    step,
                    major: true,
                });
                out.extend(between(at, step, steps, span));
            }
            out
        }
        AxisScale::Log => log_ticks(span[0], span[1], most),
    }
}

/// The unlabelled ticks after the labelled one at `from`: `steps` - 1 of
/// them, those inside `span`.
fn between(from: f64, step: f64, steps: usize, span: [f64; 2]) -> impl Iterator<Item = Tick> {
    (1..steps)
        .map(move |k| from + step * k as f64 / steps as f64)
        .filter(move |at| *at > span[0] && *at < span[1])
        .map(move |at| Tick {
            at,
            step,
            major: false,
        })
}

/// The largest of 1, 2 or 5 times a power of ten that splits `length`
/// into at most `most` steps.
pub fn nice_step(length: f64, most: usize) -> f64 {
    if !(length.is_finite() && length > 0.0) {
        return 1.0;
    }
    let rough = length / most.max(1) as f64;
    let power = 10f64.powf(rough.log10().floor());
    let lead = rough / power;
    // a hair of slack: a length of 300.0000001 still steps by 50
    let slack = 1.0 + 1e-9;
    let nice = if lead <= 1.0 * slack {
        1.0
    } else if lead <= 2.0 * slack {
        2.0
    } else if lead <= 5.0 * slack {
        5.0
    } else {
        10.0
    };
    nice * power
}

/// Round values from `lo` to `hi` (both included when they are round), at
/// most `most` + 1 of them, a [`nice_step`] apart.
pub fn nice_ticks(lo: f64, hi: f64, most: usize) -> Vec<f64> {
    if !(lo.is_finite() && hi.is_finite() && hi > lo) {
        return Vec::new();
    }
    let step = nice_step(hi - lo, most);
    let first = (lo / step - 1e-9).ceil();
    let last = (hi / step + 1e-9).floor();
    if !(first.is_finite() && last.is_finite()) || last - first > 1000.0 {
        return Vec::new();
    }
    // counted in whole steps, so 0.1 + 0.2 never reads 0.30000000000000004
    // counted in whole steps and rounded to the step's own digits, so
    // 3 * 0.2 reads 0.6 and not 0.6000000000000001
    let digits = 10f64.powi((1.0 - step.log10().floor()).clamp(0.0, 300.0) as i32);
    (first as i64..=last as i64)
        .map(|k| {
            let v = k as f64 * step;
            let v = if step < 1.0 {
                (v * digits).round() / digits
            } else {
                v
            };
            if v == 0.0 {
                0.0
            } else {
                v
            }
        })
        .collect()
}

/// The ticks of a log axis from 10^`lo` to 10^`hi`: the decades as major
/// ticks (every second or third when they are many, a 1-2-5 ladder when
/// under two show), and the 2 to 9 lines between them as minor ticks while
/// there is room.
fn log_ticks(lo: f64, hi: f64, most: usize) -> Vec<Tick> {
    if !(lo.is_finite() && hi.is_finite() && hi > lo) {
        return Vec::new();
    }
    let decades = hi - lo;
    if decades < 1.2 {
        // too close for decades: round values of the data itself
        let (a, b) = (10f64.powf(lo), 10f64.powf(hi));
        let step = nice_step(b - a, most);
        return nice_ticks(a, b, most)
            .into_iter()
            .filter(|v| *v > 0.0)
            .map(|v| Tick {
                at: v.log10(),
                step,
                major: true,
            })
            .collect();
    }
    let every = ((decades / most.max(1) as f64).ceil() as i64).max(1);
    let mut out = Vec::new();
    for exp in lo.floor() as i64..=hi.ceil() as i64 {
        let at = exp as f64;
        if at >= lo - 1e-9 && at <= hi + 1e-9 {
            out.push(Tick {
                at,
                step: 0.0,
                major: exp.rem_euclid(every) == 0,
            });
        }
        if decades <= 6.0 {
            for m in 2..10 {
                let at = at + (m as f64).log10();
                if at > lo && at < hi {
                    out.push(Tick {
                        at,
                        step: 0.0,
                        major: false,
                    });
                }
            }
        }
    }
    out
}

/// `value` as a tick label on an axis whose ticks are `step` apart: as
/// many decimals as the step needs, thousands as "k" and millions as "M"
/// when that loses nothing, and powers of ten outside 0.001 to a billion.
/// A `step` of 0 (ticks that are not evenly spaced) writes the value as
/// short as it reads.
pub fn tick_text(value: f64, step: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let size = value.abs();
    if !(1e-3..1e9).contains(&size) {
        return power_text(value);
    }
    let even = step.is_finite() && step > 0.0;
    let whole = |v: f64| (v - v.round()).abs() < 1e-9 * v.abs().max(1.0);
    for (unit, suffix) in [(1e6, "M"), (1e3, "k")] {
        // 2.5k, but 1250 stays 1250
        let fits = whole(value / (unit / 10.0)) && (!even || step >= unit / 10.0 * 0.999);
        if size >= unit && fits {
            return format!("{}{suffix}", trim(value / unit, 1));
        }
    }
    if !even {
        return trim(value, 6);
    }
    let decimals = if step < 1.0 {
        ((-step.log10()).ceil() as usize).min(6)
    } else {
        0
    };
    // a step of 0.25 needs its second decimal
    let decimals = if whole(step * 10f64.powi(decimals as i32)) {
        decimals
    } else {
        (decimals + 1).min(6)
    };
    format!("{value:.decimals$}")
}

/// `value` to at most `decimals` places, without trailing zeros.
fn trim(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// `value` as a power of ten: "1e-6", "2.5e9".
fn power_text(value: f64) -> String {
    let exp = value.abs().log10().floor() as i32;
    let lead = value / 10f64.powi(exp);
    format!("{}e{exp}", trim(lead, 2))
}

/// The value at axis position `at` for the pointer's readout: finer than
/// the ticks, to the two hundredth of the span that `resolution` is.
pub(crate) fn readout_text(scale: AxisScale, at: f64, resolution: f64) -> String {
    let value = scale.value(at);
    let step = match scale {
        AxisScale::Linear => resolution,
        // a step along the log axis is a share of the value
        AxisScale::Log => value.abs() * resolution * std::f64::consts::LN_10,
    };
    if value == 0.0 {
        return "0".to_string();
    }
    let size = value.abs();
    if !(1e-3..1e9).contains(&size) {
        return power_text(value);
    }
    let decimals = if step.is_finite() && step > 0.0 && step < 1.0 {
        ((-step.log10()).ceil() as usize).min(8)
    } else {
        0
    };
    format!("{value:.decimals$}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_ticks_land_on_round_values() {
        assert_eq!(nice_ticks(0.0, 1.0, 5), [0.0, 0.2, 0.4, 0.6, 0.8, 1.0]);
        assert_eq!(nice_ticks(-1.05, 1.05, 6), [-1.0, -0.5, 0.0, 0.5, 1.0]);
        assert_eq!(nice_ticks(0.0, 240.0, 8), [0.0, 50.0, 100.0, 150.0, 200.0]);
        // whole steps: no 0.30000000000000004
        let ticks = nice_ticks(0.0, 0.5, 5);
        assert_eq!(ticks, [0.0, 0.1, 0.2, 0.3, 0.4, 0.5]);
        // a span that is nothing, backwards or not a number has no ticks
        assert!(nice_ticks(1.0, 1.0, 5).is_empty());
        assert!(nice_ticks(2.0, 1.0, 5).is_empty());
        assert!(nice_ticks(f64::NAN, 1.0, 5).is_empty());
        // never more than asked for, plus the one that closes the span
        for (lo, hi) in [(0.0, 1.0), (-3.7, 12.9), (1e-9, 3e-9), (0.0, 1e12)] {
            for most in 2..12 {
                let n = nice_ticks(lo, hi, most).len();
                assert!((1..=most + 1).contains(&n), "{lo}..{hi} / {most}: {n}");
            }
        }
    }

    #[test]
    fn steps_are_one_two_or_five() {
        assert_eq!(nice_step(1.0, 5), 0.2);
        assert_eq!(nice_step(100.0, 4), 50.0);
        assert_eq!(nice_step(7.0, 7), 1.0);
        assert_eq!(nice_step(0.0, 5), 1.0);
    }

    #[test]
    fn log_ticks_are_decades_with_lines_between() {
        // 10 Hz to 10 kHz
        let t = log_ticks(1.0, 4.0, 8);
        let majors: Vec<f64> = t.iter().filter(|t| t.major).map(|t| t.at).collect();
        assert_eq!(majors, [1.0, 2.0, 3.0, 4.0]);
        // eight lines between each pair of decades
        assert_eq!(t.iter().filter(|t| !t.major).count(), 24);
        // many decades: only some are labelled, and no lines between
        let t = log_ticks(-12.0, 12.0, 6);
        assert!(t.iter().filter(|t| t.major).count() <= 7);
        assert!(t.iter().all(|t| t.at.fract() == 0.0));
        // under a decade or so: round values of the data
        let t = log_ticks(100f64.log10(), 400f64.log10(), 6);
        let values: Vec<f64> = t.iter().map(|t| 10f64.powf(t.at).round()).collect();
        assert_eq!(values, [100.0, 150.0, 200.0, 250.0, 300.0, 350.0, 400.0]);
    }

    #[test]
    fn tick_labels_show_what_the_step_needs() {
        assert_eq!(tick_text(0.0, 0.2), "0");
        assert_eq!(tick_text(0.4, 0.2), "0.4");
        assert_eq!(tick_text(1.0, 0.2), "1.0");
        assert_eq!(tick_text(0.25, 0.25), "0.25");
        assert_eq!(tick_text(150.0, 50.0), "150");
        assert_eq!(tick_text(-60.0, 20.0), "-60");
        assert_eq!(tick_text(1000.0, 200.0), "1k");
        assert_eq!(tick_text(1200.0, 200.0), "1.2k");
        assert_eq!(tick_text(2500.0, 500.0), "2.5k");
        // the decades of a log axis have no even step
        assert_eq!(tick_text(20_000.0, 0.0), "20k");
        assert_eq!(tick_text(1000.0, 0.0), "1k");
        assert_eq!(tick_text(100.0, 0.0), "100");
        assert_eq!(tick_text(0.01, 0.0), "0.01");
        assert_eq!(tick_text(1500.0, 0.0), "1.5k");
        // a step finer than a tenth of the unit keeps the digits
        assert_eq!(tick_text(1250.0, 50.0), "1250");
        assert_eq!(tick_text(3_000_000.0, 1e6), "3M");
        assert_eq!(tick_text(1e-6, 1e-6), "1e-6");
        assert_eq!(tick_text(2.5e9, 5e8), "2.5e9");
    }

    #[test]
    fn a_log_axis_places_only_positive_values() {
        assert_eq!(AxisScale::Log.place(1000.0), Some(3.0));
        assert_eq!(AxisScale::Log.place(0.0), None);
        assert_eq!(AxisScale::Log.place(-1.0), None);
        assert_eq!(AxisScale::Linear.place(f64::NAN), None);
        assert_eq!(AxisScale::Linear.place(-1.0), Some(-1.0));
        assert!((AxisScale::Log.value(3.0) - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn the_fit_leaves_room_around_the_data() {
        assert_eq!(padded(None), [0.0, 1.0]);
        assert_eq!(padded(Some([0.0, 10.0])), [-0.5, 10.5]);
        // one value: a span around it, also at zero
        assert_eq!(padded(Some([0.0, 0.0])), [-0.5, 0.5]);
        let [lo, hi] = padded(Some([20.0, 20.0]));
        assert!(lo < 20.0 && hi > 20.0);
        assert_eq!(extent([3.0, -1.0, 2.0].into_iter()), Some([-1.0, 3.0]));
        assert_eq!(extent(std::iter::empty()), None);
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let home = [0.0, 10.0];
        // twice as close, about a quarter of the way along
        let z = zoomed(home, home, 0.25, 0.5);
        assert_eq!(z, [1.25, 6.25]);
        assert_eq!(z[0] + 0.25 * (z[1] - z[0]), 2.5);
        // and back out again
        let back = zoomed(z, home, 0.25, 2.0);
        assert!((back[0] - 0.0).abs() < 1e-12 && (back[1] - 10.0).abs() < 1e-12);
        // it stops a thousand times out and a billion times in
        let mut far = home;
        let mut near = home;
        for _ in 0..100 {
            far = zoomed(far, home, 0.5, 2.0);
            near = zoomed(near, home, 0.5, 0.5);
        }
        assert!((far[1] - far[0] - 10_000.0).abs() < 1e-6);
        assert!((near[1] - near[0] - 1e-8).abs() < 1e-12);
    }

    #[test]
    fn the_readout_is_finer_than_the_ticks() {
        // a span of 1 on a linear axis reads to the hundredth
        assert_eq!(
            readout_text(AxisScale::Linear, 0.4567, 1.0 / 200.0),
            "0.457"
        );
        assert_eq!(readout_text(AxisScale::Linear, 1234.5, 10.0), "1234");
        assert_eq!(readout_text(AxisScale::Linear, 0.0, 0.1), "0");
        // on a log axis the digits follow the value
        assert_eq!(readout_text(AxisScale::Log, 3.0, 3.0 / 200.0), "1000");
        assert_eq!(readout_text(AxisScale::Log, 0.0, 3.0 / 200.0), "1.00");
    }
}
