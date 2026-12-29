//! Debug mode: what a window holds and what state the app is in, as text
//! a developer or a coding agent can read without looking at the screen.
//!
//! It has three parts, and all of them are off until asked for:
//!
//! - **Marks.** Every control of this crate carries a [`Mark`]: its role,
//!   its label and its value ("slider", "Volume", "70%"). With the
//!   `test-support` feature the marks are what gpui-kit's headless tests
//!   and its driver find elements by (`click label:Volume`); without the
//!   feature they are not built at all. An app's own controls get one with
//!   [`Marked::mark`]. The table below lists what each control says.
//! - **The dump.** With `GLASS_DEBUG_DUMP=<file.json>` set, pressing
//!   [`DUMP_KEY`] writes every window's size, every marked element (role,
//!   label, value, bounds, state) and whatever the app handed to
//!   [`record`] to that file.
//! - **The overlay.** [`OVERLAY_KEY`] (bound when `GLASS_DEBUG_DUMP` or
//!   `GLASS_DEBUG_OVERLAY` is set) outlines every marked element and
//!   numbers it; the number is the element's `n` in the dump. A window
//!   drawn with [`app::root`](crate::app::root) shows it; another root
//!   adds [`overlay`] as a child.
//!
//! [`crate::init`] reads the two environment variables, so an app needs no
//! change to be inspected. The `driver` feature adds gpui-kit's driver,
//! which presses those keys, clicks, types and takes screenshots in the
//! running app without taking the keyboard from the window in front:
//!
//! ```text
//! printf 'click label:Muted\nkey ctrl-alt-shift-d\nscreenshot /tmp/shot.png\n' \
//!   | GPUI_KIT_DRIVER=stdin GLASS_DEBUG_DUMP=/tmp/state.json \
//!     cargo run --features driver --example minimal
//! ```
//!
//! # What the controls say
//!
//! | Control | Role | Label | Value and state |
//! | --- | --- | --- | --- |
//! | `GlassPanel` | `group` | its title | `expanded`: not minimized |
//! | a panel's tab | `tab` | the pane's title | `selected` |
//! | a panel's pin, minimize and close | `button` | the button's id | pin: `selected` |
//! | `Section` | `group` | its title, or its id | |
//! | `SliderRow` | `slider` | the row's label | the readout, `numeric` |
//! | `NumberField` | `spinbutton` | its prefix, or its id | what it shows, `numeric` |
//! | `switch_row` | `switch` | the row's label | `checked` |
//! | `checkbox_row` | `checkbox` | the row's label | `checked` |
//! | a segment of `Segmented` | `radiobutton` | its words | `selected` |
//! | `choice_row`, `choice_block` | `combobox` | the row's label | the choice |
//! | `chip_button`, `primary_button` | `button` | its words | |
//! | `SplitButton` | two `button`s | its words and `More options for {label}` or `menu_label` | `expanded` on the menu button, `disabled` on both |
//! | `icon_button`, `tool_button` | `button` | its id | `selected` |
//! | `ToolButton` | `button` | its label, or its id | `selected`, `checked` while toggled |
//! | `Toolbar` | `toolbar` | its id | |
//! | `Collapsing` | `button` | its title | `expanded` |
//! | `progress_row` | `progressindicator` | the row's label | the percentage, `numeric` 0 to 1 |
//! | `Player` | `group` | its id | "playing 0:01 / 0:10", `numeric` seconds |
//! | `Waveform` | `group` | its id | "Waveform", "Colored by frequency" or "Spectrogram" |
//! | `PolarPlot` | `group` | its id | selected bearing in degrees, `numeric` |
//! | `CommandRunner`, while it shows | `dialog` | "Command runner" | |
//! | a suggestion of the runner | `listboxoption` | the command's name | its description and shortcut, `selected` |
//! | `CodeBlock` | `group` | its title, its language, or "Code" | |
//! | a code block's copy button | `button` | "Copy" | `selected`: just copied |
//! | `Math` | `math` | the formula as written | |
//! | the settings' scale readout | `button` | "Scale" | the percentage |
//!
//! A label in styled text is named by its words, without the markup.
//!
//! Text boxes, dropdown boxes, color swatches, `Table` (rows, cells,
//! headers) and `Tree` (rows) are gpui-kit's components and say what they
//! are themselves; a cell and a tree row are named by their text.
//!
//! A control switched off with
//! [`Pressable::disabled`](crate::focus::Pressable::disabled) holds an
//! element with the id `<id>-disabled` that reports `disabled`; the rows
//! with a `disabled` setter of their own report it on their mark.
//!
//! A mark takes the id of the element it is attached to, so `id:apply`
//! finds the button made with the id `apply`.
//!
//! # The app's state
//!
//! An app says what its state is from `render`, or wherever it changes:
//!
//! ```no_run
//! # use gpui_kit::*;
//! # struct Player { volume: f64, muted: bool }
//! # impl Player {
//! fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) {
//!     // nothing is formatted or kept unless debug mode is on
//!     gpui_glass::debug::record(cx, "volume", self.volume);
//!     gpui_glass::debug::record(cx, "muted", self.muted);
//! }
//! # }
//! ```

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt::{Display, Write as _};
use std::path::{Path, PathBuf};

