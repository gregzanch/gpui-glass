//! A slim menu bar along the top of the window for the platforms that
//! have none of their own, drawn to work like the one a Mac has.
//!
//! The menus are gpui's own: [`GlassApp::menus`](crate::app::GlassApp::menus)
//! or `cx.set_menus(..)`, said once for every platform. On macOS the
//! system draws them at the top of the screen and [`MenuBar`] draws
//! nothing; everywhere else [`MenuBar`] draws them in the window.
//!
//! ```no_run
//! use gpui_glass::prelude::*;
//!
//! actions!(notes, [Save, Quit]);
//!
//! struct Main;
//!
//! impl Render for Main {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         app::root(cx)
//!             .child(MenuBar::new("menus"))
//!             .child(
//!                 Layout::row("app")
//!                     .below_menu_bar()
//!                     .child(Section::new("notes").title("Notes")),
//!             )
//!     }
//! }
//!
//! fn main() {
//!     GlassApp::new("Notes")
//!         .setup(|cx| {
//!             cx.bind_keys([KeyBinding::new("ctrl-s", Save, None)]);
//!             cx.on_action(|_: &Save, _| { /* ... */ });
//!             cx.on_action(|_: &Quit, cx| cx.quit());
//!         })
//!         .menus([
//!             Menu::new("Notes").items([MenuItem::action("Quit Notes", Quit)]),
//!             Menu::new("File").items([MenuItem::action("Save", Save)]),
//!         ])
//!         .run(|_, _| Main);
//! }
//! ```
//!
//! # What it does
//!
//! - An item shows the shortcut its action is bound to, written as the
//!   platform writes it ("Ctrl+S", "⌘S"). There is nothing to say twice:
//!   it is read from the app's key bindings each time a menu opens
//!   ([`shortcut_text`]).
//! - An item whose action nothing would answer is dimmed, as on a Mac. An
//!   action is looked for from where the keyboard was when the menu
//!   opened, so Copy is there for a text box and dimmed without one.
//!   Choosing an item sends the action to that same place.
//! - Submenus, separators, `checked` and `disabled` come from gpui's
//!   [`MenuItem`]. To change one, set the menus again. The system's own
//!   submenus (`MenuItem::os_submenu`, a Mac's Services) are left out.
//! - A press opens a menu. With one open, the pointer moves between them.
//!   Press, drag to an item and let go chooses it, as does a click.
//! - F10 opens the first menu, unless something in the app answers the key
//!   itself. The arrow keys move, Enter chooses and Escape closes.
//! - The first menu is the app's own, with its name in a heavier face.
//!
//! # Room for it
//!
//! The bar is the first thing in the window's flow and [`height`] points
//! tall, which is 0 where the system draws the menus.
//! [`Layout::below_menu_bar`](crate::app_layout::Layout::below_menu_bar)
//! leaves that room. For floating panels, add [`height`] to the top of
//! their [`Insets`](crate::layout::Insets); what an app places by hand
//! starts that much lower too. The height follows the interface scale
//! and the density.
//!
//! To see the bar while working on a Mac, call [`show_on_macos`].

use std::rc::Rc;

use gpui_kit::base::actions::{SelectLeft, SelectRight};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::corners::{Skin, Skinned};
use super::debug::{Mark, Marked};
use super::focus::DISABLED_OPACITY;
use super::glass;
use super::theme::{self, pal, pt, Density};
use super::window_frame;

/// The key that opens the first menu when nothing else answers it, as on
/// Windows and in GTK and Qt apps.
pub const MENU_KEY: &str = "f10";

/// Height of the bar in design points, comfortable and compact.
const BAR_H: [f32; 2] = [24.0, 22.0];

/// The narrowest a menu is drawn, in design points.
const MENU_MIN_W: f32 = 180.0;

/// Between an item's name and its shortcut, at least, in design points.
const SHORTCUT_GAP: f32 = 28.0;

/// Corner radius of a menu: gpui-component's, which draws it.
const MENU_RADIUS: f32 = 10.0;

