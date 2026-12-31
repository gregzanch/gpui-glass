//! A tree of named items in the glass look: a scene graph, a file list,
//! the parts of a model.
//!
//! The app describes the tree as [`TreeItem`]s, each with an id, a label
//! and children, and hands them over on every draw. The tree remembers
//! which branches are open and which row is selected by id, so the app
//! can rebuild the items from its model whenever it likes.
//!
//! ```no_run
//! use gpui_glass::tree::{Tree, TreeItem};
//!
//! Tree::new(
//!     "scene",
//!     vec![TreeItem::new("rig", "Rig")
//!         .expanded(true)
//!         .child(TreeItem::new("rig/arm", "Arm"))
//!         .child(TreeItem::new("rig/base", "Base"))],
//! )
//! .on_select(|id, _, _| println!("picked {id}"))
//! .height(220.0);
//! ```
//!
//! # What the user can do
//!
//! - Click a row to select it; a click on a branch also opens or closes
//!   it.
//! - With the tree focused, Up and Down move the selection, Right opens
//!   a branch and Left closes it, Enter does what a click does.
//!
//! # What it is built on
//!
//! The flattening, the virtual list and the keys are gpui-kit's
//! [`TreeState`]; this module draws the rows and keeps the state under
//! the tree's id. [`Tree::with_state`] takes a [`TreeState`] the app
//! made itself, for an app that wants to scroll to an item or read the
//! selection outside a draw.

use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use gpui_kit::base::Tree as BaseTree;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{Icon, IconName, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub use gpui_kit::component::tree::{TreeEntry, TreeEvent, TreeItem, TreeState};

use crate::corners::{Skin, Skinned};
use crate::theme::{self, fade, pal, pt};

/// Test selector of the tree's outer element.
pub const TREE: &str = "glass-tree";
/// Height of one row, in points.
pub const ROW_HEIGHT: f32 = 26.0;
/// How far each level sits in from its parent.
pub const INDENT: f32 = 14.0;

type OnSelect = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
type OnToggle = Rc<dyn Fn(SharedString, bool, &mut Window, &mut App)>;
type IconOf = Rc<dyn Fn(&TreeEntry) -> Option<Icon>>;
type DetailOf = Rc<dyn Fn(&TreeEntry) -> Option<SharedString>>;
type TrailingOf = Rc<dyn Fn(&TreeEntry, &mut Window, &mut App) -> Option<AnyElement>>;

/// What the app wants to hear about, refreshed on every draw.
#[derive(Default)]
struct Hooks {
    on_select: Option<OnSelect>,
    on_toggle: Option<OnToggle>,
}

/// Holds the tree's state and passes its changes on.
struct Keeper {
    state: Entity<TreeState>,
    /// The items last handed over, whose open marks the state shares.
    items: Vec<TreeItem>,
    /// A digest of those items' ids, labels and nesting.
    shape: u64,
    /// The selected id as last reported.
    shown: Option<SharedString>,
    hooks: Rc<RefCell<Hooks>>,
    _watch: [Subscription; 2],
}

impl Keeper {
    fn new(state: Entity<TreeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hooks: Rc<RefCell<Hooks>> = Rc::default();
        let picked = cx.observe_in(&state, window, |this, state, window, cx| {
            let item = state.read(cx).selected_item().cloned();
            let id = item.as_ref().map(|item| item.id.clone());
            if id == this.shown {
                return;
            }
            this.shown = id;
            let on_select = this.hooks.borrow().on_select.clone();
            if let (Some(item), Some(on_select)) = (item, on_select) {
                on_select(item.id, window, cx);
            }
        });
        let toggled = cx.subscribe_in(&state, window, |this, _, event, window, cx| {
            let on_toggle = this.hooks.borrow().on_toggle.clone();
            if let Some(on_toggle) = on_toggle {
                match event {
                    TreeEvent::Expanded(id) => on_toggle(id.clone(), true, window, cx),
                    TreeEvent::Collapsed(id) => on_toggle(id.clone(), false, window, cx),
                }
            }
        });
        Keeper {
            state,
            items: Vec::new(),
            shape: 0,
            shown: None,
            hooks,
            _watch: [picked, toggled],
        }
    }
}

/// A digest of the items' ids, labels, nesting and disabled marks: what
/// has to change for the tree to be rebuilt.
fn shape(items: &[TreeItem]) -> u64 {
    fn walk(items: &[TreeItem], depth: usize, hasher: &mut impl Hasher) {
        for item in items {
            depth.hash(hasher);
            item.id.hash(hasher);
            item.label.hash(hasher);
            item.is_disabled().hash(hasher);
            walk(&item.children, depth + 1, hasher);
        }
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    walk(items, 0, &mut hasher);
    hasher.finish()
}

/// The ids of every open branch, hidden ones included.
fn open_ids(items: &[TreeItem], into: &mut HashSet<SharedString>) {
    for item in items {
        if item.is_folder() && item.is_expanded() {
            into.insert(item.id.clone());
        }
        open_ids(&item.children, into);
    }
}

/// Every id in the tree.
fn all_ids(items: &[TreeItem], into: &mut HashSet<SharedString>) {
    for item in items {
        into.insert(item.id.clone());
        all_ids(&item.children, into);
    }
}

/// Opens and closes the branches of `items` the way `open` says, for
/// the ids in `known`; a branch new to the tree keeps what the app gave
/// it.
fn carry_open(items: &[TreeItem], open: &HashSet<SharedString>, known: &HashSet<SharedString>) {
    for item in items {
        if item.is_folder() && known.contains(&item.id) {
            // the mark is shared by every clone of the item
            let _ = item.clone().expanded(open.contains(&item.id));
        }
        carry_open(&item.children, open, known);
    }
}

/// The item with this id, wherever it sits.
pub fn find<'a>(items: &'a [TreeItem], id: &str) -> Option<&'a TreeItem> {
    items.iter().find_map(|item| {
        if item.id.as_ref() == id {
            Some(item)
        } else {
            find(&item.children, id)
        }
    })
}