use gpui_kit::*;

/// The environment variable that names the file [`DUMP_KEY`] writes.
/// Setting it turns debug mode on.
pub const DUMP_ENV: &str = "GLASS_DEBUG_DUMP";

/// The environment variable that turns debug mode on with the overlay
/// showing from the first frame (any value but empty or `0`).
pub const OVERLAY_ENV: &str = "GLASS_DEBUG_OVERLAY";

/// The keystroke that writes the dump, while debug mode is on.
pub const DUMP_KEY: &str = "ctrl-alt-shift-d";

/// The keystroke that shows and hides the overlay, while debug mode is on.
pub const OVERLAY_KEY: &str = "ctrl-alt-shift-o";

actions!(
    glass_debug,
    [
        /// Write the dump to the file debug mode was given.
        Dump,
        /// Show or hide the outlines of the marked elements.
        ToggleOverlay
    ]
);

/// Debug mode while it is on: one gpui global. The values change behind
/// shared references (`Cell`, `RefCell`), so recording from `render` does
/// not tell gpui the global changed and nothing is redrawn for it.
struct Mode {
    dump: Option<PathBuf>,
    overlay: Cell<bool>,
    state: RefCell<BTreeMap<String, String>>,
}

impl Global for Mode {}

/// Turn debug mode on if the environment asks for it. Called by
/// [`crate::init`].
pub(crate) fn init(cx: &mut App) {
    let dump = std::env::var_os(DUMP_ENV)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from);
    let overlay = std::env::var_os(OVERLAY_ENV).is_some_and(|v| !v.is_empty() && v != "0");
    if dump.is_some() || overlay {
        enable(cx, dump);
        set_overlay(cx, overlay);
    }
}

/// Turn debug mode on: [`record`] keeps what it is given and [`DUMP_KEY`]
/// and [`OVERLAY_KEY`] are bound. `file` is the file the dump key writes;
/// without one the key does nothing and [`dump_json`] still works. Calling
/// it again replaces the file and keeps what was recorded.
pub fn enable(cx: &mut App, file: Option<PathBuf>) {
    if let Some(mode) = cx.try_global::<Mode>() {
        let mode = Mode {
            dump: file,
            overlay: Cell::new(mode.overlay.get()),
            state: RefCell::new(mode.state.take()),
        };
        cx.set_global(mode);
        return;
    }
    cx.set_global(Mode {
        dump: file,
        overlay: Cell::new(false),
        state: RefCell::new(BTreeMap::new()),
    });
    cx.bind_keys([
        KeyBinding::new(DUMP_KEY, Dump, None),
        KeyBinding::new(OVERLAY_KEY, ToggleOverlay, None),
    ]);
    cx.on_action(|_: &Dump, cx| {
        // the key arrives inside its window's update, where that window
        // cannot be read: write once gpui has put the window back
        cx.defer(|cx| {
            if let Err(e) = dump(cx) {
                eprintln!("gpui-glass debug: {e}");
            }
        });
    });
    cx.on_action(|_: &ToggleOverlay, cx| {
        let shown = overlay_shown(cx);
        set_overlay(cx, !shown);
    });
}

