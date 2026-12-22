//! The layout as one line of text, for the app's settings file.

use super::{
    Anchor, Corner, Flow, GroupId, Pane, PanelGroup, PanelLayout, Split, CONTENT_WIDTH_RANGE,
    MIN_PANEL_HEIGHT, MIN_SECTION,
};

/// Version tag of the prefs line. Layouts saved before the redesign carry
/// none and are dropped for the new default.
pub(super) const PREF_VERSION: &str = "2|";

/// An anchor in the saved line: `L0` and `R0` for the two that came first,
/// `B`, `F`, and a corner as its initials, `r` or `c` for the flow and the
/// slot (`BLc1`: the second slot up the bottom left).
fn anchor_key(anchor: Anchor) -> String {
    match anchor {
        Anchor::Left(n) => format!("L{n}"),
        Anchor::Right(n) => format!("R{n}"),
        Anchor::Bottom => "B".into(),
        Anchor::Free => "F".into(),
        Anchor::Corner(corner, flow, n) => {
            let corner = match corner {
                Corner::TopLeft => "TL",
                Corner::TopRight => "TR",
                Corner::BottomLeft => "BL",
                Corner::BottomRight => "BR",
            };
            let flow = match flow {
                Flow::Row => "r",
                Flow::Column => "c",
            };
            format!("{corner}{flow}{n}")
        }
    }
}

/// The anchor [`anchor_key`] wrote.
fn anchor_from_key(key: &str) -> Option<Anchor> {
    match key {
        "B" => return Some(Anchor::Bottom),
        "F" => return Some(Anchor::Free),
        _ => {}
    }
    let corner = key.split_at_checked(2).and_then(|(corner, rest)| {
        let corner = match corner {
            "TL" => Corner::TopLeft,
            "TR" => Corner::TopRight,
            "BL" => Corner::BottomLeft,
            "BR" => Corner::BottomRight,
            _ => return None,
        };
        Some((corner, rest))
    });
    if let Some((corner, rest)) = corner {
        let (flow, slot) = rest.split_at_checked(1)?;
        let flow = match flow {
            "r" => Flow::Row,
            "c" => Flow::Column,
            _ => return None,
        };
        return Some(Anchor::Corner(corner, flow, slot.parse().ok()?));
    }
    match key.split_at_checked(1)? {
        ("L", n) => Some(Anchor::Left(n.parse().ok()?)),
        ("R", n) => Some(Anchor::Right(n.parse().ok()?)),
        _ => None,
    }
}

impl<P: Pane> PanelLayout<P> {
    /// The layout as one prefs line: a version tag (`2|`), then groups
    /// separated by ` / `, each
    /// `panes:anchor:x,y:width:height:active:flags:split`, `-` for none,
    /// where `split` is the lower section as `panes;active;fraction`.
    /// Panes without a [`Pane::key`] are left out. The insets and the
    /// snap distance are the app's and are not part of the line.
    pub fn to_pref(&self) -> String {
        let num = |v: Option<f32>| v.map_or_else(|| "-".to_string(), |v| format!("{}", v.round()));
        let groups = self
            .order
            .iter()
            .filter_map(|&g| self.group(g))
            .filter_map(|g| {
                let mut panes: Vec<&str> = g.panes.iter().filter_map(|&p| p.key()).collect();
                let below: Vec<&str> = g
                    .split
                    .iter()
                    .flat_map(|s| s.panes.iter())
                    .filter_map(|&p| p.key())
                    .collect();
                let split = match &g.split {
                    Some(s) if !below.is_empty() && !panes.is_empty() => format!(
                        "{};{};{}",
                        below.join(","),
                        s.active.and_then(|p| p.key()).unwrap_or("-"),
                        (s.fraction * 1000.0).round() / 1000.0
                    ),
                    // a section of unsaved panes only: the saved
                    // panes stay in one section
                    _ => {
                        panes.extend(below);
                        "-".into()
                    }
                };
                if panes.is_empty() {
                    return None;
                }
                let anchor = anchor_key(g.anchor);
                let moved = g.moved.map_or_else(
                    || "-".to_string(),
                    |[x, y]| format!("{},{}", x.round(), y.round()),
                );
                let active = g.active.and_then(|p| p.key()).unwrap_or("-");
                let flags = format!(
                    "{}{}",
                    if g.minimized { "m" } else { "" },
                    if g.locked { "k" } else { "" }
                );
                Some(format!(
                    "{}:{anchor}:{moved}:{}:{}:{active}:{flags}:{split}",
                    panes.join(","),
                    num(g.width),
                    num(g.height)
                ))
            })
            .collect::<Vec<_>>()
            .join(" / ");
        format!("{PREF_VERSION}{groups}")
    }

