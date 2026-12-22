use super::gesture::TEAR_GRAB;
use super::pref::PREF_VERSION;
use super::*;

/// The panes of a made-up engineering app: an outline of the model, a
/// details pane that can be pinned to one object, three plots, and
/// settings.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PaneId {
    Outline,
    Details,
    Chart,
    Plot,
    Trace,
    Scene,
    Settings,
    Variables,
    /// An details pinned to the object with this id.
    PinnedDetails(u64),
}

impl Pane for PaneId {
    const FIXED: &'static [Self] = &[
        PaneId::Outline,
        PaneId::Details,
        PaneId::Chart,
        PaneId::Plot,
        PaneId::Trace,
        PaneId::Scene,
        PaneId::Settings,
        PaneId::Variables,
    ];

    fn width(self) -> f32 {
        match self {
            PaneId::Outline | PaneId::Scene => 264.0,
            PaneId::Details | PaneId::PinnedDetails(_) => 288.0,
            PaneId::Chart | PaneId::Plot | PaneId::Trace => 288.0,
            PaneId::Settings | PaneId::Variables => 320.0,
        }
    }

    fn key(self) -> Option<&'static str> {
        Some(match self {
            PaneId::Outline => "outline",
            PaneId::Details => "details",
            PaneId::Chart => "chart",
            PaneId::Plot => "plot",
            PaneId::Trace => "trace",
            PaneId::Scene => "scene",
            PaneId::Settings => "settings",
            PaneId::Variables => "variables",
            PaneId::PinnedDetails(_) => return None,
        })
    }

    fn default_groups() -> Vec<(Vec<Self>, Anchor)> {
        vec![
            (vec![PaneId::Outline, PaneId::Scene], Anchor::Left(0)),
            (
                vec![PaneId::Plot, PaneId::Trace, PaneId::Chart],
                Anchor::Right(0),
            ),
            (vec![PaneId::Details], Anchor::Right(1)),
            (vec![PaneId::Settings, PaneId::Variables], Anchor::Free),
        ]
    }

    /// Lines written before the Variables pane: it joins Settings.
    fn migrate(groups: &mut Vec<PanelGroup<Self>>) {
        if groups.iter().any(|g| g.holds(PaneId::Variables)) {
            return;
        }
        if let Some(g) = groups
            .iter_mut()
            .find(|g| g.panes.contains(&PaneId::Settings))
        {
            let at = g
                .panes
                .iter()
                .position(|&p| p == PaneId::Settings)
                .unwrap_or(0);
            g.panes.insert(at + 1, PaneId::Variables);
        } else if let Some(s) = groups.iter_mut().find_map(|g| {
            g.split
                .as_mut()
                .filter(|s| s.panes.contains(&PaneId::Settings))
        }) {
            s.panes.push(PaneId::Variables);
        }
    }
}

type PanelLayout = super::PanelLayout<PaneId>;

/// Pinned detailss, as an app builds them from [`PanelLayout::pin`],
/// [`PanelLayout::open_beside`] and [`PanelLayout::unpin`].
trait Pins {
    fn open_details(&mut self, id: u64);
    fn unpin_details(&mut self, id: u64);
    fn sync_pins(&mut self, pinned: &[u64]);
}

impl Pins for PanelLayout {
    fn open_details(&mut self, id: u64) {
        let open = self
            .panes()
            .filter(|p| matches!(p, PaneId::PinnedDetails(_)))
            .count();
        self.open_beside(PaneId::PinnedDetails(id), PaneId::Details, open);
    }

    fn unpin_details(&mut self, id: u64) {
        self.unpin(PaneId::PinnedDetails(id), PaneId::Details);
    }

    fn sync_pins(&mut self, pinned: &[u64]) {
        let stale: Vec<PaneId> = self
            .panes()
            .filter(|p| matches!(p, PaneId::PinnedDetails(id) if !pinned.contains(id)))
            .collect();
        for pane in stale {
            self.remove_pane(pane);
        }
        for &id in pinned {
            if self.group_of(PaneId::PinnedDetails(id)).is_none() {
                self.pin(PaneId::Details, PaneId::PinnedDetails(id));
            }
        }
    }
}

const G0: GroupId = GroupId(0);
const G1: GroupId = GroupId(1);
const G2: GroupId = GroupId(2);
const G3: GroupId = GroupId(3);
const VP: [f32; 2] = [1440.0, 900.0];

/// The pre-redesign arrangement (outline and details top left, a
/// tabbed right group, the plots along the bottom): four groups that
/// exercise every anchor, for the tests of the layout's mechanics.
fn classic() -> PanelLayout {
    PanelLayout::with_groups(vec![
        (vec![PaneId::Outline], Anchor::Left(0)),
        (vec![PaneId::Details], Anchor::Left(1)),
        (
            vec![
                PaneId::Chart,
                PaneId::Scene,
                PaneId::Settings,
                PaneId::Variables,
            ],
            Anchor::Right(0),
        ),
        (vec![PaneId::Plot, PaneId::Trace], Anchor::Bottom),
    ])
}

fn placement(l: &PanelLayout, shown: &[(GroupId, PaneId)], vp: [f32; 2], g: GroupId) -> Placement {
    l.arrange(shown, vp)
        .into_iter()
        .find(|&(o, _)| o == g)
        .map(|(_, p)| p)
        .expect("group is shown")
}

const DEFAULT_SHOWN: [(GroupId, PaneId); 3] = [
    (G0, PaneId::Outline),
    (G1, PaneId::Details),
    (G3, PaneId::Plot),
];

fn every_pane_once(l: &PanelLayout) {
    for &pane in PaneId::FIXED {
        let count = l.groups.iter().filter(|g| g.panes.contains(&pane)).count();
        assert_eq!(count, 1, "{pane:?}");
    }
    assert!(l.groups.iter().all(|g| !g.panes.is_empty()));
    assert_eq!(l.order.len(), l.groups.len());
}

/// The classic layout with all its groups drawn at known bounds.
fn drawn_layout() -> PanelLayout {
    let mut l = classic();
    l.set_bounds(G0, [32.0, 96.0, 284.0, 300.0]);
    l.set_bounds(G1, [328.0, 96.0, 344.0, 400.0]);
    l.set_bounds(G2, [1084.0, 96.0, 324.0, 500.0]);
    l.set_bounds(G3, [508.0, 600.0, 424.0, 260.0]);
    l.set_drawn(vec![G0, G1, G2, G3], VP, 1.0);
    l
}