/// Whether debug mode is on.
pub fn enabled(cx: &App) -> bool {
    cx.has_global::<Mode>()
}

/// Keep `value` under `key` for the dump's `state`. A later value under
/// the same key replaces it. While debug mode is off this does nothing,
/// and `value` is not formatted.
pub fn record(cx: &App, key: impl Into<String>, value: impl Display) {
    if let Some(mode) = cx.try_global::<Mode>() {
        mode.state
            .borrow_mut()
            .insert(key.into(), value.to_string());
    }
}

/// Forget the value recorded under `key`.
pub fn forget(cx: &App, key: &str) {
    if let Some(mode) = cx.try_global::<Mode>() {
        mode.state.borrow_mut().remove(key);
    }
}

/// Whether the overlay is showing.
pub fn overlay_shown(cx: &App) -> bool {
    cx.try_global::<Mode>()
        .is_some_and(|mode| mode.overlay.get())
}

/// Show or hide the overlay and redraw the windows. Nothing happens while
/// debug mode is off.
pub fn set_overlay(cx: &mut App, shown: bool) {
    let Some(mode) = cx.try_global::<Mode>() else {
        return;
    };
    if mode.overlay.replace(shown) != shown {
        cx.refresh_windows();
    }
}

/// Write the dump to the file debug mode was given and return its path.
///
/// # Errors
///
/// Debug mode is off or has no file, or the file cannot be written. The
/// file is written beside its final place and moved in, so a reader never
/// finds half of it.
pub fn dump(cx: &mut App) -> std::io::Result<PathBuf> {
    let path = cx
        .try_global::<Mode>()
        .and_then(|mode| mode.dump.clone())
        .ok_or_else(|| std::io::Error::other(format!("{DUMP_ENV} names no file to write")))?;
    let json = dump_json(cx);
    write_whole(&path, &json)?;
    Ok(path)
}

/// Write `text` to `path` through a temporary file beside it.
fn write_whole(path: &Path, text: &str) -> std::io::Result<()> {
    let mut staged = path.as_os_str().to_owned();
    staged.push(".part");
    let staged = PathBuf::from(staged);
    std::fs::write(&staged, text)?;
    std::fs::rename(&staged, path)
}

/// The dump as JSON text: the crate's version, the recorded state, the
/// interface scale and, for each open window, its size and its marked
/// elements as they were in the last frame drawn, one to a line:
///
/// ```json
/// {
///   "glass": "0.1.0",
///   "state": {"muted": "false", "volume": "0.7"},
///   "text_scale": 1,
///   "windows": [
///     {"id": 1, "title": "Sound", "width": 640, "height": 400, "scale": 2, "active": false,
///      "elements": [
///       {"n": 0, "id": "volume", "role": "slider", "label": "Volume", "value": "70%", "numeric": 0.7, "bounds": {"x": 54, "y": 116, "width": 232, "height": 20}, "visible": true, "path": ["sound", "volume"]}
///      ]}
///   ]
/// }
/// ```
///
/// `n` is the number the overlay draws on the element. `checked`,
/// `selected`, `expanded`, `disabled` and `focused` appear when the
/// element reports them. Without the `test-support` feature the elements
/// cannot be read and `elements` is `null`.
///
/// gpui lends a window out while it updates it, so a window in the middle
/// of an update (the one whose view or handler is calling this) is left
/// out: call this from outside a window, or from `cx.defer`.
pub fn dump_json(cx: &mut App) -> String {
    let mut out = String::from("{\n  \"glass\": ");
    quote(&mut out, crate::VERSION);
    out.push_str(",\n  \"state\": {");
    if let Some(mode) = cx.try_global::<Mode>() {
        for (i, (key, value)) in mode.state.borrow().iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            quote(&mut out, key);
            out.push_str(": ");
            quote(&mut out, value);
        }
    }
    out.push_str("},\n  \"text_scale\": ");
    number(&mut out, crate::theme::tokens(cx).text_scale);
    out.push_str(",\n  \"windows\": [");
    let mut first = true;
    for handle in cx.windows() {
        // a window that is being drawn or has closed cannot be read
        let Ok(window_json) = handle.update(cx, |_, window, _| window_json(window)) else {
            continue;
        };
        out.push_str(if first { "\n    " } else { ",\n    " });
        first = false;
        out.push_str(&window_json);
    }
    out.push_str("\n  ]\n}\n");
    out
}

