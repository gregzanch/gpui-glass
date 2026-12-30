//! A slim, one-row toolbar that floats at the top or the bottom of the
//! window: the app's modes, its tools, its view controls.
//!
//! [`Toolbar`] is a frosted glass bar, centered on its edge, that holds
//! whatever is put in it in order: a mode switch ([`Toolbar::modes`]),
//! [`ToolButton`]s (the chosen tool filled with the accent, a toggle that
//! is on filled quietly), [`Toolbar::divider`]s between groups, a
//! [`Toolbar::readout`] (a zoom percentage) and any element of the app's
//! own. Like the other widgets it keeps no state: it shows what it is
//! given and reports presses.
//!
//! ```no_run
//! use gpui_glass::icons::Glyph;
//! use gpui_glass::toolbar::{ToolButton, Toolbar, ToolbarEdge};
//! # #[derive(Clone, Copy, PartialEq)] enum Mode { Design, Preview }
//! # #[derive(Clone, Copy, PartialEq)] enum Tool { Select, Move }
//! # let (mode, tool) = (Mode::Design, Tool::Select);
//!
//! let bar = Toolbar::new("toolbar")
//!     .edge(ToolbarEdge::Bottom)
//!     .modes("mode", mode, &[(Mode::Design, "Design"), (Mode::Preview, "Preview")], |_, _, _| {})
//!     .divider()
//!     .tool(
//!         ToolButton::new("select", Glyph::Pointer)
//!             .label("Select")
//!             .shortcut("V")
//!             .selected(tool == Tool::Select)
//!             .on_click(|_, _| { /* choose the tool */ }),
//!     )
//!     .tool(ToolButton::new("move", Glyph::Move).label("Move").shortcut("G"));
//! # let _ = bar;
//! ```
//!
//! The bar only draws the shortcut in a tool's tooltip; the app decides
//! when a bare key may choose a tool (not while a text box has the
//! keyboard) and can look the key up with [`tool_for_key`].
//!
//! A bar at the top fits above the panels ([`theme::PANEL_TOP`]). For one
//! at the bottom, hand its bounds ([`Toolbar::on_bounds`]) to
//! [`PanelLayout::set_dock`](crate::layout::PanelLayout::set_dock) so the
//! panels stop above it.
//!
//! The bar follows the density ([`height`] is 44 points comfortable, 34
//! compact) but not the interface scale, which only enlarges its text:
//! the room above the panels is fixed, and a taller bar would cover them.

use std::rc::Rc;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::corners::{Skin, Skinned};
use super::debug::{Mark, Marked};

use super::focus::{self, Pressable, DISABLED_OPACITY};
use super::glass::frosted_glass;
use super::motion;
use super::theme::{self, accent, fade, on_accent, pal, pt, Metrics, Sizes};
use super::transition::Kind;
use super::widgets::Segmented;

/// Outer height of the bar in points at the comfortable density, the
/// tallest it gets; [`height`] is the live one.
pub const TOOLBAR_HEIGHT: f32 = Metrics::COMFORTABLE.toolbar_h;

// a bar at the top ends where the panels begin, at either density
const _: () = assert!(theme::EDGE + Metrics::COMFORTABLE.toolbar_h <= theme::PANEL_TOP);
const _: () = assert!(Metrics::COMPACT.toolbar_h <= Metrics::COMFORTABLE.toolbar_h);

/// Outer height of the bar in points, at the live density.
pub fn height(cx: &App) -> f32 {
    theme::tokens(cx).metrics.toolbar_h
}

/// The bar's sizes: the live metrics at 100%, whatever the interface
/// scale. A tool button is `control_h` square with `r_group` corners, and
/// the bar pads it to `toolbar_h`.
fn bar_sizes(cx: &App) -> Sizes {
    theme::tokens(cx).metrics.at(1.0)
}

/// The window edge a [`Toolbar`] floats along.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarEdge {
    /// Under the window's top edge, above the panels.
    #[default]
    Top,
    /// Above the window's bottom edge.
    Bottom,
}