#[test]
fn panes_widen_with_the_scale_the_layout_is_told() {
    let mut l = classic();
    assert_eq!(l.content_width(G0, PaneId::Outline), 264.0, "100%");
    l.set_drawn(Vec::new(), VP, 1.25);
    assert_eq!(l.content_width(G0, PaneId::Outline), 330.0);
    assert_eq!(
        l.outer_width(G0, PaneId::Outline),
        330.0 + 2.0 * theme::PANEL_PAD
    );
    assert_eq!(pane_width(PaneId::Settings, 1.25), 400.0);
    // a scale gpui cannot honor is clamped like the theme's own
    l.set_drawn(Vec::new(), VP, 9.0);
    assert_eq!(
        l.content_width(G0, PaneId::Outline),
        264.0 * theme::TEXT_SCALE_MAX
    );
    // a second layout is not told, and stays at 100%
    assert_eq!(classic().content_width(G0, PaneId::Outline), 264.0);
}

#[test]
fn the_plots_slide_clear_of_a_tall_details() {
    for vp in [[1440.0, 900.0], [1280.0, 800.0], [1920.0, 1080.0]] {
        let mut l = classic();
        l.set_bounds(G3, [0.0, 0.0, 424.0, 260.0]);
        // the details wants more than the window has
        l.set_natural_height(G1, 2000.0);
        let details = placement(&l, &DEFAULT_SHOWN, vp, G1);
        let Position::Top { x: ix, y: iy } = details.position else {
            panic!("details docks at the top")
        };
        let Position::Bottom { x: sx, .. } = placement(&l, &DEFAULT_SHOWN, vp, G3).position else {
            panic!("plot docks at the bottom")
        };
        let details_right = ix + l.outer_width(G1, PaneId::Details);
        assert!(sx >= details_right + theme::GAP - 0.01, "{vp:?}: {sx}");
        assert_eq!(
            details.max_height,
            vp[1] - Insets::default().bottom - iy,
            "{vp:?}"
        );
    }
}

#[test]
fn a_short_side_panel_leaves_the_plots_centered() {
    let mut l = classic();
    l.set_bounds(G3, [0.0, 0.0, 424.0, 260.0]);
    l.set_natural_height(G0, 300.0);
    l.set_natural_height(G1, 300.0);
    let Position::Bottom { x, .. } = placement(&l, &DEFAULT_SHOWN, VP, G3).position else {
        panic!()
    };
    assert_eq!(x, (VP[0] - l.outer_width(G3, PaneId::Plot)) * 0.5);
}

#[test]
fn with_no_gap_a_top_panel_stops_above_the_plots() {
    let mut l = classic();
    // a window too narrow for the plots beside the left column and the
    // right column
    let vp = [1100.0, 800.0];
    let shown = [
        (G0, PaneId::Outline),
        (G1, PaneId::Details),
        (G2, PaneId::Scene),
        (G3, PaneId::Plot),
    ];
    l.set_bounds(G3, [0.0, 0.0, 424.0, 260.0]);
    for g in [G0, G1, G2] {
        l.set_natural_height(g, 2000.0);
    }
    let placed = l.arrange(&shown, vp);
    let rect = |i: usize| {
        let (g, p) = placed[i];
        let w = l.outer_width(g, shown[i].1);
        match p.position {
            Position::Top { x, y } => [x, y, w, p.max_height],
            Position::Bottom { x, bottom } => [x, vp[1] - bottom - 260.0, w, 260.0],
        }
    };
    let plot = rect(3);
    for i in 0..3 {
        let r = rect(i);
        let cols = r[0] < plot[0] + plot[2] && plot[0] < r[0] + r[2];
        let rows = r[1] < plot[1] + plot[3] && plot[1] < r[1] + r[3];
        assert!(
            !(cols && rows),
            "group {i} overlaps the plots: {r:?} {plot:?}"
        );
    }
}

#[test]
fn every_pane_starts_in_exactly_one_group() {
    every_pane_once(&PanelLayout::default());
    every_pane_once(&classic());
}

/// The default's groups: outliner card, readouts, details, settings.
const OUTLINER: GroupId = G0;
const READOUTS: GroupId = G1;
const DETAILS: GroupId = G2;

#[test]
fn the_default_puts_the_outliner_left_and_readouts_above_the_details() {
    let mut l = PanelLayout::default();
    assert_eq!(l.group_of(PaneId::Scene), Some(OUTLINER));
    assert_eq!(
        l.position(OUTLINER, PaneId::Outline, VP),
        Position::Top {
            x: theme::EDGE,
            y: theme::PANEL_TOP
        }
    );
    let right_x = VP[0] - theme::EDGE - l.outer_width(DETAILS, PaneId::Details);
    // no readouts drawn: the details pane takes the top of the column
    assert_eq!(
        l.position(DETAILS, PaneId::Details, VP),
        Position::Top {
            x: right_x,
            y: theme::PANEL_TOP
        }
    );
    // readouts drawn 300 tall: the details pane sits under them
    l.set_bounds(READOUTS, [right_x, theme::PANEL_TOP, 316.0, 300.0]);
    l.set_drawn(vec![OUTLINER, READOUTS, DETAILS], VP, 1.0);
    assert_eq!(
        l.position(DETAILS, PaneId::Details, VP),
        Position::Top {
            x: right_x,
            y: theme::PANEL_TOP + 300.0 + theme::GAP
        }
    );
    // a readouts group dragged away no longer pushes it down
    l.begin_drag(READOUTS, [right_x + 10.0, theme::PANEL_TOP + 10.0]);
    l.drag_to([600.0, 300.0], VP);
    l.end_drag();
    assert_eq!(
        l.position(DETAILS, PaneId::Details, VP),
        Position::Top {
            x: right_x,
            y: theme::PANEL_TOP
        }
    );
}