enum Source {
    Items(Vec<TreeItem>),
    State(Entity<TreeState>),
}

/// Named items in branches that open and close, kept by id. See the
/// [module docs](self).
#[derive(IntoElement)]
pub struct Tree {
    id: ElementId,
    source: Source,
    selected: Option<Option<SharedString>>,
    hooks: Hooks,
    icon: Option<IconOf>,
    detail: Option<DetailOf>,
    trailing: Option<TrailingOf>,
    height: Option<f32>,
}

impl Tree {
    /// A tree of `items`, with its open branches and selection kept
    /// under `id`. Hand the items over fresh on every draw: a branch the
    /// user opened stays open as long as its id stays the same.
    pub fn new(id: impl Into<ElementId>, items: impl Into<Vec<TreeItem>>) -> Self {
        Tree {
            id: id.into(),
            source: Source::Items(items.into()),
            selected: None,
            hooks: Hooks::default(),
            icon: None,
            detail: None,
            trailing: None,
            height: Some(200.0),
        }
    }

    /// A tree over a state the app made with [`tree_state`] and keeps
    /// itself.
    pub fn with_state(id: impl Into<ElementId>, state: &Entity<TreeState>) -> Self {
        Tree {
            source: Source::State(state.clone()),
            ..Tree::new(id, Vec::new())
        }
    }

    /// The selected item's id. Passing this makes the selection the
    /// app's: the tree shows what it is told and reports clicks through
    /// [`Tree::on_select`]. An item inside a closed branch is brought
    /// into view by opening the branches above it.
    pub fn selected(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.selected = Some(id.map(Into::into));
        self
    }

    /// Called with the id of the item the user selected, by click or by
    /// key.
    pub fn on_select(
        mut self,
        on_select: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.hooks.on_select = Some(Rc::new(on_select));
        self
    }

    /// Called with a branch's id and whether it is now open.
    pub fn on_toggle(
        mut self,
        on_toggle: impl Fn(SharedString, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.hooks.on_toggle = Some(Rc::new(on_toggle));
        self
    }

    /// An icon before a row's label, chosen from the row.
    pub fn icon(mut self, icon: impl Fn(&TreeEntry) -> Option<Icon> + 'static) -> Self {
        self.icon = Some(Rc::new(icon));
        self
    }

    /// Quiet text at the right end of a row: a count, a value, a kind.
    pub fn detail(mut self, detail: impl Fn(&TreeEntry) -> Option<SharedString> + 'static) -> Self {
        self.detail = Some(Rc::new(detail));
        self
    }

    /// An element at the right end of a row, such as a visibility
    /// button. A click on it also reaches the row unless its handler
    /// calls `cx.stop_propagation()`.
    pub fn trailing(
        mut self,
        trailing: impl Fn(&TreeEntry, &mut Window, &mut App) -> Option<AnyElement> + 'static,
    ) -> Self {
        self.trailing = Some(Rc::new(trailing));
        self
    }

    /// The height in points. 200 unless told.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height.max(ROW_HEIGHT));
        self
    }