/// One window of the dump.
fn window_json(window: &Window) -> String {
    let mut out = String::from("{\"id\": ");
    let _ = write!(out, "{}", window.window_handle().window_id().as_u64());
    out.push_str(", \"title\": ");
    quote(&mut out, &window.window_title());
    let size = window.viewport_size();
    out.push_str(", \"width\": ");
    number(&mut out, f32::from(size.width));
    out.push_str(", \"height\": ");
    number(&mut out, f32::from(size.height));
    out.push_str(", \"scale\": ");
    number(&mut out, window.scale_factor());
    let _ = write!(out, ", \"active\": {}", window.is_window_active());
    out.push_str(",\n     \"elements\": ");
    elements_json(&mut out, window);
    out.push('}');
    out
}

#[cfg(not(feature = "test-support"))]
fn elements_json(out: &mut String, _: &Window) {
    out.push_str("null");
}

#[cfg(feature = "test-support")]
fn elements_json(out: &mut String, window: &Window) {
    use gpui_kit::test::TestQueryExt;

    out.push('[');
    for (n, element) in window.elements().iter().enumerate() {
        out.push_str(if n == 0 { "\n      " } else { ",\n      " });
        let path = element.path();
        let _ = write!(out, "{{\"n\": {n}, \"id\": ");
        quote(
            out,
            &path.last().map(ToString::to_string).unwrap_or_default(),
        );
        out.push_str(", \"role\": ");
        match element.role() {
            Some(role) => quote(out, &role_name(role)),
            None => out.push_str("null"),
        }
        for (key, text) in [("label", element.label()), ("value", element.value())] {
            if let Some(text) = text {
                let _ = write!(out, ", \"{key}\": ");
                quote(out, text);
            }
        }
        if let Some(v) = element.numeric_value() {
            out.push_str(", \"numeric\": ");
            float(out, v);
        }
        let b = element.bounds();
        out.push_str(", \"bounds\": {\"x\": ");
        number(out, f32::from(b.origin.x));
        out.push_str(", \"y\": ");
        number(out, f32::from(b.origin.y));
        out.push_str(", \"width\": ");
        number(out, f32::from(b.size.width));
        out.push_str(", \"height\": ");
        number(out, f32::from(b.size.height));
        let _ = write!(out, "}}, \"visible\": {}", element.visible());
        // an element that can take the focus without a tracked handle
        // cannot say whether it has it: left out, like a state not reported
        let focused = element.try_focused().ok().flatten();
        for (key, flag) in [
            ("checked", element.checked()),
            ("selected", element.selected()),
            ("expanded", element.expanded()),
            ("disabled", element.disabled()),
            ("focused", focused),
        ] {
            if let Some(flag) = flag {
                let _ = write!(out, ", \"{key}\": {flag}");
            }
        }
        out.push_str(", \"path\": [");
        for (i, id) in path.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            quote(out, &id.to_string());
        }
        out.push_str("]}");
    }
    out.push_str("\n     ]");
}

/// A role as the driver's `role:` selector spells it: `Role::CheckBox` is
/// `checkbox`.
#[cfg(feature = "test-support")]
fn role_name(role: Role) -> String {
    format!("{role:?}").to_lowercase()
}