#[test]
fn panels_keep_clear_of_the_dock() {
    let dock = [100.0, 832.0, 1240.0, 50.0];
    // a side panel over the dock's columns stops above it
    let mut l = PanelLayout::default();
    l.set_dock(dock);
    l.set_natural_height(DETAILS, 2000.0);
    let shown = [(DETAILS, PaneId::Details)];
    let p = placement(&l, &shown, VP, DETAILS);
    let Position::Top { y, .. } = p.position else {
        panic!("the details docks at the top")
    };
    assert_eq!(p.max_height, dock[1] - theme::GAP - y);
    // a bottom-docked group sits on top of it
    let mut l = classic();
    assert_eq!(
        l.position(G3, PaneId::Plot, VP),
        Position::Bottom {
            x: (VP[0] - l.outer_width(G3, PaneId::Plot)) * 0.5,
            bottom: DOCK_GUESS
        },
        "before the dock is measured"
    );
    l.set_dock(dock);
    let Position::Bottom { bottom, .. } = l.position(G3, PaneId::Plot, VP) else {
        panic!("the plots dock at the bottom")
    };
    assert_eq!(bottom, VP[1] - dock[1] + theme::GAP);
}

#[test]
fn the_details_sits_right_of_the_outline() {
    let l = classic();
    let Position::Top { x: hx, .. } = l.position(G0, PaneId::Outline, VP) else {
        panic!()
    };
    let Position::Top { x: ix, .. } = l.position(G1, PaneId::Details, VP) else {
        panic!()
    };
    assert_eq!(hx, theme::EDGE);
    assert_eq!(
        ix,
        theme::EDGE + l.outer_width(G0, PaneId::Outline) + theme::GAP
    );
    let Position::Top { x: rx, .. } = l.position(G2, PaneId::Chart, VP) else {
        panic!()
    };
    assert_eq!(rx + l.outer_width(G2, PaneId::Chart) + theme::EDGE, 1440.0);
    assert!(matches!(
        l.position(G3, PaneId::Plot, VP),
        Position::Bottom { .. }
    ));
}

#[test]
fn dragging_moves_a_group_and_raises_it() {
    let mut l = classic();
    l.set_bounds(G0, [32.0, 96.0, 284.0, 300.0]);
    l.begin_drag(G0, [50.0, 100.0]);
    assert!(l.dragging());
    assert_eq!(l.order.last(), Some(&G0));
    l.drag_to([150.0, 300.0], VP);
    l.end_drag();
    assert_eq!(l.group(G0).and_then(|g| g.moved), Some([132.0, 296.0]));
    assert_eq!(
        l.position(G0, PaneId::Outline, VP),
        Position::Top { x: 132.0, y: 296.0 }
    );
}

#[test]
fn tabs_fall_back_to_the_first_visible_pane() {
    let mut l = classic();
    let visible = [PaneId::Scene, PaneId::Settings];
    assert_eq!(l.shown_pane(G2, &visible), Some(PaneId::Scene));
    l.focus(PaneId::Settings);
    assert_eq!(l.shown_pane(G2, &visible), Some(PaneId::Settings));
    assert_eq!(l.shown_pane(G2, &[PaneId::Scene]), Some(PaneId::Scene));
    assert_eq!(l.shown_pane(G3, &visible), None);
}

#[test]
fn dropping_a_panel_on_another_merges_them() {
    let mut l = drawn_layout();
    l.begin_drag(G0, [100.0, 110.0]);
    // over the right group, which is drawn behind nothing
    l.drag_to([1200.0, 300.0], VP);
    assert_eq!(l.merge_target(), Some((G2, DropKind::Merge)));
    l.end_drag();
    assert!(l.group(G0).is_none(), "the dragged group is gone");
    let right = l.group(G2).expect("target kept");
    assert_eq!(right.panes.last(), Some(&PaneId::Outline));
    assert_eq!(right.active, Some(PaneId::Outline));
    assert_eq!(right.moved, None, "the target keeps its place");
    every_pane_once(&l);
}

#[test]
fn dropping_on_empty_space_only_moves() {
    let mut l = drawn_layout();
    l.begin_drag(G0, [100.0, 110.0]);
    l.drag_to([700.0, 300.0], VP);
    assert_eq!(l.merge_target(), None);
    l.end_drag();
    assert_eq!(l.groups.len(), 4);
    assert!(l.group(G0).and_then(|g| g.moved).is_some());
}

#[test]
fn a_locked_group_neither_moves_nor_takes_a_drop() {
    let mut l = drawn_layout();
    l.toggle_locked(G2);
    l.begin_drag(G2, [1100.0, 110.0]);
    assert!(!l.dragging());
    l.begin_drag(G0, [100.0, 110.0]);
    l.drag_to([1200.0, 300.0], VP);
    assert_eq!(l.merge_target(), None);
    l.begin_resize(G2, ResizeEdges::RIGHT, [1408.0, 200.0]);
    assert!(!l.dragging() || l.merge_target().is_none());
}

#[test]
fn a_dragged_tab_tears_out_into_its_own_group() {
    let mut l = drawn_layout();
    l.press_tab(G2, PaneId::Scene, [1150.0, 120.0]);
    // a small wobble is still a click
    l.drag_to([1153.0, 122.0], VP);
    assert_eq!(l.groups.len(), 4);
    l.drag_to([800.0, 400.0], VP);
    assert_eq!(l.groups.len(), 5);
    let new = l.group_of(PaneId::Scene).expect("scene has a group");
    assert_ne!(new, G2);
    assert!(!l
        .group(G2)
        .is_some_and(|g| g.panes.contains(&PaneId::Scene)));
    assert_eq!(
        l.group(new).and_then(|g| g.moved),
        Some([800.0 - TEAR_GRAB[0], 400.0 - TEAR_GRAB[1]])
    );
    assert!(l.dragging(), "the torn tab keeps following the pointer");
    l.end_drag();
    every_pane_once(&l);
}

#[test]
fn a_torn_tab_can_be_dropped_into_another_group() {
    let mut l = drawn_layout();
    l.press_tab(G2, PaneId::Settings, [1150.0, 120.0]);
    l.drag_to([600.0, 650.0], VP);
    assert_eq!(l.merge_target(), Some((G3, DropKind::Merge)));
    l.end_drag();
    let plots = l.group(G3).expect("plots");
    assert!(plots.panes.contains(&PaneId::Settings));
    assert_eq!(l.groups.len(), 4);
    every_pane_once(&l);
}