type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;
type BoundsHandler = Rc<dyn Fn([f32; 4], &mut App)>;

/// A square icon button of a [`Toolbar`]: a tool, a toggle or a one-shot
/// action. Tab stops at it (unless it is disabled) and Enter or Space
/// press it; the accent fill of the tool in use fades in and out.
#[derive(IntoElement)]
pub struct ToolButton {
    id: ElementId,
    icon: Icon,
    label: Option<SharedString>,
    shortcut: Option<SharedString>,
    selected: bool,
    toggled: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl ToolButton {
    /// A button drawing `icon` (a [`Glyph`](crate::icons::Glyph), one of
    /// the app's own stroke icons or a gpui-component `IconName`).
    pub fn new(id: impl Into<ElementId>, icon: impl Into<Icon>) -> Self {
        ToolButton {
            id: id.into(),
            icon: icon.into(),
            label: None,
            shortcut: None,
            selected: false,
            toggled: false,
            disabled: false,
            on_click: None,
        }
    }

    /// The button's name, shown in its tooltip and read by assistive
    /// technology.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The key that does the same, shown after the name in the tooltip
    /// ("V"). Only shown: see [`tool_for_key`].
    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    /// Fill the button with the accent: the tool in use.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Fill the button quietly: a toggle that is on (snapping, a grid).
    pub fn toggled(mut self, on: bool) -> Self {
        self.toggled = on;
        self
    }

    /// Dim the button, ignore presses and skip it in the tab order: an
    /// action with nothing to act on.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called when the button is pressed and released.
    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    /// The debug selector of the button labeled `label`, for tests.
    pub fn selector(label: &str) -> String {
        format!("tool:{label}")
    }
}

/// A tool's tooltip: its name, then its shortcut in a quieter color.
fn tool_tip(
    label: SharedString,
    shortcut: Option<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        let (label, shortcut) = (label.clone(), shortcut.clone());
        Tooltip::element(move |_, cx| {
            let p = pal(cx);
            div()
                .flex()
                .items_center()
                .gap(theme::sizes(cx).space_m)
                .font_family(theme::FONT)
                .text_size(pt(theme::TEXT_SMALL, cx))
                .text_color(p.ink)
                .child(label.clone())
                .children(shortcut.clone().map(|keys| {
                    div()
                        .font_family(theme::FONT_MONO)
                        .text_color(p.muted)
                        .child(keys)
                }))
        })
        .bg(pal(cx).glass_rgb)
        .build(window, cx)
    }
}

impl RenderOnce for ToolButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        // 1 while this is the tool in use, eased: the accent fades across
        let chosen = motion::eased_flag(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "chosen".into()),
            self.selected,
            window,
            cx,
        );
        let rest = if self.toggled { p.ink } else { p.icon };
        let ink = motion::mix(rest, on_accent(cx), chosen);
        // on the accent fill the ring takes the icon's color to show
        let ring = motion::mix(focus::ring_color(cx), on_accent(cx), chosen);
        let (disabled, on_click) = (self.disabled, self.on_click);
        let selector = self.label.as_ref().map(|l| ToolButton::selector(l));
        // named by its label, or by its id when it has none
        let name = self
            .label
            .clone()
            .unwrap_or_else(|| self.id.to_string().into());
        let mut mark = Mark::button(name)
            .selected(self.selected)
            .disabled(disabled);
        if self.toggled {
            mark = mark.checked(true);
        }
        let sizes = bar_sizes(cx);
        div()
            .id(self.id)
            .mark(mark)
            .when_some(selector, |d, s| d.debug_selector(move || s))
            .size(sizes.control_h)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .when(disabled, |d| d.opacity(DISABLED_OPACITY))
            .when(!disabled, |d| d.cursor_pointer().key_stop_ring(ring))
            .skin(
                Skin::new(sizes.r_group)
                    .when(self.toggled || chosen > 0.0, |s| {
                        // from the quiet fill of a toggle that is on, or
                        // from nothing
                        let rest = if self.toggled {
                            p.chip_hover
                        } else {
                            fade(accent(cx), 0.0)
                        };
                        s.fill(motion::mix(rest, accent(cx), chosen))
                    })
                    .when(!disabled && !self.selected, |s| s.hover(p.chip_hover))
                    .shell(Kind::Body),
                cx,
            )
            .child(self.icon.with_size(px(16.0)).text_color(ink))
            .when_some(self.label, |d, label| {
                d.tooltip(tool_tip(label, self.shortcut))
            })
            .on_click(move |_, window, cx| {
                if let Some(f) = on_click.as_ref().filter(|_| !disabled) {
                    f(window, cx);
                }
            })
    }
}