/// The room kept between a menu and the window's edges, in points.
const MENU_MARGIN: f32 = 8.0;

// gpui-component sizes a menu in rems: its text is 0.875 of one, a row
// 1.625, the gap between rows 0.125, the padding around the list 0.25 and
// beside a row's content 0.5, and a check mark's column 1.25 more.
const TEXT_REMS: f32 = 0.875;
const ROW_REMS: f32 = 1.625 + 0.125;
const LIST_PAD_REMS: f32 = 0.5;
const ROW_PAD_REMS: f32 = 0.5;
const CHECK_REMS: f32 = 1.25;
/// A separator's height with the gaps around it.
const SEPARATOR_REMS: f32 = 0.5;

/// Whether the bar is drawn on macOS as well; see [`show_on_macos`].
struct ShownOnMac(bool);

impl Global for ShownOnMac {}

/// Draw the bar on macOS too, under the system's own: to see how the app
/// looks on the other platforms while working on a Mac. Elsewhere it
/// changes nothing.
pub fn show_on_macos(cx: &mut App, shown: bool) {
    cx.set_global(ShownOnMac(shown));
    cx.refresh_windows();
}

/// Whether [`MenuBar`] draws a bar here: on every platform but macOS,
/// whose system draws the app's menus ([`show_on_macos`] overrides that).
pub fn drawn(cx: &App) -> bool {
    !cfg!(target_os = "macos") || cx.try_global::<ShownOnMac>().is_some_and(|shown| shown.0)
}

/// The room the bar takes at the top of the window, in points, at the live
/// scale and density: 0 where the system draws the menus.
pub fn height(cx: &App) -> f32 {
    if !drawn(cx) {
        return 0.0;
    }
    let tokens = theme::tokens(cx);
    let [comfortable, compact] = BAR_H;
    f32::from(tokens.scaled(match tokens.density() {
        Density::Comfortable => comfortable,
        Density::Compact => compact,
    }))
}

/// A key binding as this platform writes it: "Ctrl+Shift+S", or "⇧⌘S" on a
/// Mac. The strokes of a sequence are set apart by a space ("Ctrl+K Ctrl+T").
///
/// ```
/// use gpui_glass::menu_bar::shortcut_text;
/// use gpui_kit::{actions, KeyBinding};
///
/// actions!(notes, [Save]);
///
/// let text = shortcut_text(&KeyBinding::new("ctrl-shift-s", Save, None));
/// # #[cfg(not(target_os = "macos"))]
/// assert_eq!(text, "Ctrl+Shift+S");
/// # #[cfg(target_os = "macos")]
/// # assert_eq!(text, "⌃⇧S");
/// ```
pub fn shortcut_text(binding: &KeyBinding) -> String {
    let strokes: Vec<String> = binding
        .keystrokes()
        .iter()
        .map(|stroke| {
            Kbd::format(&Keystroke {
                modifiers: *stroke.modifiers(),
                key: stroke.key().into(),
                key_char: None,
            })
        })
        .collect();
    strokes.join(" ")
}

/// The shortcut to show for `action` when it is sent to `target`: a
/// binding that works there, or else any the app made for it.
fn shortcut_for(
    action: &dyn Action,
    target: Option<&FocusHandle>,
    window: &Window,
    cx: &App,
) -> Option<String> {
    let there = target.map_or_else(Vec::new, |at| window.bindings_for_action_in(action, at));
    if !there.is_empty() {
        return best_known(there.iter()).map(shortcut_text);
    }
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let made: Vec<&KeyBinding> = keymap.bindings_for_action(action).collect();
    best_known(made.into_iter()).map(shortcut_text)
}

/// The one of an action's bindings that people know it by: the first made
/// that holds Ctrl (Cmd on a Mac), or else the first. A text box cuts with
/// Shift+Delete too, and its menu item says Ctrl+X.
fn best_known<'a>(
    mut bindings: impl Iterator<Item = &'a KeyBinding> + Clone,
) -> Option<&'a KeyBinding> {
    let holds_command = |binding: &&KeyBinding| {
        binding.keystrokes().first().is_some_and(|stroke| {
            let held = stroke.modifiers();
            if cfg!(target_os = "macos") {
                held.platform
            } else {
                held.control
            }
        })
    };
    bindings
        .clone()
        .find(holds_command)
        .or_else(|| bindings.next())
}

