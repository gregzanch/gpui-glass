//! The table, the tree and the small controls, driven through the
//! crate's public API with a simulated pointer and keys in gpui's
//! headless windows.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test data
//! ```

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_glass::controls::{
    checkbox_row, progress_row, Collapsing, COLLAPSING_BODY, COLLAPSING_HEAD,
};
use gpui_glass::motion;
use gpui_glass::table::{Cell, Column, Table, TABLE, TABLE_HEAD};
use gpui_glass::tree::{Tree, TreeItem, ROW_HEIGHT, TREE};
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui tests name theirs in full
use core::prelude::v1::test;

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_click(at, Modifiers::none());
    redraw(cx);
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"))
}

/// Height of the table's header and of each of its rows.
const TABLE_ROW: f32 = 30.0;

/// A table of three parts and their masses, in an order that no column
/// sorts to. The test owns the selection when `owned` is set.
struct Parts {
    data: Rc<Vec<(&'static str, f64)>>,
    picked: Rc<RefCell<Vec<Option<usize>>>>,
    owned: Option<Option<usize>>,
}

impl Render for Parts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let data = self.data.clone();
        let picked = self.picked.clone();
        let view = cx.entity();
        let owned = self.owned.is_some();
        let table = Table::new("parts")
            .column(Column::new("Part").width(160.0).sortable())
            .column(Column::new("Mass").width(120.0).right().sortable())
            .rows(data.len(), move |row, col| match col {
                0 => Cell::text(data[row].0),
                _ => Cell::number(data[row].1, format!("{} kg", data[row].1)),
            })
            .on_select(move |row, _, cx| {
                picked.borrow_mut().push(row);
                if owned {
                    view.update(cx, |parts, cx| {
                        parts.owned = Some(row);
                        cx.notify();
                    });
                }
            })
            .height(190.0);
        let table = match self.owned {
            Some(row) => table.selected(row),
            None => table,
        };
        div()
            .size_full()
            .p(px(20.0))
            .child(div().w(px(400.0)).child(table))
    }
}

struct TableBench<'a> {
    cx: &'a mut VisualTestContext,
    picked: Rc<RefCell<Vec<Option<usize>>>>,
}

fn parts<'a>(cx: &'a mut TestAppContext, owned: Option<Option<usize>>) -> TableBench<'a> {
    start(cx);
    let picked = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let picked = picked.clone();
        move |_, _| Parts {
            // masses 30, 10, 20: rows 1, 2, 0 going up
            data: Rc::new(vec![("spar", 30.0), ("Tip", 10.0), ("rib", 20.0)]),
            picked,
            owned,
        }
    });
    redraw(cx);
    TableBench { cx, picked }
}

impl TableBench<'_> {
    /// The middle of the row drawn at `place`, counted from 0 below the
    /// header.
    fn row(&mut self, place: usize) -> Point<Pixels> {
        let table = bounds(self.cx, TABLE);
        point(
            table.left() + px(60.0),
            table.top() + px(TABLE_ROW * (place as f32 + 1.5)),
        )
    }

    fn click_row(&mut self, place: usize) -> Option<usize> {
        let at = self.row(place);
        click(self.cx, at);
        self.picked.borrow().last().copied().flatten()
    }

    fn click_head(&mut self, column: usize) {
        let selector: &'static str = match column {
            0 => "glass-table-head-0",
            _ => "glass-table-head-1",
        };
        assert!(selector.starts_with(TABLE_HEAD));
        let at = bounds(self.cx, selector).center();
        click(self.cx, at);
    }
}

/// The one element named `label` in the window's last frame, as
/// gpui-kit's tests and driver find it ([`gpui_glass::debug`]).
fn named(cx: &mut VisualTestContext, label: &str) -> gpui_kit::test::ElementSnapshot {
    use gpui_kit::test::TestQueryExt;
    cx.update(|window, _| window.find_by_label(label))
}