/// The slim bar. Build it each frame and add it to the root view, after
/// the scene and the panels so it draws over them.
#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    edge: ToolbarEdge,
    placed: bool,
    items: Vec<Item>,
    on_bounds: Option<BoundsHandler>,
}

/// Something on the bar. The rule and the readout take their colors from
/// the theme, so they are built when the bar is drawn.
enum Item {
    Element(AnyElement),
    Divider,
    Readout(SharedString),
}

impl Toolbar {
    /// An empty bar along the top edge.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Toolbar {
            id: id.into(),
            edge: ToolbarEdge::default(),
            placed: true,
            items: Vec::new(),
            on_bounds: None,
        }
    }

    /// The edge the bar floats along, [`theme::EDGE`] away from it.
    pub fn edge(mut self, edge: ToolbarEdge) -> Self {
        self.edge = edge;
        self
    }

    /// Do not place the bar: it is laid out where the caller puts it, like
    /// any other element, and [`edge`](Self::edge) has no effect.
    pub fn inline(mut self) -> Self {
        self.placed = false;
        self
    }

    /// Add a mode switch: a compact segmented control over `options`,
    /// showing `value`.
    pub fn modes<T: Copy + PartialEq + 'static>(
        self,
        id: impl Into<ElementId>,
        value: T,
        options: &[(T, &str)],
        on_change: impl Fn(T, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.child(
            Segmented::new(id, value, options)
                .compact()
                .in_toolbar()
                .on_change(on_change),
        )
    }

    /// Add a tool button.
    pub fn tool(self, button: ToolButton) -> Self {
        self.child(button)
    }

    /// Add several tool buttons.
    pub fn tools(mut self, buttons: impl IntoIterator<Item = ToolButton>) -> Self {
        self.items.extend(
            buttons
                .into_iter()
                .map(|button| Item::Element(button.into_any_element())),
        );
        self
    }

    /// Add a thin rule, between groups of controls.
    pub fn divider(mut self) -> Self {
        self.items.push(Item::Divider);
        self
    }

    /// Add a short value in the monospace face (a zoom, a frame number).
    pub fn readout(mut self, text: impl Into<SharedString>) -> Self {
        self.items.push(Item::Readout(text.into()));
        self
    }

    /// Add any element; it is centered on the row.
    pub fn child(mut self, element: impl IntoElement) -> Self {
        self.items.push(Item::Element(element.into_any_element()));
        self
    }

    /// Called every frame with where the bar was drawn, `[x, y, w, h]` in
    /// window points: what
    /// [`PanelLayout::set_dock`](crate::layout::PanelLayout::set_dock)
    /// takes for a bar at the bottom.
    pub fn on_bounds(mut self, f: impl Fn([f32; 4], &mut App) + 'static) -> Self {
        self.on_bounds = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Toolbar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        let s = bar_sizes(cx);
        let pad = (s.toolbar_h - s.control_h) * 0.5;
        let items = self.items.into_iter().map(|item| match item {
            Item::Element(element) => element,
            Item::Divider => div()
                .px(s.space_xs)
                .child(
                    div()
                        .w(px(1.0))
                        .h((s.control_h * 0.65).round())
                        .flex_none()
                        .bg(p.bar_track),
                )
                .into_any_element(),
            Item::Readout(text) => div()
                .px(s.space_m)
                .flex_none()
                .font_family(theme::FONT_MONO)
                .text_size(pt(theme::TEXT_SMALL, cx))
                .text_color(p.ink_2)
                .child(text)
                .into_any_element(),
        });
        let items: Vec<AnyElement> = items.collect();
        let mark = Mark::new(Role::Toolbar, self.id.to_string());
        let bar = frosted_glass(f32::from(s.r_group + pad), cx)
            .id(self.id)
            .mark(mark)
            // presses on the bar do not reach the scene under it
            .occlude()
            .h(s.toolbar_h)
            .px(pad)
            .flex()
            .flex_none()
            .items_center()
            .gap(s.space_xxs)
            .font_family(theme::FONT)
            .text_color(p.ink)
            .children(items);
        // measured around the bar, so its edge counts: a layer inside it
        // would stop at the border
        let bar = div()
            .relative()
            .flex_none()
            .child(bar)
            .when_some(self.on_bounds, |d, f| {
                d.child(
                    canvas(
                        move |b, _, cx| {
                            let rect = [b.origin.x, b.origin.y, b.size.width, b.size.height];
                            f(rect.map(f32::from), cx)
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
            });
        if !self.placed {
            return div().flex().child(bar);
        }
        // a row across the window that only centers the bar; it takes no
        // presses itself
        let row = div().absolute().left_0().right_0().flex().justify_center();
        match self.edge {
            ToolbarEdge::Top => row.top(px(theme::EDGE)),
            ToolbarEdge::Bottom => row.bottom(px(theme::EDGE)),
        }
        .child(bar)
    }
}

/// The tool whose shortcut `keystroke` is: the first of `tools` (a tool
/// and its key, as given to [`ToolButton::shortcut`]) whose key matches,
/// whatever the case. A keystroke with Cmd, Ctrl, Alt or Fn held is no
/// tool's shortcut, so the app's other bindings stay free.
///
/// Call it from the root view's key handler only while the root itself has
/// the keyboard: a bare letter typed into a text box is text.
pub fn tool_for_key<T: Copy>(keystroke: &Keystroke, tools: &[(T, &str)]) -> Option<T> {
    let m = &keystroke.modifiers;
    if m.control || m.alt || m.platform || m.function {
        return None;
    }
    tools
        .iter()
        .find(|(_, key)| !key.is_empty() && key.eq_ignore_ascii_case(&keystroke.key))
        .map(|&(tool, _)| tool)
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob import brings its own `test` macro; use the built-in one
    use core::prelude::v1::test;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Tool {
        Select,
        Move,
        Frame,
    }

    const KEYS: [(Tool, &str); 3] = [(Tool::Select, "V"), (Tool::Move, "g"), (Tool::Frame, "")];

    fn key(text: &'static str) -> Keystroke {
        Keystroke::parse(text).expect("a keystroke")
    }

    #[test]
    fn a_bare_key_names_its_tool_in_either_case() {
        assert_eq!(tool_for_key(&key("v"), &KEYS), Some(Tool::Select));
        assert_eq!(tool_for_key(&key("g"), &KEYS), Some(Tool::Move));
        assert_eq!(tool_for_key(&key("shift-g"), &KEYS), Some(Tool::Move));
        assert_eq!(tool_for_key(&key("x"), &KEYS), None);
    }

    #[test]
    fn modified_keys_and_tools_without_a_key_match_nothing() {
        for held in ["cmd-v", "ctrl-v", "alt-v", "fn-v"] {
            assert_eq!(tool_for_key(&key(held), &KEYS), None, "{held}");
        }
        // a tool with no shortcut is not chosen by a key with no name
        let nameless = Keystroke {
            key: String::new(),
            ..key("v")
        };
        assert_eq!(tool_for_key(&nameless, &KEYS), None);
    }
}