    /// Read a layout written by [`to_pref`](Self::to_pref). None if it is
    /// from an older version, malformed or does not hold every pane exactly
    /// once.
    pub fn from_pref(text: &str) -> Option<PanelLayout<P>> {
        let text = text.trim().strip_prefix(PREF_VERSION)?;
        let num = |v: &str| -> Option<Option<f32>> {
            match v {
                "-" => Some(None),
                v => v
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .map(Some),
            }
        };
        let mut groups: Vec<PanelGroup<P>> = Vec::new();
        for part in text.split('/').map(str::trim).filter(|p| !p.is_empty()) {
            let fields: Vec<&str> = part.split(':').collect();
            // lines written before split panels have no eighth field
            let (fields, split) = match fields.as_slice() {
                [rest @ .., split] if rest.len() == 7 => (rest, *split),
                rest if rest.len() == 7 => (rest, "-"),
                _ => return None,
            };
            let [panes, anchor, moved, width, height, active, flags] = fields else {
                return None;
            };
            let panes: Vec<P> = panes
                .split(',')
                .map(|k| P::from_key(k.trim()))
                .collect::<Option<_>>()?;
            let anchor = anchor_from_key(anchor)?;
            let moved = match *moved {
                "-" => None,
                m => {
                    let (x, y) = m.split_once(',')?;
                    Some([num(x)??, num(y)??])
                }
            };
            let id = GroupId(groups.len() as u32);
            let mut group = PanelGroup::new(id, panes, anchor);
            group.moved = moved;
            group.width =
                num(width)?.map(|w| w.clamp(CONTENT_WIDTH_RANGE[0], CONTENT_WIDTH_RANGE[1]));
            group.height = num(height)?.map(|h| h.max(MIN_PANEL_HEIGHT));
            group.active = match *active {
                "-" => None,
                a => Some(P::from_key(a)?),
            };
            group.minimized = flags.contains('m');
            group.locked = flags.contains('k');
            group.split = match split {
                "-" => None,
                s => {
                    let mut parts = s.split(';');
                    let (Some(panes), Some(active), Some(fraction), None) =
                        (parts.next(), parts.next(), parts.next(), parts.next())
                    else {
                        return None;
                    };
                    let panes: Vec<P> = panes
                        .split(',')
                        .map(|k| P::from_key(k.trim()))
                        .collect::<Option<_>>()?;
                    let fraction = num(fraction)??;
                    Some(Split {
                        panes,
                        active: match active {
                            "-" => None,
                            a => Some(P::from_key(a)?),
                        },
                        fraction: fraction.clamp(MIN_SECTION, 1.0 - MIN_SECTION),
                    })
                }
            };
            groups.push(group);
        }
        P::migrate(&mut groups);
        let every_pane_once = P::FIXED.iter().all(|p| {
            groups
                .iter()
                .flat_map(|g: &PanelGroup<P>| g.all_panes())
                .filter(|q| q == p)
                .count()
                == 1
        });
        let count: usize = groups.iter().map(|g| g.all_panes().count()).sum();
        if !every_pane_once || count != P::FIXED.len() {
            return None;
        }
        let mut layout = PanelLayout::with_groups(Vec::new());
        layout.next_id = groups.len() as u32;
        layout.order = groups.iter().map(|g| g.id).collect();
        layout.groups = groups;
        Some(layout)
    }
}