#[gpui::test]
fn the_cells_and_headers_are_found_by_their_words(cx: &mut TestAppContext) {
    let b = parts(cx, None);
    assert_eq!(named(b.cx, "Part").role(), Some(Role::ColumnHeader));
    assert_eq!(named(b.cx, "20 kg").role(), Some(Role::Cell));
    let rib = named(b.cx, "rib");
    assert_eq!(rib.role(), Some(Role::Cell));

    // a press on a found cell picks its row
    let at = rib.bounds().center();
    click(b.cx, at);
    assert_eq!(b.picked.borrow().last().copied().flatten(), Some(2));
}

#[gpui::test]
fn a_row_click_reports_the_row_in_the_apps_order(cx: &mut TestAppContext) {
    let mut b = parts(cx, None);
    assert_eq!(b.click_row(0), Some(0));
    assert_eq!(b.click_row(2), Some(2));
    assert_eq!(b.picked.borrow().len(), 2, "one report for each click");
}

#[gpui::test]
fn a_header_click_sorts_up_then_down_then_not_at_all(cx: &mut TestAppContext) {
    let mut b = parts(cx, None);

    // by mass, going up: 10, 20, 30
    b.click_head(1);
    assert_eq!(b.click_row(0), Some(1));
    assert_eq!(b.click_row(1), Some(2));
    assert_eq!(b.click_row(2), Some(0));

    // again: going down
    b.click_head(1);
    assert_eq!(b.click_row(0), Some(0));
    assert_eq!(b.click_row(2), Some(1));

    // a third time: the app's order
    b.click_head(1);
    assert_eq!(b.click_row(0), Some(0));
    assert_eq!(b.click_row(1), Some(1));
}

#[gpui::test]
fn text_columns_sort_without_regard_to_case(cx: &mut TestAppContext) {
    let mut b = parts(cx, None);
    // rib, spar, Tip
    b.click_head(0);
    assert_eq!(b.click_row(0), Some(2));
    assert_eq!(b.click_row(1), Some(0));
    assert_eq!(b.click_row(2), Some(1));
}

#[gpui::test]
fn sorting_by_another_column_starts_going_up(cx: &mut TestAppContext) {
    let mut b = parts(cx, None);
    b.click_head(1);
    b.click_head(1);
    b.click_head(0);
    assert_eq!(b.click_row(0), Some(2), "rib first: going up by name");
}

#[gpui::test]
fn the_arrow_keys_move_the_selection(cx: &mut TestAppContext) {
    let mut b = parts(cx, None);
    assert_eq!(b.click_row(0), Some(0));
    b.cx.simulate_keystrokes("down");
    redraw(b.cx);
    assert_eq!(b.picked.borrow().last().copied().flatten(), Some(1));
    b.cx.simulate_keystrokes("end");
    redraw(b.cx);
    assert_eq!(b.picked.borrow().last().copied().flatten(), Some(2));
}

#[gpui::test]
fn the_selection_stays_on_its_row_through_a_sort(cx: &mut TestAppContext) {
    // the app has row 1 selected: the 10 kg tip
    let mut b = parts(cx, Some(Some(1)));
    b.click_head(1);
    b.click_head(1);
    assert!(
        b.picked.borrow().is_empty(),
        "sorting is not a new selection"
    );
    // going down by mass the tip is last and the 20 kg rib is above it.
    // Had the highlight stayed at the tip's old place, one step up would
    // reach the spar.
    b.cx.simulate_keystrokes("up");
    redraw(b.cx);
    assert_eq!(b.picked.borrow().as_slice(), [Some(2)]);
}

/// A tree rebuilt from scratch on every draw, the way an app builds it
/// from its model.
struct Scene {
    picked: Rc<RefCell<Vec<SharedString>>>,
    toggled: Rc<RefCell<Vec<(SharedString, bool)>>>,
    selected: Option<Option<&'static str>>,
}

fn scene_items() -> Vec<TreeItem> {
    vec![
        TreeItem::new("rig", "Rig")
            .child(TreeItem::new("rig/arm", "Arm").child(TreeItem::new("rig/arm/tip", "Tip")))
            .child(TreeItem::new("rig/base", "Base")),
        TreeItem::new("lights", "Lights"),
    ]
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (picked, toggled) = (self.picked.clone(), self.toggled.clone());
        let tree = Tree::new("scene", scene_items())
            .on_select(move |id, _, _| picked.borrow_mut().push(id))
            .on_toggle(move |id, open, _, _| toggled.borrow_mut().push((id, open)))
            .height(200.0);
        let tree = match self.selected {
            Some(id) => tree.selected(id),
            None => tree,
        };
        div()
            .size_full()
            .p(px(20.0))
            .child(div().w(px(300.0)).child(tree))
    }
}