/// `text` as a JSON string.
fn quote(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `v` as a JSON number; a value JSON has no word for (infinity, not a
/// number) is `null`.
fn number(out: &mut String, v: f32) {
    if v.is_finite() {
        let _ = write!(out, "{v}");
    } else {
        out.push_str("null");
    }
}

/// [`number`] for a value kept in double precision.
#[cfg(feature = "test-support")]
fn float(out: &mut String, v: f64) {
    if v.is_finite() {
        let _ = write!(out, "{v}");
    } else {
        out.push_str("null");
    }
}

/// What a control is, for the tests, the driver and the dump: a role, a
/// label and, where it has them, a value and a state. Built with
/// [`Mark::new`] or one of the shorthands and attached with
/// [`Marked::mark`].
///
/// The label is the name a selector asks for (`label:Volume`), so it is
/// the words on or beside the control. The value is what the control
/// shows ("70%"), not what the app stores.
#[derive(Clone, Debug)]
#[cfg_attr(not(feature = "test-support"), allow(dead_code))]
pub struct Mark {
    role: Role,
    label: SharedString,
    id: Option<ElementId>,
    value: Option<SharedString>,
    numeric: Option<f64>,
    checked: Option<bool>,
    selected: Option<bool>,
    expanded: Option<bool>,
    disabled: bool,
}

impl Mark {
    /// A mark with `role` and `label`.
    pub fn new(role: Role, label: impl Into<SharedString>) -> Self {
        Mark {
            role,
            label: label.into(),
            id: None,
            value: None,
            numeric: None,
            checked: None,
            selected: None,
            expanded: None,
            disabled: false,
        }
    }

    /// A button named `label`.
    pub fn button(label: impl Into<SharedString>) -> Self {
        Mark::new(Role::Button, label)
    }

    /// A switch named `label` that is on or off.
    pub fn switch(label: impl Into<SharedString>, on: bool) -> Self {
        Mark::new(Role::Switch, label)
            .checked(on)
            .value(if on { "on" } else { "off" })
    }

    /// A check box named `label` that is checked or not.
    pub fn checkbox(label: impl Into<SharedString>, checked: bool) -> Self {
        Mark::new(Role::CheckBox, label).checked(checked)
    }

    /// A part of the window named `label`: a panel, a section, a bar.
    pub fn group(label: impl Into<SharedString>) -> Self {
        Mark::new(Role::Group, label)
    }

    /// The mark's element id, which `id:` selectors match. Without one it
    /// is the id of the element the mark is attached to, or `mark` if that
    /// has none.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// What the control shows.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// The number behind what the control shows.
    pub fn numeric(mut self, value: f64) -> Self {
        self.numeric = Some(value);
        self
    }

    /// Whether a switch or a check box is on.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Whether this one of several is the chosen one.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Whether what the control folds away is showing.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Whether the control is switched off. The driver refuses to click a
    /// disabled element it was asked for by selector.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The element that carries the mark: nothing to see and nothing to
    /// press, laid over the element it is a child of.
    #[cfg(feature = "test-support")]
    fn element(self, parent: Option<ElementId>) -> impl IntoElement {
        use gpui_kit::base::A11yDisabledExt;

        let id = self.id.or(parent).unwrap_or_else(|| "mark".into());
        let mut probe = div()
            .id(id)
            .absolute()
            .inset_0()
            .role(self.role)
            .aria_label(self.label);
        if let Some(value) = self.value {
            probe = probe.aria_value(value);
        }
        if let Some(value) = self.numeric.filter(|v| v.is_finite()) {
            probe = probe.aria_numeric_value(value);
        }
        if let Some(checked) = self.checked {
            probe = probe.aria_toggled(if checked {
                Toggled::True
            } else {
                Toggled::False
            });
        }
        if let Some(selected) = self.selected {
            probe = probe.aria_selected(selected);
        }
        if let Some(expanded) = self.expanded {
            probe = probe.aria_expanded(expanded);
        }
        probe.test_support().a11y_disabled(self.disabled)
    }
}

/// Attaching a [`Mark`] to an element.
pub trait Marked: Sized {
    /// Say what this element is. With the `test-support` feature the mark
    /// becomes a child laid over the element (it draws nothing, takes no
    /// presses and no room), which gpui-kit's tests and driver find and
    /// click at its center. Without the feature the element is returned as
    /// it was.
    ///
    /// The mark covers the element it is attached to, so attach it to the
    /// part a press should land on: the rail of a slider row, not the row.
    ///
    /// ```no_run
    /// # use gpui_kit::*;
    /// use gpui_glass::debug::{Mark, Marked};
    /// # fn knob(gain: f64) -> impl IntoElement {
    /// div()
    ///     .id("gain")
    ///     .size(px(40.0))
    ///     .mark(Mark::new(Role::Slider, "Gain").value(format!("{gain:.1} dB")).numeric(gain))
    /// # }
    /// ```
    fn mark(self, mark: Mark) -> Self;
}

impl<E: ParentElement + Element> Marked for E {
    #[cfg(feature = "test-support")]
    fn mark(self, mark: Mark) -> Self {
        let parent = Element::id(&self);
        self.child(mark.element(parent))
    }

    #[cfg(not(feature = "test-support"))]
    fn mark(self, _: Mark) -> Self {
        self
    }
}

/// The overlay, for a window whose root is not
/// [`app::root`](crate::app::root): add it as a child of the root element.
/// `None` while the overlay is hidden or the `test-support` feature is
/// off. It is drawn after everything else in the window and takes no
/// presses.
pub fn overlay(cx: &App) -> Option<AnyElement> {
    if !overlay_shown(cx) {
        return None;
    }
    #[cfg(feature = "test-support")]
    {
        Some(
            deferred(
                canvas(|_, _, _| {}, |_, _, window, cx| paint_overlay(window, cx))
                    .absolute()
                    .size_full(),
            )
            .with_priority(usize::MAX)
            .into_any_element(),
        )
    }
    #[cfg(not(feature = "test-support"))]
    {
        None
    }
}

/// Outline every marked element in view and write its number, the `n` of
/// the dump, in its top left corner.
#[cfg(feature = "test-support")]
fn paint_overlay(window: &mut Window, cx: &mut App) {
    use gpui_kit::test::TestQueryExt;

    /// The tag's text size, in points.
    const TAG_PT: f32 = 9.0;
    let line = rgb(0xff4fd8);
    let ink = rgb(0x1a0014);
    let mut font = window.text_style().font();
    font.family = crate::theme::FONT_MONO.into();
    for (n, element) in window.elements().iter().enumerate() {
        if !element.visible() {
            continue;
        }
        let bounds = element.bounds();
        window.paint_quad(outline(bounds, line, BorderStyle::Solid));
        let text: SharedString = n.to_string().into();
        let run = TextRun {
            len: text.len(),
            font: font.clone(),
            color: ink.into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(text, px(TAG_PT), &[run], None);
        let tag = Bounds::new(
            bounds.origin,
            size(shaped.width + px(4.0), px(TAG_PT * 1.3)),
        );
        window.paint_quad(fill(tag, line));
        let _ = shaped.paint(
            tag.origin + point(px(2.0), px(0.0)),
            tag.size.height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{number, quote};

    fn quoted(text: &str) -> String {
        let mut out = String::new();
        quote(&mut out, text);
        out
    }

    #[test]
    fn strings_are_escaped_for_json() {
        assert_eq!(quoted("Volume"), "\"Volume\"");
        assert_eq!(quoted("a \"b\" \\ c"), "\"a \\\"b\\\" \\\\ c\"");
        assert_eq!(quoted("one\ntwo\ttab\r"), "\"one\\ntwo\\ttab\\r\"");
        assert_eq!(quoted("\u{1}"), "\"\\u0001\"");
        assert_eq!(quoted("保存 😀"), "\"保存 😀\"");
    }

    #[test]
    fn numbers_json_cannot_write_are_null() {
        let text = |v: f32| {
            let mut out = String::new();
            number(&mut out, v);
            out
        };
        assert_eq!(text(640.0), "640");
        assert_eq!(text(12.5), "12.5");
        assert_eq!(text(f32::NAN), "null");
        assert_eq!(text(f32::INFINITY), "null");
    }
}