#[test]
fn the_only_pane_of_a_group_does_not_split() {
    let mut l = drawn_layout();
    assert_eq!(l.tear_out(G0, PaneId::Outline, [0.0, 0.0]), None);
}

#[test]
fn resizing_keeps_to_the_limits() {
    let pad = 2.0 * theme::PANEL_PAD;
    let r = resize_rect(
        [100.0, 100.0, 300.0, 400.0],
        ResizeEdges::RIGHT,
        [50.0, 9.0],
        VP,
    );
    assert_eq!(r, [100.0, 100.0, 350.0, 400.0]);
    let r = resize_rect(
        [100.0, 100.0, 300.0, 400.0],
        ResizeEdges::LEFT,
        [-50.0, 0.0],
        VP,
    );
    assert_eq!(r, [50.0, 100.0, 350.0, 400.0], "the right edge stays");
    let r = resize_rect(
        [100.0, 100.0, 300.0, 400.0],
        ResizeEdges::BOTTOM_LEFT,
        [500.0, -900.0],
        VP,
    );
    assert_eq!(r[2], CONTENT_WIDTH_RANGE[0] + pad);
    assert_eq!(r[0] + r[2], 400.0);
    assert_eq!(r[3], MIN_PANEL_HEIGHT);
    let r = resize_rect(
        [100.0, 100.0, 300.0, 400.0],
        ResizeEdges::BOTTOM_RIGHT,
        [5000.0, 5000.0],
        VP,
    );
    assert_eq!(r[2], CONTENT_WIDTH_RANGE[1] + pad);
    assert_eq!(
        r[3],
        VP[1] - 100.0 - 8.0,
        "stops short of the window bottom"
    );
}

#[test]
fn resizing_a_left_column_keeps_it_docked() {
    let mut l = drawn_layout();
    l.begin_resize(G0, ResizeEdges::BOTTOM_RIGHT, [316.0, 396.0]);
    l.drag_to([366.0, 456.0], VP);
    l.end_drag();
    let g = l.group(G0).expect("outline");
    assert_eq!(g.moved, None);
    assert_eq!(g.width, Some(284.0 + 50.0 - 2.0 * theme::PANEL_PAD));
    assert_eq!(g.height, Some(360.0));
    // the details moves along with the wider outline
    let Position::Top { x, .. } = l.position(G1, PaneId::Details, VP) else {
        panic!()
    };
    assert_eq!(x, theme::EDGE + 334.0 + theme::GAP);
}

#[test]
fn resizing_a_right_column_from_its_inner_edge_keeps_it_docked() {
    let mut l = drawn_layout();
    l.begin_resize(G2, ResizeEdges::LEFT, [1084.0, 200.0]);
    l.drag_to([1034.0, 200.0], VP);
    l.end_drag();
    let g = l.group(G2).expect("right group");
    assert_eq!(g.moved, None);
    assert_eq!(g.width, Some(374.0 - 2.0 * theme::PANEL_PAD));
    // its right edge stays on the window edge
    let Position::Top { x, .. } = l.position(G2, PaneId::Chart, VP) else {
        panic!()
    };
    assert_eq!(x + l.outer_width(G2, PaneId::Chart) + theme::EDGE, VP[0]);
}

#[test]
fn resizing_a_column_from_its_outer_edge_frees_it() {
    let mut l = drawn_layout();
    l.begin_resize(G2, ResizeEdges::RIGHT, [1407.0, 200.0]);
    l.drag_to([1387.0, 200.0], VP);
    l.end_drag();
    assert_eq!(l.group(G2).and_then(|g| g.moved), Some([1084.0, 96.0]));
    let mut l = drawn_layout();
    l.begin_resize(G0, ResizeEdges::LEFT, [32.0, 200.0]);
    l.end_drag();
    assert_eq!(l.group(G0).and_then(|g| g.moved), Some([32.0, 96.0]));
}

#[test]
fn pinning_moves_the_selection_details_beside() {
    let mut l = drawn_layout();
    l.sync_pins(&[7]);
    assert_eq!(l.group_of(PaneId::PinnedDetails(7)), Some(G1));
    let g = l.group_of(PaneId::Details).expect("new details group");
    assert_ne!(g, G1);
    assert_eq!(
        l.group(g).and_then(|g| g.moved),
        Some([328.0 + 344.0 + theme::GAP, 96.0])
    );
    // unchanged pins leave the layout alone
    let before = l.groups.clone();
    l.sync_pins(&[7]);
    assert_eq!(l.groups, before);
    // unpinning in place puts the details back in the pinned spot
    l.unpin_details(7);
    assert_eq!(l.group_of(PaneId::Details), Some(G1));
    assert!(l.group(g).is_none());
    every_pane_once(&l);
}

#[test]
fn pinning_a_right_column_details_opens_the_next_to_its_left() {
    let mut l = PanelLayout::default();
    let w = l.outer_width(DETAILS, PaneId::Details);
    let x = VP[0] - theme::EDGE - w;
    l.set_bounds(DETAILS, [x, 400.0, w, 300.0]);
    l.set_drawn(vec![OUTLINER, DETAILS], VP, 1.0);
    l.sync_pins(&[7]);
    let g = l.group_of(PaneId::Details).expect("new details group");
    assert_eq!(
        l.group(g).and_then(|g| g.moved),
        Some([x - theme::GAP - w, 400.0])
    );
    every_pane_once(&l);
}

#[test]
fn a_closed_pin_leaves_its_group() {
    let mut l = drawn_layout();
    l.sync_pins(&[7, 9]);
    assert!(l.group_of(PaneId::PinnedDetails(9)).is_some());
    l.sync_pins(&[9]);
    assert!(l.group_of(PaneId::PinnedDetails(7)).is_none());
    assert!(l.group(G1).is_none(), "the emptied group goes");
    every_pane_once(&l);
}