struct TreeBench<'a> {
    cx: &'a mut VisualTestContext,
    view: Entity<Scene>,
    picked: Rc<RefCell<Vec<SharedString>>>,
    toggled: Rc<RefCell<Vec<(SharedString, bool)>>>,
}

fn scene<'a>(cx: &'a mut TestAppContext, selected: Option<Option<&'static str>>) -> TreeBench<'a> {
    start(cx);
    let picked = Rc::new(RefCell::new(Vec::new()));
    let toggled = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view({
        let (picked, toggled) = (picked.clone(), toggled.clone());
        move |_, _| Scene {
            picked,
            toggled,
            selected,
        }
    });
    redraw(cx);
    TreeBench {
        cx,
        view,
        picked,
        toggled,
    }
}

impl TreeBench<'_> {
    /// Clicks the row drawn at `place`, counted from 0, and gives the id
    /// last reported as selected.
    fn click_row(&mut self, place: usize) -> Option<String> {
        let tree = bounds(self.cx, TREE);
        let at = point(
            tree.left() + px(80.0),
            tree.top() + px(ROW_HEIGHT * (place as f32 + 0.5)),
        );
        click(self.cx, at);
        self.picked.borrow().last().map(|id| id.to_string())
    }
}

#[gpui::test]
fn the_rows_are_found_by_their_names_with_their_state(cx: &mut TestAppContext) {
    let b = scene(cx, None);
    let rig = named(b.cx, "Rig");
    assert_eq!(rig.role(), Some(Role::TreeItem));
    assert_eq!((rig.expanded(), rig.selected()), (Some(false), Some(false)));

    // a press on a found row is a press on the row
    let at = rig.bounds().center();
    click(b.cx, at);
    redraw(b.cx);
    let rig = named(b.cx, "Rig");
    assert_eq!((rig.expanded(), rig.selected()), (Some(true), Some(true)));
    assert_eq!(named(b.cx, "Arm").role(), Some(Role::TreeItem));
}

#[gpui::test]
fn a_click_on_a_branch_opens_it_and_selects_it(cx: &mut TestAppContext) {
    let mut b = scene(cx, None);
    // closed: Rig, Lights
    assert_eq!(b.click_row(1).as_deref(), Some("lights"));
    assert_eq!(b.click_row(0).as_deref(), Some("rig"));
    assert_eq!(b.toggled.borrow().as_slice(), [("rig".into(), true)]);
    // open: Rig, Arm, Base, Lights
    assert_eq!(b.click_row(2).as_deref(), Some("rig/base"));
    assert_eq!(b.click_row(3).as_deref(), Some("lights"));
}

#[gpui::test]
fn open_branches_outlive_a_rebuild_of_the_items(cx: &mut TestAppContext) {
    let mut b = scene(cx, None);
    b.click_row(0);
    b.click_row(1);
    // Rig and Arm are open: Rig, Arm, Tip, Base, Lights. Every draw has
    // handed the tree fresh items since.
    b.view.update(b.cx, |_, cx| cx.notify());
    redraw(b.cx);
    assert_eq!(b.click_row(2).as_deref(), Some("rig/arm/tip"));
    assert_eq!(b.click_row(4).as_deref(), Some("lights"));
}

#[gpui::test]
fn the_arrow_keys_walk_and_open_the_tree(cx: &mut TestAppContext) {
    let mut b = scene(cx, None);
    assert_eq!(b.click_row(1).as_deref(), Some("lights"));
    b.cx.simulate_keystrokes("up");
    redraw(b.cx);
    assert_eq!(b.picked.borrow().last().unwrap().as_ref(), "rig");
    b.cx.simulate_keystrokes("right down");
    redraw(b.cx);
    assert_eq!(b.picked.borrow().last().unwrap().as_ref(), "rig/arm");
}