/// The menu bar. Add it to the root view before the content that sits
/// below it (and after a scene that fills the window, which then shows
/// through the glass). See the [module](self) for an example.
#[derive(IntoElement)]
pub struct MenuBar {
    id: ElementId,
}

impl MenuBar {
    /// A bar of the app's menus, those last given to
    /// [`GlassApp::menus`](crate::app::GlassApp::menus) or
    /// `cx.set_menus(..)`. A window needs one bar; `id` names the state it
    /// keeps (which menu is open).
    pub fn new(id: impl Into<ElementId>) -> Self {
        MenuBar { id: id.into() }
    }

    /// The debug selector of the menu named `name` on the bar, for tests.
    pub fn selector(name: &str) -> String {
        format!("menu:{name}")
    }

    /// The debug selector of the item named `name` in an open menu.
    pub fn item_selector(name: &str) -> String {
        format!("menu-item:{name}")
    }

    /// The debug selector of `shortcut` as shown beside the item `name`.
    pub fn shortcut_selector(name: &str, shortcut: &str) -> String {
        format!("menu-shortcut:{name}:{shortcut}")
    }
}

/// The open menu.
struct Open {
    index: usize,
    menu: Entity<PopupMenu>,
    focus: FocusHandle,
    _dismissed: Subscription,
}

/// What a bar keeps from frame to frame.
struct Bar {
    open: Option<Open>,
    /// Where the keyboard was when the first menu opened, to give it back.
    before: Option<FocusHandle>,
    /// The bar's own place in the window: where actions go when nothing
    /// had the keyboard, or what had it does not answer (or is gone), so
    /// the views around the bar still hear them.
    own: FocusHandle,
    /// The press that opened the menu is still held: letting go over an
    /// item chooses it.
    held: bool,
    /// Keeps the open menu's title in view when the bar is too narrow.
    scroll: ScrollHandle,
    _subscriptions: [Subscription; 2],
}

impl Bar {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let this = cx.weak_entity();
        let id = window.window_handle().window_id();
        // after every other handler, and only when none took the key: a
        // binding of the app's own for F10 that is answered wins
        let keys = App::observe_keystrokes(cx, move |event, window, cx| {
            let key = &event.keystroke;
            if event.action.is_some()
                || key.modifiers.modified()
                || key.key != MENU_KEY
                || window.window_handle().window_id() != id
            {
                return;
            }
            let _ = this.update(cx, |bar, cx| match bar.open {
                Some(_) => bar.close(window, cx),
                None => bar.step(None, 1, window, cx),
            });
        });
        // a menu does not stay open over another app
        let active = cx.observe_window_activation(window, |bar, window, cx| {
            if !window.is_window_active() {
                bar.close(window, cx);
            }
        });
        Bar {
            open: None,
            before: None,
            own: cx.focus_handle(),
            held: false,
            scroll: ScrollHandle::new(),
            _subscriptions: [keys, active],
        }
    }

    /// Open the menu at `index`, in place of any that is open.
    fn open(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = app_menus(cx).into_iter().nth(index) else {
            return;
        };
        if menu.disabled {
            return;
        }
        if self.open.take().is_none() {
            self.before = window.focused(cx);
        }
        // the menu is built now and not when it is drawn: what it shows of
        // the actions is how they stand as it opens
        let fill = Fill {
            bar: cx.weak_entity(),
            targets: self.before.iter().chain([&self.own]).cloned().collect(),
            room: f32::from(window_frame::content(window, cx).size.height)
                - height(cx)
                - 2.0 * MENU_MARGIN,
            rem: menu_rem(cx),
        };
        let popup = PopupMenu::build(window, cx, |popup, window, cx| {
            fill.menu(popup.accessibility_label(menu.name), menu.items, window, cx)
        });
        let focus = popup.focus_handle(cx);
        focus.focus(window, cx);
        self.open = Some(Open {
            index,
            _dismissed: cx.subscribe_in(&popup, window, |bar, _, _: &DismissEvent, window, cx| {
                bar.close(window, cx)
            }),
            menu: popup,
            focus,
        });
        self.scroll.scroll_to_item(index);
        cx.notify();
    }

    /// Close the open menu and give the keyboard back to where it was,
    /// unless it has moved on by itself (a press on a text box).
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open.take() else {
            return;
        };
        let before = self.before.take();
        if open.focus.contains_focused(window, cx) || window.focused(cx).is_none() {
            match before {
                Some(before) => before.focus(window, cx),
                None => window.blur(cx),
            }
        }
        self.held = false;
        cx.notify();
    }

    /// Open the next menu after `from` in the direction of `by` (1 or -1),
    /// around the end and past the ones that are disabled.
    fn step(
        &mut self,
        from: Option<usize>,
        by: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let off: Vec<bool> = app_menus(cx).iter().map(|menu| menu.disabled).collect();
        if let Some(next) = next_enabled(&off, from, by) {
            self.open(next, window, cx);
        }
    }
}