    /// Takes all the height its parent gives it.
    pub fn fill(mut self) -> Self {
        self.height = None;
        self
    }
}

/// A tree state for [`Tree::with_state`].
pub fn tree_state(items: impl Into<Vec<TreeItem>>, cx: &mut App) -> Entity<TreeState> {
    let items = items.into();
    cx.new(|cx| TreeState::new(cx).items(items))
}

impl RenderOnce for Tree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let given = match &self.source {
            Source::State(state) => Some(state.clone()),
            Source::Items(_) => None,
        };
        let keeper = window.use_keyed_state(self.id.clone(), cx, move |window, cx| {
            let state = given.unwrap_or_else(|| cx.new(|cx| TreeState::new(cx)));
            Keeper::new(state, window, cx)
        });
        let state = keeper.read(cx).state.clone();
        *keeper.read(cx).hooks.borrow_mut() = self.hooks;

        if let Source::Items(items) = self.source {
            let now = shape(&items);
            if keeper.read(cx).shape != now || keeper.read(cx).items.is_empty() != items.is_empty()
            {
                let (old, shown) = {
                    let keeper = keeper.read(cx);
                    (keeper.items.clone(), keeper.shown.clone())
                };
                let (mut open, mut known) = (HashSet::new(), HashSet::new());
                open_ids(&old, &mut open);
                all_ids(&old, &mut known);
                carry_open(&items, &open, &known);
                let still = shown.as_ref().and_then(|id| find(&items, id)).cloned();
                state.update(cx, |state, cx| {
                    state.set_items(items.clone(), cx);
                    state.set_selected_item(still.as_ref(), cx);
                });
                keeper.update(cx, |keeper, _| {
                    keeper.items = items;
                    keeper.shape = now;
                    // a selected item that left the tree is no longer shown
                    keeper.shown = still.map(|item| item.id);
                });
            }
        }

        if let Some(wanted) = self.selected {
            let current = state.read(cx).selected_item().map(|item| item.id.clone());
            if current != wanted {
                let item = wanted
                    .as_ref()
                    .and_then(|id| find(&keeper.read(cx).items, id).cloned())
                    .or_else(|| {
                        // an app-owned state: only rows in view can be found
                        let state = state.read(cx);
                        let ix = state.index_of(wanted.as_ref()?)?;
                        state.entry(ix).map(|entry| entry.item().clone())
                    });
                let shown = item.as_ref().map(|item| item.id.clone());
                keeper.update(cx, |keeper, _| keeper.shown = shown);
                state.update(cx, |state, cx| state.set_selected_item(item.as_ref(), cx));
            }
        }

        let scroll = state.read(cx).scroll_handle().clone();
        let (icon_of, detail_of, trailing_of) = (self.icon, self.detail, self.trailing);
        let list = BaseTree::new(&state)
            .item(move |ix, entry, row, window, cx| {
                let p = pal(cx);
                let item = entry.item();
                let off = entry.is_disabled();
                let lead = if entry.is_folder() {
                    Icon::new(if entry.is_expanded() {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .xsmall()
                    .text_color(p.muted)
                    .into_any_element()
                } else {
                    div().into_any_element()
                };
                div()
                    .id(("row", ix))
                    // a row is as tall as a number chip: `ROW_HEIGHT` when
                    // comfortable, less when compact, and it grows with the scale
                    .h(theme::sizes(cx).field_h)
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(theme::sizes(cx).space_s)
                    .pl(theme::scaled(6.0 + INDENT * entry.depth() as f32, cx))
                    .pr(theme::sizes(cx).space_m)
                    .skin(
                        Skin::new(theme::sizes(cx).r_control)
                            .when(row.is_selected(), |s| s.fill(fade(theme::accent(cx), 0.22)))
                            .when(row.is_right_clicked() && !row.is_selected(), |s| {
                                s.fill(p.chip)
                            })
                            .when(!row.is_selected() && !off, |s| s.hover(p.chip)),
                        cx,
                    )
                    .text_size(pt(theme::TEXT_BODY, cx))
                    .text_color(if off { p.faint } else { p.ink })
                    .when(!row.is_selected() && !off, |d| d.cursor_pointer())
                    .child(
                        div()
                            .w(theme::scaled(12.0, cx))
                            .flex_none()
                            .flex()
                            .justify_center()
                            .child(lead),
                    )
                    .when_some(icon_of.as_ref().and_then(|f| f(entry)), |d, icon| {
                        d.child(icon.small().text_color(if off { p.faint } else { p.icon }))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(item.label.clone()),
                    )
                    .when_some(detail_of.as_ref().and_then(|f| f(entry)), |d, text| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(pt(theme::TEXT_SMALL, cx))
                                .font_family(theme::FONT_MONO)
                                .text_color(p.muted)
                                .child(text),
                        )
                    })
                    .when_some(
                        trailing_of.as_ref().and_then(|f| f(entry, window, cx)),
                        |d, element| d.child(div().flex_none().child(element)),
                    )
                    .into_any_element()
            })
            .list_style(StyleRefinement::default().flex_grow_1().size_full())
            .relative()
            .size_full();

        div()
            .id(self.id)
            .debug_selector(|| TREE.into())
            .w_full()
            .map(|d| match self.height {
                Some(height) => d.h(px(height)).flex_none(),
                None => d.h_full().min_h(px(ROW_HEIGHT * 2.0)),
            })
            .child(list)
            .vertical_scrollbar(&scroll)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    fn sample() -> Vec<TreeItem> {
        vec![
            TreeItem::new("rig", "Rig")
                .child(TreeItem::new("rig/arm", "Arm").child(TreeItem::new("rig/arm/tip", "Tip")))
                .child(TreeItem::new("rig/base", "Base")),
            TreeItem::new("lights", "Lights"),
        ]
    }

    #[test]
    fn the_shape_changes_with_ids_labels_and_nesting_only() {
        let a = shape(&sample());
        assert_eq!(a, shape(&sample()), "the same tree gives the same digest");

        let opened = sample();
        let _ = opened[0].clone().expanded(true);
        assert_eq!(a, shape(&opened), "opening a branch is not a new shape");

        let mut renamed = sample();
        renamed[1] = TreeItem::new("lights", "Lamps");
        assert_ne!(a, shape(&renamed));

        let mut moved = sample();
        let lights = moved.pop().unwrap();
        moved[0] = moved[0].clone().child(lights);
        assert_ne!(a, shape(&moved), "the same rows nested differently");
    }

    #[test]
    fn open_branches_are_carried_to_fresh_items_by_id() {
        let old = sample();
        let _ = old[0].clone().expanded(true);
        let _ = old[0].children[0].clone().expanded(true);
        let (mut open, mut known) = (HashSet::new(), HashSet::new());
        open_ids(&old, &mut open);
        all_ids(&old, &mut known);
        assert_eq!(open.len(), 2);

        // a rebuilt tree with one new branch that the app wants open
        let mut fresh = sample();
        fresh.push(
            TreeItem::new("cams", "Cameras")
                .expanded(true)
                .child(TreeItem::new("cams/a", "A")),
        );
        carry_open(&fresh, &open, &known);
        assert!(fresh[0].is_expanded());
        assert!(fresh[0].children[0].is_expanded());
        assert!(
            fresh[2].is_expanded(),
            "a new branch keeps the app's choice"
        );

        // a branch the user closed stays closed even if the app says open
        let closed = sample();
        let (mut open, mut known) = (HashSet::new(), HashSet::new());
        open_ids(&closed, &mut open);
        all_ids(&closed, &mut known);
        let fresh = sample();
        let _ = fresh[0].clone().expanded(true);
        carry_open(&fresh, &open, &known);
        assert!(!fresh[0].is_expanded());
    }

    #[test]
    fn an_item_is_found_at_any_depth() {
        let items = sample();
        assert_eq!(find(&items, "rig/arm/tip").unwrap().label.as_ref(), "Tip");
        assert_eq!(find(&items, "lights").unwrap().label.as_ref(), "Lights");
        assert!(find(&items, "nowhere").is_none());
    }
}