#[test]
fn the_layout_round_trips_through_the_prefs() {
    let mut l = drawn_layout();
    l.begin_drag(G0, [100.0, 110.0]);
    l.drag_to([1200.0, 300.0], VP);
    l.end_drag();
    l.press_tab(G2, PaneId::Scene, [1150.0, 120.0]);
    l.drag_to([800.0, 400.0], VP);
    l.end_drag();
    l.begin_resize(G3, ResizeEdges::BOTTOM_RIGHT, [900.0, 850.0]);
    l.drag_to([950.0, 870.0], VP);
    l.end_drag();
    l.toggle_minimized(G3);
    l.toggle_locked(G3);
    l.sync_pins(&[3]);
    let text = l.to_pref();
    assert!(!text.contains('\n'));
    let back = PanelLayout::from_pref(&text).expect("parses");
    every_pane_once(&back);
    assert_eq!(back.to_pref(), text);
    let plots = back
        .group(back.group_of(PaneId::Plot).expect("plot"))
        .expect("group");
    assert!(plots.minimized && plots.locked);
    assert!(plots.width.is_some() && plots.height.is_some());
}

#[test]
fn a_line_saved_before_the_variables_pane_puts_it_after_settings() {
    let old = classic().to_pref().replace(",variables", "");
    assert!(!old.contains("variables"));
    let l = PanelLayout::from_pref(&old).expect("still read");
    every_pane_once(&l);
    let g = l
        .groups
        .iter()
        .find(|g| g.panes.contains(&PaneId::Settings))
        .unwrap();
    assert_eq!(
        g.panes,
        [
            PaneId::Chart,
            PaneId::Scene,
            PaneId::Settings,
            PaneId::Variables
        ]
    );
}

#[test]
fn a_bad_prefs_line_is_refused() {
    assert!(PanelLayout::from_pref("").is_none());
    assert!(PanelLayout::from_pref("outline:L0:-:-:-:-:").is_none());
    let good = classic().to_pref();
    // a line saved before the redesign (no version) gives the default
    let unversioned = good.strip_prefix(PREF_VERSION).expect("versioned");
    assert!(PanelLayout::from_pref(unversioned).is_none());
    assert!(PanelLayout::from_pref(&PanelLayout::default().to_pref()).is_some());
    assert!(PanelLayout::from_pref(&good.replace(":R0:", ":Rx:")).is_none());
    assert!(PanelLayout::from_pref(&good).is_some());
    assert!(PanelLayout::from_pref(&good.replace("plot", "nope")).is_none());
    assert!(PanelLayout::from_pref(&format!("{good} / scene:R:-:-:-:-:")).is_none());
    assert!(PanelLayout::from_pref(&good.replace(":L1:", ":Lx:")).is_none());
}

#[test]
fn dropping_on_a_panels_lower_part_splits_it() {
    let mut l = drawn_layout();
    // drag the bottom group by its header over the outline's top half
    l.begin_drag(G3, [520.0, 610.0]);
    l.drag_to([100.0, 120.0], VP);
    assert_eq!(l.merge_target(), Some((G0, DropKind::Merge)));
    // its lower part asks for a split
    l.drag_to([100.0, 380.0], VP);
    assert_eq!(l.merge_target(), Some((G0, DropKind::Split)));
    l.end_drag();
    let g = l.group(G0).unwrap();
    assert!(l.group(G3).is_none());
    assert_eq!(g.panes, vec![PaneId::Outline]);
    let split = g.split.as_ref().expect("split");
    assert_eq!(split.panes, vec![PaneId::Plot, PaneId::Trace]);
    assert_eq!(split.fraction, SPLIT_FRACTION);
    assert_eq!(g.height, Some(SPLIT_HEIGHT), "room for both sections");
    let visible = [PaneId::Outline, PaneId::Plot, PaneId::Trace];
    assert_eq!(l.shown_pane(G0, &visible), Some(PaneId::Outline));
    assert_eq!(l.shown_below(G0, &visible), Some(PaneId::Plot));
    l.focus(PaneId::Trace);
    assert_eq!(l.shown_below(G0, &visible), Some(PaneId::Trace));
    assert_eq!(l.shown_pane(G0, &visible), Some(PaneId::Outline));
    // with nothing visible above, the lower panes show as the panel
    assert_eq!(l.shown_pane(G0, &[PaneId::Plot]), Some(PaneId::Plot));
    assert_eq!(l.shown_below(G0, &[PaneId::Plot]), None);
    assert_eq!(l.group_of(PaneId::Plot), Some(G0));
}

#[test]
fn a_split_comes_apart_by_tearing_out_or_joining_the_tabs() {
    let mut l = drawn_layout();
    l.split_into(G3, G0);
    // tearing out the last lower pane ends the split
    l.press_tab(G0, PaneId::Plot, [100.0, 500.0]);
    l.drag_to([300.0, 520.0], VP);
    l.end_drag();
    let g = l.group(G0).unwrap();
    assert_eq!(g.split.as_ref().unwrap().panes, vec![PaneId::Trace]);
    l.press_tab(G0, PaneId::Trace, [100.0, 500.0]);
    l.drag_to([300.0, 520.0], VP);
    l.end_drag();
    assert!(l.group(G0).unwrap().split.is_none());
    // join puts the lower panes in the upper tabs
    let mut l = drawn_layout();
    l.split_into(G3, G0);
    l.unsplit(G0);
    let g = l.group(G0).unwrap();
    assert!(g.split.is_none());
    assert_eq!(g.panes, vec![PaneId::Outline, PaneId::Plot, PaneId::Trace]);
    // emptying the upper section lifts the lower one into its place
    let mut l = drawn_layout();
    l.split_into(G3, G0);
    l.remove_pane(PaneId::Outline);
    let g = l.group(G0).unwrap();
    assert_eq!(g.panes, vec![PaneId::Plot, PaneId::Trace]);
    assert!(g.split.is_none());
}

#[test]
fn the_divider_shares_the_height_and_double_click_evens_it() {
    let mut l = drawn_layout();
    l.split_into(G3, G0);
    l.begin_divider(G0, [100.0, 300.0], 400.0);
    l.drag_to([100.0, 380.0], VP);
    let f = l.group(G0).unwrap().split.as_ref().unwrap().fraction;
    assert!((f - 0.7).abs() < 1e-5, "{f}");
    // it stops short of squeezing either section away
    l.drag_to([100.0, 2000.0], VP);
    let f = l.group(G0).unwrap().split.as_ref().unwrap().fraction;
    assert!((f - (1.0 - MIN_SECTION)).abs() < 1e-5, "{f}");
    l.end_drag();
    l.reset_divider(G0);
    let f = l.group(G0).unwrap().split.as_ref().unwrap().fraction;
    assert_eq!(f, SPLIT_FRACTION);
}