/// The index after `from` by steps of `by` whose entry in `off` is false,
/// going around the end; from the start when `from` is `None`.
fn next_enabled(off: &[bool], from: Option<usize>, by: isize) -> Option<usize> {
    let count = off.len() as isize;
    let start = from.map_or(-by, |i| i as isize);
    (1..=count)
        .map(|n| (start + n * by).rem_euclid(count) as usize)
        .find(|&i| !off[i])
}

/// The app's menus.
fn app_menus(cx: &App) -> Vec<OwnedMenu> {
    cx.get_menus().unwrap_or_default()
}

/// The rem a menu is drawn with, so its text is the crate's body size.
fn menu_rem(cx: &App) -> f32 {
    f32::from(pt(theme::TEXT_BODY, cx)) / TEXT_REMS
}

/// Fills gpui-component's popup menus from gpui's menu items.
#[derive(Clone)]
struct Fill {
    bar: WeakEntity<Bar>,
    /// Where an action may be sent, the first that answers it: what had
    /// the keyboard, then the bar itself.
    targets: Vec<FocusHandle>,
    /// The height there is for a menu, in points.
    room: f32,
    rem: f32,
}

impl Fill {
    fn menu(
        &self,
        mut popup: PopupMenu,
        items: Vec<OwnedMenuItem>,
        window: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        // a menu too tall for the window scrolls
        let rows: f32 = items
            .iter()
            .map(|item| match item {
                OwnedMenuItem::Separator => SEPARATOR_REMS,
                _ => ROW_REMS,
            })
            .sum();
        popup = popup
            .min_w(theme::scaled(MENU_MIN_W, cx))
            .max_h(px(self.room.max(0.0)))
            .scrollable((rows + LIST_PAD_REMS) * self.rem > self.room);
        let checks = items
            .iter()
            .any(|item| matches!(item, OwnedMenuItem::Action { checked: true, .. }));
        for item in items {
            popup = match item {
                OwnedMenuItem::Separator => popup.separator(),
                // a Mac's own submenus have nothing in them elsewhere
                OwnedMenuItem::SystemMenu(_) => popup,
                OwnedMenuItem::Submenu(menu) => {
                    let off = menu.disabled || menu.items.is_empty();
                    let submenu = PopupMenu::build(window, cx, |popup, window, cx| {
                        self.menu(popup, menu.items, window, cx)
                    });
                    popup.item(PopupMenuItem::submenu(menu.name, submenu).disabled(off))
                }
                OwnedMenuItem::Action {
                    name,
                    action,
                    checked,
                    disabled,
                    ..
                } => {
                    let target = self
                        .targets
                        .iter()
                        .find(|at| window.is_action_available_in(action.as_ref(), at, cx))
                        .cloned();
                    let off = disabled || target.is_none();
                    let row = Row {
                        shortcut: shortcut_for(action.as_ref(), target.as_ref(), window, cx)
                            .map(Into::into),
                        name: name.into(),
                        off,
                        checks,
                        rem: self.rem,
                        bar: self.bar.clone(),
                        choice: Choice {
                            action: action.into(),
                            target,
                        },
                    };
                    let (bar, choice) = (row.bar.clone(), row.choice.clone());
                    popup.item(
                        PopupMenuItem::element({
                            let row = row.clone();
                            move |_, cx| row.draw(cx)
                        })
                        .accessibility_label(row.name)
                        .checked(checked)
                        .disabled(off)
                        .on_click(move |_, window, cx| choose(&bar, &choice, window, cx)),
                    )
                }
            };
        }
        popup
    }
}