#[gpui::test]
fn a_selection_from_the_app_opens_the_branches_above_it(cx: &mut TestAppContext) {
    let mut b = scene(cx, Some(Some("rig/arm/tip")));
    let opened: Vec<String> = b
        .toggled
        .borrow()
        .iter()
        .filter(|(_, open)| *open)
        .map(|(id, _)| id.to_string())
        .collect();
    assert!(opened.contains(&"rig".to_string()), "{opened:?}");
    assert!(opened.contains(&"rig/arm".to_string()), "{opened:?}");
    assert!(
        b.picked.borrow().is_empty(),
        "the app's own choice is not reported back to it"
    );
    // Rig, Arm, Tip, Base, Lights
    assert_eq!(b.click_row(3).as_deref(), Some("rig/base"));
}

/// A checkbox the test owns and a folding group around a progress row.
struct Panel {
    on: bool,
    changes: Rc<RefCell<Vec<bool>>>,
    folds: Rc<RefCell<Vec<bool>>>,
}

const CHECK: &str = "check-row";

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (changes, folds) = (self.changes.clone(), self.folds.clone());
        let view = cx.entity();
        div()
            .size_full()
            .p(px(20.0))
            .child(
                div()
                    .w(px(260.0))
                    .debug_selector(|| CHECK.into())
                    .child(checkbox_row(
                        "damping",
                        "Damping",
                        self.on,
                        move |on, _, cx| {
                            changes.borrow_mut().push(on);
                            view.update(cx, |panel, cx| {
                                panel.on = on;
                                cx.notify();
                            });
                        },
                        cx,
                    )),
            )
            .child(
                div().w(px(260.0)).child(
                    Collapsing::new("run", "Run")
                        .on_toggle(move |open, _, _| folds.borrow_mut().push(open))
                        .child(progress_row("solve", "Solving", 0.4)),
                ),
            )
    }
}

/// What a test heard: each value a control reported, in order.
type Heard = Rc<RefCell<Vec<bool>>>;

fn panel(cx: &mut TestAppContext) -> (&mut VisualTestContext, Heard, Heard) {
    start(cx);
    let changes = Rc::new(RefCell::new(Vec::new()));
    let folds = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let (changes, folds) = (changes.clone(), folds.clone());
        move |_, _| Panel {
            on: false,
            changes,
            folds,
        }
    });
    redraw(cx);
    (cx, changes, folds)
}

#[gpui::test]
fn a_click_on_the_checkbox_or_its_label_changes_it(cx: &mut TestAppContext) {
    let (cx, changes, _) = panel(cx);
    let row = bounds(cx, CHECK);
    // the box sits at the row's left end
    click(cx, point(row.left() + px(8.0), row.center().y));
    assert_eq!(changes.borrow().as_slice(), [true]);
    // the label, a little further right
    click(cx, point(row.left() + px(50.0), row.center().y));
    assert_eq!(changes.borrow().as_slice(), [true, false]);
}

#[gpui::test]
fn a_click_on_the_heading_folds_the_group_away_and_back(cx: &mut TestAppContext) {
    let (cx, _, folds) = panel(cx);
    assert!(cx.debug_bounds(COLLAPSING_BODY).is_some(), "starts open");
    let open_height = bounds(cx, COLLAPSING_BODY).size.height;
    // the rows slide shut over the fold time, and are gone after it
    let wait = |cx: &mut VisualTestContext, part: f32| {
        cx.executor()
            .advance_clock(Duration::from_secs_f32(motion::FOLD_S * part));
        redraw(cx);
    };
    let head = bounds(cx, COLLAPSING_HEAD).center();
    click(cx, head);
    wait(cx, 0.5);
    assert!(cx.debug_bounds(COLLAPSING_BODY).is_some(), "on its way");
    wait(cx, 0.6);
    assert!(cx.debug_bounds(COLLAPSING_BODY).is_none());
    click(cx, head);
    wait(cx, 1.1);
    assert_eq!(bounds(cx, COLLAPSING_BODY).size.height, open_height);
    assert_eq!(folds.borrow().as_slice(), [false, true]);
}