#[test]
fn double_clicking_an_edge_gives_back_the_panels_own_size() {
    let mut l = drawn_layout();
    l.begin_resize(G2, ResizeEdges::BOTTOM_LEFT, [1084.0, 596.0]);
    l.drag_to([1000.0, 700.0], VP);
    l.end_drag();
    let g = l.group(G2).unwrap();
    assert!(g.width.is_some() && g.height.is_some());
    l.reset_size(G2, ResizeEdges::RIGHT);
    let g = l.group(G2).unwrap();
    assert_eq!(g.width, None);
    assert!(g.height.is_some(), "a side edge leaves the height");
    l.reset_size(G2, ResizeEdges::BOTTOM);
    assert_eq!(l.group(G2).unwrap().height, None);
    // a pinned panel keeps its size
    l.begin_resize(G2, ResizeEdges::RIGHT, [1408.0, 300.0]);
    l.drag_to([1300.0, 300.0], VP);
    l.end_drag();
    l.toggle_locked(G2);
    l.reset_size(G2, ResizeEdges::RIGHT);
    assert!(l.group(G2).unwrap().width.is_some());
}

#[test]
fn a_split_survives_the_prefs_line_and_old_lines_still_read() {
    let mut l = PanelLayout::default();
    let plot = l.group_of(PaneId::Plot).unwrap();
    let outline = l.group_of(PaneId::Outline).unwrap();
    l.split_into(plot, outline);
    if let Some(s) = l.group_mut(outline).and_then(|g| g.split.as_mut()) {
        s.fraction = 0.625;
    }
    let line = l.to_pref();
    let back = PanelLayout::from_pref(&line).expect("reads back");
    let g = back.group(back.group_of(PaneId::Outline).unwrap()).unwrap();
    let split = g.split.as_ref().expect("split kept");
    assert_eq!(
        split.panes,
        vec![PaneId::Plot, PaneId::Trace, PaneId::Chart]
    );
    assert_eq!(split.fraction, 0.625);
    assert_eq!(back.to_pref(), line);
    // a line from before split panels: seven fields a group
    let old = "2|outline,scene:L0:-:-:-:-: / plot,trace,chart:R0:-:-:-:-: / \
               details:R1:-:-:-:-: / settings:F:-:-:-:-:";
    let old = old
        .replace("\\\n", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let l = PanelLayout::from_pref(&old).expect("an older line reads");
    assert!(l.groups.iter().all(|g| g.split.is_none()));
    // a pane held twice (here in a split and in another group) is
    // refused, as is a malformed split
    let twice = old.replacen("L0:-:-:-:-:", "L0:-:-:-:-::trace;-;0.5", 1);
    assert!(PanelLayout::from_pref(&twice).is_none());
    let malformed = old.replacen("L0:-:-:-:-:", "L0:-:-:-:-::trace", 1);
    assert!(PanelLayout::from_pref(&malformed).is_none());
}

#[test]
fn opening_an_objects_properties_adds_a_panel_beside_the_details() {
    let mut l = PanelLayout::default();
    l.set_drawn(Vec::new(), VP, 1.0);
    let details = l.group_of(PaneId::Details).unwrap();
    l.open_details(7);
    l.open_details(9);
    // the selection's details stays where it was
    assert_eq!(l.group_of(PaneId::Details), Some(details));
    let a = l.group_of(PaneId::PinnedDetails(7)).unwrap();
    let b = l.group_of(PaneId::PinnedDetails(9)).unwrap();
    assert!(a != b && a != details && b != details);
    let (pa, pb) = (l.group(a).unwrap().moved, l.group(b).unwrap().moved);
    assert!(pa.is_some() && pa != pb, "each opens in its own place");
    // opening one again raises it rather than adding another
    let count = l.groups.len();
    l.open_details(7);
    assert_eq!(l.groups.len(), count);
    assert_eq!(l.order.last(), Some(&a));
    // and pins sync leaves them alone
    l.sync_pins(&[7, 9]);
    assert_eq!(l.groups.len(), count);
    l.sync_pins(&[9]);
    assert!(l.group_of(PaneId::PinnedDetails(7)).is_none());
}

// ---- insets, corner anchors and snapping -------------------------------

#[test]
fn the_insets_move_every_docked_group() {
    let insets = Insets::new(96.0, 20.0, 30.0, 40.0);
    let l = classic().with_insets(insets);
    assert_eq!(l.insets(), insets);
    // the top-left row starts at the left and top insets
    assert_eq!(
        l.position(G0, PaneId::Outline, VP),
        Position::Top { x: 40.0, y: 96.0 }
    );
    assert_eq!(
        l.position(G1, PaneId::Details, VP),
        Position::Top {
            x: 40.0 + l.outer_width(G0, PaneId::Outline) + theme::GAP,
            y: 96.0
        }
    );
    // the right column keeps the right inset
    assert_eq!(
        l.position(G2, PaneId::Chart, VP),
        Position::Top {
            x: VP[0] - 20.0 - l.outer_width(G2, PaneId::Chart),
            y: 96.0
        }
    );
    // a tall panel stops at the bottom inset, and a bottom one leaves the
    // top inset clear
    let mut l = l;
    l.set_natural_height(G0, 2000.0);
    let shown = [(G0, PaneId::Outline), (G3, PaneId::Plot)];
    assert_eq!(
        placement(&l, &[shown[0]], VP, G0).max_height,
        VP[1] - 30.0 - 96.0
    );
    let plots = placement(&l, &shown, VP, G3);
    let Position::Bottom { bottom, .. } = plots.position else {
        panic!("the plots dock at the bottom")
    };
    assert_eq!(plots.max_height, VP[1] - bottom - 96.0);
}

#[test]
fn the_default_insets_are_the_old_margins() {
    assert_eq!(
        Insets::default(),
        Insets::new(theme::PANEL_TOP, theme::EDGE, theme::EDGE, theme::EDGE)
    );
    assert_eq!(Insets::uniform(8.0).frame(VP), [8.0, 8.0, 1424.0, 884.0]);
    // nonsense is no inset at all
    let l = classic().with_insets(Insets::new(f32::NAN, -5.0, f32::INFINITY, 12.0));
    assert_eq!(l.insets(), Insets::new(0.0, 0.0, 0.0, 12.0));
}

/// A group in each corner, plus a second slot in three of them.
fn corners() -> PanelLayout {
    use Corner::*;
    use Flow::*;
    PanelLayout::with_groups(vec![
        (vec![PaneId::Outline], Anchor::Corner(TopLeft, Column, 0)),
        (vec![PaneId::Details], Anchor::Corner(TopLeft, Column, 1)),
        (vec![PaneId::Chart], Anchor::Corner(TopRight, Row, 0)),
        (vec![PaneId::Scene], Anchor::Corner(TopRight, Row, 1)),
        (vec![PaneId::Plot], Anchor::Corner(BottomLeft, Row, 0)),
        (vec![PaneId::Trace], Anchor::Corner(BottomRight, Column, 0)),
        (
            vec![PaneId::Settings, PaneId::Variables],
            Anchor::Corner(BottomRight, Column, 1),
        ),
    ])
}

#[test]
fn groups_dock_in_any_corner_in_a_row_or_a_column() {
    let (g4, g5, g6) = (GroupId(4), GroupId(5), GroupId(6));
    let mut l = corners();
    let (edge, top, gap) = (theme::EDGE, theme::PANEL_TOP, theme::GAP);
    // a column down the left: the second slot waits for the first to be
    // drawn, then sits under it
    assert_eq!(
        l.position(G0, PaneId::Outline, VP),
        Position::Top { x: edge, y: top }
    );
    assert_eq!(
        l.position(G1, PaneId::Details, VP),
        Position::Top { x: edge, y: top }
    );
    l.set_bounds(G0, [edge, top, 292.0, 250.0]);
    l.set_bounds(g5, [1100.0, 600.0, 316.0, 180.0]);
    l.set_drawn(vec![G0, G1, G2, G3, g4, g5, g6], VP, 1.0);
    assert_eq!(
        l.position(G1, PaneId::Details, VP),
        Position::Top {
            x: edge,
            y: top + 250.0 + gap
        }
    );
    // a row along the top from the right: the second slot is to the left
    let chart_w = l.outer_width(G2, PaneId::Chart);
    let scene_w = l.outer_width(G3, PaneId::Scene);
    assert_eq!(
        l.position(G2, PaneId::Chart, VP),
        Position::Top {
            x: VP[0] - edge - chart_w,
            y: top
        }
    );
    assert_eq!(
        l.position(G3, PaneId::Scene, VP),
        Position::Top {
            x: VP[0] - edge - chart_w - gap - scene_w,
            y: top
        }
    );
    // the bottom corners sit on the bottom inset, and a column there
    // stacks upward
    assert_eq!(
        l.position(g4, PaneId::Plot, VP),
        Position::Bottom {
            x: edge,
            bottom: edge
        }
    );
    let trace_w = l.outer_width(g5, PaneId::Trace);
    assert_eq!(
        l.position(g5, PaneId::Trace, VP),
        Position::Bottom {
            x: VP[0] - edge - trace_w,
            bottom: edge
        }
    );
    assert_eq!(
        l.position(g6, PaneId::Settings, VP),
        Position::Bottom {
            x: VP[0] - edge - l.outer_width(g6, PaneId::Settings),
            bottom: edge + 180.0 + gap
        }
    );
    // the two older anchors are corners too
    assert_eq!(
        Anchor::Left(2).dock(),
        Anchor::Corner(Corner::TopLeft, Flow::Row, 2).dock()
    );
    assert_eq!(
        Anchor::Right(1).dock(),
        Some((Corner::TopRight, Flow::Column, 1))
    );
    assert_eq!(Anchor::Bottom.dock(), None);
}

#[test]
fn a_bottom_corner_group_stays_put_and_the_column_above_stops_at_it() {
    let g4 = GroupId(4);
    let mut l = corners();
    l.set_bounds(g4, [theme::EDGE, 646.0, 316.0, 240.0]);
    l.set_natural_height(G0, 2000.0);
    let shown = [(G0, PaneId::Outline), (g4, PaneId::Plot)];
    // unlike a bottom-centered group it does not slide clear of the
    // column: the column stops above it instead
    let plot = placement(&l, &shown, VP, g4);
    assert_eq!(
        plot.position,
        Position::Bottom {
            x: theme::EDGE,
            bottom: theme::EDGE
        }
    );
    let outline = placement(&l, &shown, VP, G0);
    assert_eq!(
        outline.max_height,
        646.0 - theme::GAP - theme::PANEL_TOP,
        "down to the plot, less the gap"
    );
    // over the dock's columns it sits on the dock; beside the dock it
    // keeps to the bottom inset
    l.set_dock([100.0, 832.0, 600.0, 50.0]);
    assert_eq!(
        l.position(g4, PaneId::Plot, VP),
        Position::Bottom {
            x: theme::EDGE,
            bottom: VP[1] - 832.0 + theme::GAP
        }
    );
    l.set_dock([500.0, 832.0, 440.0, 50.0]);
    assert_eq!(
        l.position(g4, PaneId::Plot, VP),
        Position::Bottom {
            x: theme::EDGE,
            bottom: theme::EDGE
        }
    );
    l.clear_dock();
    assert_eq!(
        l.position(g4, PaneId::Plot, VP),
        Position::Bottom {
            x: theme::EDGE,
            bottom: theme::EDGE
        }
    );
}

#[test]
fn resizing_a_corner_column_from_its_inner_edge_keeps_it_docked() {
    let mut l = corners();
    l.set_bounds(G0, [theme::EDGE, theme::PANEL_TOP, 292.0, 250.0]);
    l.set_drawn(vec![G0], VP, 1.0);
    l.begin_resize(G0, ResizeEdges::BOTTOM_RIGHT, [306.0, 308.0]);
    l.drag_free_to([356.0, 348.0], VP);
    l.end_drag();
    let g = l.group(G0).expect("outline");
    assert_eq!(g.moved, None);
    assert_eq!(g.height, Some(290.0));
    // from its outer edge, or in a bottom corner, it is set free
    l.begin_resize(G0, ResizeEdges::LEFT, [theme::EDGE, 200.0]);
    l.end_drag();
    assert!(l.group(G0).is_some_and(|g| g.moved.is_some()));
    let g4 = GroupId(4);
    l.set_bounds(g4, [theme::EDGE, 646.0, 316.0, 240.0]);
    l.begin_resize(g4, ResizeEdges::RIGHT, [330.0, 700.0]);
    l.end_drag();
    assert_eq!(
        l.group(g4).and_then(|g| g.moved),
        Some([theme::EDGE, 646.0])
    );
}

#[test]
fn corner_anchors_survive_the_prefs_line() {
    let l = corners();
    let line = l.to_pref();
    for key in [
        ":TLc0:", ":TLc1:", ":TRr0:", ":TRr1:", ":BLr0:", ":BRc0:", ":BRc1:",
    ] {
        assert!(line.contains(key), "{key} in {line}");
    }
    let back = PanelLayout::from_pref(&line).expect("reads back");
    assert_eq!(back.to_pref(), line);
    let anchors = |l: &PanelLayout| l.groups.iter().map(|g| g.anchor).collect::<Vec<_>>();
    assert_eq!(anchors(&back), anchors(&l));
    // a corner that is not one, a flow that is not one, a missing slot
    for bad in [":TXc0:", ":TLx0:", ":TLc:", ":TL:"] {
        assert!(
            PanelLayout::from_pref(&line.replace(":TLc0:", bad)).is_none(),
            "{bad}"
        );
    }
}

#[test]
fn a_dragged_panel_snaps_to_the_insets_and_its_neighbors() {
    let mut l = drawn_layout();
    // the outline, 284 by 300, dragged near the top left of the insets
    l.begin_drag(G0, [50.0, 100.0]);
    l.drag_to([36.0, 68.0], VP);
    assert_eq!(
        l.group(G0).and_then(|g| g.moved),
        Some([theme::EDGE, theme::PANEL_TOP])
    );
    assert_eq!(
        l.snap_lines(),
        SnapLines {
            x: Some(theme::EDGE),
            y: Some(theme::PANEL_TOP)
        }
    );
    // then to just under the details panel (328..672 across, 96..496
    // down): a gap below it, left sides in line
    l.drag_to([350.0, 513.0], VP);
    assert_eq!(l.group(G0).and_then(|g| g.moved), Some([328.0, 506.0]));
    assert_eq!(
        l.snap_lines(),
        SnapLines {
            x: Some(328.0),
            y: Some(506.0)
        }
    );
    // out in the open it follows the pointer
    l.drag_to([760.0, 250.0], VP);
    assert_eq!(l.group(G0).and_then(|g| g.moved), Some([742.0, 246.0]));
    assert!(l.snap_lines().is_empty());
    l.end_drag();
    assert!(l.snap_lines().is_empty());
}

#[test]
fn snapping_can_be_held_off_or_turned_off() {
    let mut l = drawn_layout();
    assert_eq!(l.snap_distance(), SNAP_DISTANCE);
    // with a modifier held, say
    l.begin_drag(G0, [50.0, 100.0]);
    l.drag_free_to([36.0, 68.0], VP);
    assert_eq!(l.group(G0).and_then(|g| g.moved), Some([18.0, 64.0]));
    l.end_drag();
    // or for good
    let mut l = drawn_layout();
    l.set_snap_distance(0.0);
    l.begin_drag(G0, [50.0, 100.0]);
    l.drag_to([36.0, 68.0], VP);
    assert_eq!(l.group(G0).and_then(|g| g.moved), Some([18.0, 64.0]));
    l.set_snap_distance(f32::NAN);
    assert_eq!(l.snap_distance(), 0.0);
    // a wider reach: 12 points under the top inset now snaps
    l.set_snap_distance(SNAP_DISTANCE);
    l.drag_to([618.0, 74.0], VP);
    assert_eq!(l.group(G0).and_then(|g| g.moved), Some([600.0, 70.0]));
    l.set_snap_distance(20.0);
    l.drag_to([618.0, 74.0], VP);
    assert_eq!(
        l.group(G0).and_then(|g| g.moved),
        Some([600.0, theme::PANEL_TOP])
    );
}

#[test]
fn a_panel_over_a_drop_target_does_not_snap() {
    let mut l = drawn_layout();
    // the outline held 4 points right of the details panel's left side,
    // with the pointer inside that panel: it is about to merge
    l.begin_drag(G0, [50.0, 100.0]);
    l.drag_to([350.0, 104.0], VP);
    assert_eq!(l.merge_target(), Some((G1, DropKind::Merge)));
    assert_eq!(l.group(G0).and_then(|g| g.moved), Some([332.0, 100.0]));
    assert!(l.snap_lines().is_empty());
}

#[test]
fn a_resized_edge_snaps_to_a_neighbor_within_the_size_limits() {
    let mut l = drawn_layout();
    // the outline's right edge (at 316) dragged to 5 short of a gap from
    // the details panel (at 328): it stops the gap away
    l.begin_resize(G0, ResizeEdges::RIGHT, [316.0, 200.0]);
    l.drag_to([313.0, 200.0], VP);
    assert_eq!(l.bounds(G0), Some([32.0, 96.0, 286.0, 300.0]));
    assert_eq!(l.snap_lines().x, Some(318.0));
    l.end_drag();
    assert_eq!(
        l.group(G0).and_then(|g| g.width),
        Some(286.0 - 2.0 * theme::PANEL_PAD)
    );
    // its bottom edge lines up with the bottom of the panel beside it
    l.begin_resize(G0, ResizeEdges::BOTTOM, [100.0, 396.0]);
    l.drag_to([100.0, 491.0], VP);
    assert_eq!(l.group(G0).and_then(|g| g.height), Some(400.0));
    l.end_drag();
    // a snap that would make a panel narrower than it may be is let go
    let mut l = drawn_layout();
    let min = CONTENT_WIDTH_RANGE[0] + 2.0 * theme::PANEL_PAD;
    l.set_bounds(G0, [32.0, 96.0, min, 300.0]);
    l.set_bounds(G1, [32.0 + min + 4.0, 96.0, 344.0, 400.0]);
    l.begin_resize(G0, ResizeEdges::RIGHT, [32.0 + min, 200.0]);
    l.drag_to([32.0 + min, 200.0], VP);
    assert_eq!(l.bounds(G0), Some([32.0, 96.0, min, 300.0]));
    assert!(l.snap_lines().is_empty());
}