/// What choosing an item does.
#[derive(Clone)]
struct Choice {
    action: Rc<dyn Action>,
    /// Where the action goes; `None` when nothing answers it.
    target: Option<FocusHandle>,
}

/// Close the menus and send the action of the item chosen, once the menu
/// it is in has handled its press.
fn choose(bar: &WeakEntity<Bar>, choice: &Choice, window: &mut Window, cx: &mut App) {
    let (bar, choice) = (bar.clone(), choice.clone());
    window.defer(cx, move |window, cx| {
        // the keyboard goes back first: the action may move it
        let _ = bar.update(cx, |bar, cx| bar.close(window, cx));
        if let Some(target) = choice.target {
            target.dispatch_action(choice.action.as_ref(), window, cx);
        }
    });
}

/// One action of an open menu: its name, and its shortcut at the far end.
#[derive(Clone)]
struct Row {
    name: SharedString,
    shortcut: Option<SharedString>,
    off: bool,
    /// The menu has a column of check marks before the names.
    checks: bool,
    rem: f32,
    bar: WeakEntity<Bar>,
    choice: Choice,
}

impl Row {
    fn draw(&self, cx: &App) -> impl IntoElement {
        let p = pal(cx);
        let selector = MenuBar::item_selector(&self.name);
        // the row around this element, whose padding and check mark are
        // the popup's, belongs to the item too
        let before = ROW_PAD_REMS + if self.checks { CHECK_REMS } else { 0.0 };
        let released = (!self.off).then(|| {
            let (bar, choice) = (self.bar.clone(), self.choice.clone());
            div()
                .absolute()
                .inset_0()
                .left(px(-before * self.rem))
                .right(px(-ROW_PAD_REMS * self.rem))
                .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                    let held = bar.read_with(cx, |bar, _| bar.held).unwrap_or(false);
                    if held {
                        choose(&bar, &choice, window, cx);
                    }
                })
        });
        div()
            .relative()
            .debug_selector(move || selector)
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(theme::scaled(SHORTCUT_GAP, cx))
            .child(div().min_w_0().truncate().child(self.name.clone()))
            .children(self.shortcut.clone().map(|keys| {
                let selector = MenuBar::shortcut_selector(&self.name, &keys);
                div()
                    .debug_selector(move || selector)
                    .flex_none()
                    .whitespace_nowrap()
                    .text_color(if self.off { p.faint } else { p.muted })
                    .child(keys)
            }))
            .children(released)
    }
}

impl RenderOnce for MenuBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if !drawn(cx) {
            return Empty.into_any_element();
        }
        let menus = app_menus(cx);
        let state = window.use_keyed_state(self.id.clone(), cx, Bar::new);
        let bar = state.read(cx);
        let (own, scroll) = (bar.own.clone(), bar.scroll.clone());
        let open = bar
            .open
            .as_ref()
            .map(|open| (open.index, open.menu.clone()));
        if open
            .as_ref()
            .is_some_and(|(index, _)| *index >= menus.len())
        {
            // the app took the open menu away
            let state = state.clone();
            window.defer(cx, move |window, cx| {
                state.update(cx, |bar, cx| bar.close(window, cx))
            });
        }
        let titles: Vec<AnyElement> = menus
            .iter()
            .enumerate()
            .map(|(index, menu)| {
                let popup = open
                    .as_ref()
                    .filter(|(open, _)| *open == index)
                    .map(|(_, popup)| popup.clone());
                title(index, menu, popup, &state, cx)
            })
            .collect();
        let p = pal(cx);
        let step = |by: isize| {
            let state = state.clone();
            move |window: &mut Window, cx: &mut App| {
                state.update(cx, |bar, cx| {
                    let from = bar.open.as_ref().map(|open| open.index);
                    if from.is_some() {
                        bar.step(from, by, window, cx);
                    }
                })
            }
        };
        let (left, right) = (step(-1), step(1));
        // the button is up: the next release over an item is no choice. It
        // waits for the item under the pointer, which hears of it later
        let let_go = {
            let state = state.clone();
            move |_: &MouseUpEvent, window: &mut Window, cx: &mut App| {
                let state = state.clone();
                window.defer(cx, move |_, cx| state.update(cx, |bar, _| bar.held = false));
            }
        };
        div()
            .id(self.id)
            .role(Role::MenuBar)
            .mark(Mark::new(Role::MenuBar, "Menu bar"))
            .track_focus(&own)
            // a press on the bar takes the keyboard from nothing, and does
            // not reach the scene under the bar
            .occlude()
            .on_any_mouse_down(|_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_mouse_up(MouseButton::Left, let_go.clone())
            .on_mouse_up_out(MouseButton::Left, let_go)
            // the open menu passes these on when it has no submenu to
            // enter or leave
            .on_action(move |_: &SelectLeft, window, cx| left(window, cx))
            .on_action(move |_: &SelectRight, window, cx| right(window, cx))
            .relative()
            .flex_none()
            .w_full()
            .h(px(height(cx)))
            .child(glass::frosted_strip(window, cx))
            .border_b_1()
            .border_color(p.hairline)
            .font_family(theme::FONT)
            .text_size(pt(theme::TEXT_BODY, cx))
            .line_height(relative(1.0))
            .text_color(p.ink)
            .child(
                div()
                    .id("titles")
                    .size_full()
                    .px(theme::scaled(6.0, cx))
                    .flex()
                    .items_center()
                    .overflow_x_scroll()
                    .track_scroll(&scroll)
                    .children(titles),
            )
            .into_any_element()
    }
}

/// A menu's name on the bar, with the menu under it while it is open.
fn title(
    index: usize,
    menu: &OwnedMenu,
    popup: Option<Entity<PopupMenu>>,
    state: &Entity<Bar>,
    cx: &mut App,
) -> AnyElement {
    let p = pal(cx);
    let is_open = popup.is_some();
    let off = menu.disabled;
    let selector = MenuBar::selector(&menu.name);
    let (press, hover) = (state.clone(), state.clone());
    div()
        .id(index)
        .role(Role::MenuItem)
        .aria_label(menu.name.clone())
        .aria_expanded(is_open)
        .mark(
            Mark::new(Role::MenuItem, menu.name.clone())
                .expanded(is_open)
                .disabled(off),
        )
        .debug_selector(move || selector)
        .relative()
        .flex_none()
        .h_full()
        .px(theme::scaled(9.0, cx))
        .flex()
        .items_center()
        .skin(
            Skin::new(theme::scaled(5.0, cx)).when(is_open, |s| s.fill(p.segment_on)),
            cx,
        )
        .when(index == 0, |d| d.font_weight(FontWeight::SEMIBOLD))
        .when(off, |d| d.opacity(DISABLED_OPACITY))
        .child(menu.name.clone())
        .when(!off, |d| {
            d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
                press.update(cx, |bar, cx| {
                    if bar.open.as_ref().is_some_and(|open| open.index == index) {
                        bar.close(window, cx);
                    } else {
                        bar.open(index, window, cx);
                        bar.held = true;
                    }
                });
            })
            .on_hover(move |over, window, cx| {
                hover.update(cx, |bar, cx| {
                    let other = bar.open.as_ref().is_some_and(|open| open.index != index);
                    if *over && other {
                        bar.open(index, window, cx);
                    }
                });
            })
        })
        .children(popup.map(|popup| dropped(popup, cx)))
        .into_any_element()
}

/// The open menu, under its title and within the window.
fn dropped(popup: Entity<PopupMenu>, cx: &App) -> impl IntoElement {
    // the popup is glass; this is what keeps the window's own words from
    // showing through it
    let backed = div()
        .rounded(px(MENU_RADIUS))
        .bg(theme::fade(pal(cx).ground, 0.92))
        .occlude()
        .child(popup);
    div().absolute().left_0().top_full().child(
        deferred(
            anchored()
                .anchor(Anchor::TopLeft)
                .snap_to_window_with_margin(px(MENU_MARGIN))
                .child(WithRem {
                    rem: px(menu_rem(cx)),
                    child: backed.into_any_element(),
                }),
        )
        .with_priority(gpui_kit::base::POPUP_PRIORITY),
    )
}

/// An element whose child measures its rems in `rem`.
struct WithRem {
    rem: Pixels,
    child: AnyElement,
}

impl Element for WithRem {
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
        let child = &mut self.child;
        let layout =
            window.with_rem_size(Some(self.rem), |window| child.request_layout(window, cx));
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        window.with_rem_size(Some(self.rem), |window| child.prepaint(window, cx));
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
        let child = &mut self.child;
        window.with_rem_size(Some(self.rem), |window| child.paint(window, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob import brings its own `test` macro; use the built-in one
    use core::prelude::v1::test;

    actions!(menu_bar_tests, [Do]);

    #[test]
    fn stepping_goes_around_and_past_disabled_menus() {
        let off = [false, true, false, false];
        assert_eq!(next_enabled(&off, None, 1), Some(0));
        assert_eq!(next_enabled(&off, Some(0), 1), Some(2));
        assert_eq!(next_enabled(&off, Some(3), 1), Some(0));
        assert_eq!(next_enabled(&off, Some(2), -1), Some(0));
        assert_eq!(next_enabled(&off, Some(0), -1), Some(3));
        // the only one there is
        assert_eq!(next_enabled(&[false], Some(0), 1), Some(0));
    }

    #[test]
    fn stepping_finds_nothing_among_disabled_menus_or_none() {
        assert_eq!(next_enabled(&[], None, 1), None);
        assert_eq!(next_enabled(&[true, true], None, 1), None);
        // the first menu is off: the next one opens
        assert_eq!(next_enabled(&[true, false], None, 1), Some(1));
    }

    #[test]
    fn the_shortcut_people_know_is_the_one_shown() {
        let key = |mac: &'static str, other: &'static str| {
            let keys = if cfg!(target_os = "macos") {
                mac
            } else {
                other
            };
            KeyBinding::new(keys, Do, None)
        };
        let shown = |bindings: &[KeyBinding]| best_known(bindings.iter()).map(shortcut_text);
        let command = if cfg!(target_os = "macos") {
            "⌘X"
        } else {
            "Ctrl+X"
        };
        let (old, new) = (key("shift-delete", "shift-delete"), key("cmd-x", "ctrl-x"));
        let later = key("cmd-b", "ctrl-b");
        assert_eq!(shown(&[old.clone(), new.clone()]).as_deref(), Some(command));
        assert_eq!(shown(&[new, old.clone(), later]).as_deref(), Some(command));
        assert_eq!(shown(std::slice::from_ref(&old)), Some(shortcut_text(&old)));
        assert_eq!(shown(&[]), None);
    }

    #[test]
    fn a_sequence_of_strokes_is_shown_whole() {
        let text = shortcut_text(&KeyBinding::new("ctrl-k ctrl-shift-t", Do, None));
        let expected = if cfg!(target_os = "macos") {
            "⌃K ⌃⇧T"
        } else {
            "Ctrl+K Ctrl+Shift+T"
        };
        assert_eq!(text, expected);
    }
}
