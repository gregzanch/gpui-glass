//! The interface's own settings: its scale, its density, its colors, and
//! how opaque and how blurred the glass is.
//!
//! [`InterfaceSettings`] is the value: plain data that clamps itself, steps
//! the scale through [`SCALE_STOPS`] and is saved as one line of text
//! ([`InterfaceSettings::to_pref`]). It is the part of the live look
//! ([`theme::Tokens`], the one gpui global the look is kept in) that the
//! user changes: [`get`] reads it from the tokens and [`change`] writes it
//! to them, so there is no second copy to keep in step. [`init`] draws
//! every window with the saved settings and binds Cmd/Ctrl with `+`, `-`
//! and `0` to the scale. [`InterfaceSettingsPanel`] is the rows that edit
//! them, for the body of a glass panel.
//!
//! ```no_run
//! use gpui_glass::settings::{self, InterfaceSettings};
//! use gpui_kit::*;
//!
//! gpui_kit::application().run(|cx| {
//!     gpui_kit::init(cx);
//!     gpui_glass::init(cx);
//!     // the line your app saved last time, if any
//!     let saved = InterfaceSettings::from_pref("1|scale=1.1 blur=20").unwrap_or_default();
//!     settings::init(cx, saved);
//!     // save every change; where is up to the app
//!     settings::observe(cx, |settings, _| {
//!         let line = settings.to_pref();
//!         # let _ = line;
//!     })
//!     .detach();
//! });
//! ```
//!
//! The actions ([`ZoomIn`], [`ZoomOut`], [`ZoomReset`]) can also go in an
//! app's View menu.

use gpui_kit::*;

use super::color_picker::{color_swatch, hex_text, parse_hex};
use super::corners::{Skin, Skinned};
use super::debug::{Mark, Marked};
use super::icons::Glyph;
use super::theme::{self, pal, pt, Density, ThemePreset, Tokens, UiColors, UiRole};
use super::widgets::{self, ButtonLook, Segmented, SliderRow, SliderSpec};

actions!(
    glass,
    [
        /// Step the interface scale up one stop.
        ZoomIn,
        /// Step the interface scale down one stop.
        ZoomOut,
        /// Put the interface scale back to 100%.
        ZoomReset
    ]
);

/// The scales Cmd/Ctrl `+` and `-` step through, smallest first. The ends
/// are the ends of the scale's range ([`theme::TEXT_SCALE_MIN`] and
/// [`theme::TEXT_SCALE_MAX`]).
pub const SCALE_STOPS: [f32; 9] = [0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];

/// The keystrokes [`init`] binds: scale up (`=`, and `+` for layouts
/// where it needs no Shift), down, and reset. gpui resolves `secondary-`
/// only in keymap files, so the held key is named per platform.
#[cfg(target_os = "macos")]
pub const ZOOM_KEYS: [&str; 4] = ["cmd-=", "cmd-+", "cmd--", "cmd-0"];
/// The keystrokes [`init`] binds: scale up (`=`, and `+` for layouts
/// where it needs no Shift), down, and reset.
#[cfg(not(target_os = "macos"))]
pub const ZOOM_KEYS: [&str; 4] = ["ctrl-=", "ctrl-+", "ctrl--", "ctrl-0"];

/// The tag every saved line starts with.
const PREF_VERSION: &str = "1|";

/// Two scales closer than this are the same stop.
const SCALE_EPSILON: f32 = 0.001;

/// Everything about the interface's look that the user can change.
///
/// Values are kept in range by [`normalized`](Self::normalized), which
/// [`change`] and [`init`] apply, so the live settings are always valid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InterfaceSettings {
    /// One color per [`UiRole`]; a [`ThemePreset`] sets all seven.
    pub colors: UiColors,
    /// Glass panel opacity, 0 (clear) to 1 (solid).
    pub glass_opacity: f32,
    /// Blur radius of the frosted backdrop in points, 0 (off) to
    /// [`theme::MAX_BLUR_RADIUS`].
    pub blur_radius: f32,
    /// Interface scale, 1 for 100%, [`theme::TEXT_SCALE_MIN`] to
    /// [`theme::TEXT_SCALE_MAX`]. Text, controls and the gaps between
    /// them all grow with it.
    pub scale: f32,
    /// How tightly rows and controls are packed.
    pub density: Density,
}

impl Default for InterfaceSettings {
    /// The design's own look at 100%.
    fn default() -> Self {
        InterfaceSettings {
            colors: UiColors::default(),
            glass_opacity: theme::DEFAULT_GLASS_OPACITY,
            blur_radius: theme::DEFAULT_BLUR_RADIUS,
            scale: 1.0,
            density: Density::Comfortable,
        }
    }
}

impl InterfaceSettings {
    /// These settings with every value in range (a NaN becomes the
    /// default, or no blur).
    pub fn normalized(mut self) -> Self {
        self.glass_opacity = theme::clamp_glass_opacity(self.glass_opacity);
        self.blur_radius = theme::clamp_blur_radius(self.blur_radius);
        self.scale = theme::clamp_text_scale(self.scale);
        self
    }

    /// The scale one stop up: the first of [`SCALE_STOPS`] above the
    /// current scale, or the largest.
    pub fn zoomed_in(mut self) -> Self {
        let scale = theme::clamp_text_scale(self.scale);
        self.scale = SCALE_STOPS
            .into_iter()
            .find(|&stop| stop > scale + SCALE_EPSILON)
            .unwrap_or(theme::TEXT_SCALE_MAX);
        self
    }

    /// The scale one stop down: the last of [`SCALE_STOPS`] below the
    /// current scale, or the smallest.
    pub fn zoomed_out(mut self) -> Self {
        let scale = theme::clamp_text_scale(self.scale);
        self.scale = SCALE_STOPS
            .into_iter()
            .rev()
            .find(|&stop| stop < scale - SCALE_EPSILON)
            .unwrap_or(theme::TEXT_SCALE_MIN);
        self
    }

    /// The theme these colors are, if they are one's exactly.
    pub fn theme(&self) -> Option<ThemePreset> {
        ThemePreset::matching(&self.colors)
    }

    /// The settings as one line for the app's settings file: a version tag
    /// (`1|`), then `name=value` pairs separated by spaces. `scale`,
    /// `opacity` and `blur` are always written; `density` (a
    /// [`Density::key`]) and each color (under its [`UiRole::key`] as
    /// `rrggbb`) are written only when they are not the design's.
    pub fn to_pref(&self) -> String {
        let s = self.normalized();
        let mut line = format!(
            "{PREF_VERSION}scale={} opacity={} blur={}",
            s.scale, s.glass_opacity, s.blur_radius
        );
        if s.density != Density::default() {
            line.push_str(&format!(" density={}", s.density.key()));
        }
        for (role, rgb) in s.colors.changed() {
            let hex = hex_text(rgb);
            line.push_str(&format!(" {}={}", role.key(), hex.trim_start_matches('#')));
        }
        line
    }

    /// Read a line written by [`to_pref`](Self::to_pref). `None` when the
    /// line does not start with the version tag. A pair that is unknown or
    /// does not parse is skipped and its setting keeps the default, so a
    /// line from a newer version still reads; numbers are clamped.
    pub fn from_pref(text: &str) -> Option<InterfaceSettings> {
        let text = text.trim().strip_prefix(PREF_VERSION)?;
        let mut s = InterfaceSettings::default();
        for (key, value) in text.split_whitespace().filter_map(|p| p.split_once('=')) {
            let number = value.parse::<f32>().ok().filter(|v| v.is_finite());
            match (key, number) {
                ("scale", Some(v)) => s.scale = v,
                ("opacity", Some(v)) => s.glass_opacity = v,
                ("blur", Some(v)) => s.blur_radius = v,
                ("density", _) => {
                    if let Some(density) = Density::from_key(value) {
                        s.density = density;
                    }
                }
                _ => {
                    // six digits exactly: `to_pref` never writes the short form
                    let color = Some(value).filter(|v| v.len() == 6).and_then(parse_hex);
                    if let (Some(role), Some(rgb)) = (UiRole::from_key(key), color) {
                        s.colors.set(role, rgb);
                    }
                }
            }
        }
        Some(s.normalized())
    }

    /// The settings `tokens` draw with.
    pub fn of(tokens: &Tokens) -> InterfaceSettings {
        InterfaceSettings {
            colors: UiColors::of(tokens),
            glass_opacity: tokens.glass_opacity,
            blur_radius: tokens.blur_radius,
            scale: tokens.text_scale,
            density: tokens.density(),
        }
    }

    /// Write these settings into `tokens`. The palette is laid over the
    /// design's again only when a color differs from the one `tokens`
    /// draw with, so a palette the app set itself outlives a change of
    /// scale or glass. The metrics likewise: they become the density's
    /// table only when the density differs from the one `tokens` have.
    pub fn write(&self, tokens: &mut Tokens) {
        let s = self.normalized();
        if s.colors != UiColors::of(tokens) {
            (tokens.palette, tokens.accent) = s.colors.palette();
        }
        if s.density != tokens.density() {
            tokens.metrics = s.density.metrics();
        }
        tokens.glass_opacity = s.glass_opacity;
        tokens.blur_radius = s.blur_radius;
        tokens.text_scale = s.scale;
    }

    /// Draw with these settings: write them into the live tokens
    /// ([`theme::update`]), which points gpui-component's theme at them
    /// and redraws every window. [`init`] and [`change`] call this.
    pub fn apply(&self, cx: &mut App) {
        theme::update(cx, |t| self.write(t));
    }
}

/// Make `initial` the live settings and wire up the scale keys: Cmd (Ctrl
/// off macOS) with `=` or `+` steps the scale up, with `-` down, with `0`
/// back to 100%. Call once at startup, after [`crate::init`].
///
/// The settings live in the tokens, a gpui global, so [`observe`] hears
/// every change, which is where an app saves them.
pub fn init(cx: &mut App, initial: InterfaceSettings) {
    initial.apply(cx);
    let [zoom_in, zoom_in_shifted, zoom_out, zoom_reset] = ZOOM_KEYS;
    cx.bind_keys([
        KeyBinding::new(zoom_in, ZoomIn, None),
        KeyBinding::new(zoom_in_shifted, ZoomIn, None),
        KeyBinding::new(zoom_out, ZoomOut, None),
        KeyBinding::new(zoom_reset, ZoomReset, None),
    ]);
    cx.on_action(|_: &ZoomIn, cx| change(cx, |s| *s = s.zoomed_in()));
    cx.on_action(|_: &ZoomOut, cx| change(cx, |s| *s = s.zoomed_out()));
    cx.on_action(|_: &ZoomReset, cx| change(cx, |s| s.scale = 1.0));
}

/// The live settings, read from the tokens: the defaults until something
/// changes the look.
pub fn get(cx: &App) -> InterfaceSettings {
    InterfaceSettings::of(&theme::tokens(cx))
}

/// Change the live settings and redraw with them. Observers hear about it
/// only when something really changed.
pub fn change(cx: &mut App, f: impl FnOnce(&mut InterfaceSettings)) {
    let mut settings = get(cx);
    f(&mut settings);
    settings.apply(cx);
}

/// Call `f` with the live settings after every change to the look: the
/// place to save them. Keep the subscription, or `detach` it to listen
/// for as long as the app runs.
pub fn observe(
    cx: &mut App,
    mut f: impl FnMut(InterfaceSettings, &mut App) + 'static,
) -> Subscription {
    cx.observe_global::<Tokens>(move |cx| f(get(cx), cx))
}

/// The key that goes with `+`, `-` and `0`, as this platform names it.
pub const fn zoom_modifier() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    }
}

/// `scale` as a percentage, "110%".
pub fn scale_text(scale: f32) -> String {
    format!("{:.0}%", scale * 100.0)
}

/// The debug selector of the panel's scale readout, for tests.
pub const SCALE_READOUT: &str = "interface-scale";

/// The debug selector of the panel's density switch, for tests.
pub const DENSITY_SWITCH: &str = "interface-density";

/// The rows that edit the live [`InterfaceSettings`]: the scale and the
/// density, a theme, the seven colors, and the glass opacity and blur. Put it in the body
/// of a [`GlassPanel`](crate::glass::GlassPanel); it reads the settings
/// each frame and changes them through [`change`], so it keeps no state of
/// its own.
#[derive(IntoElement)]
pub struct InterfaceSettingsPanel {
    id: ElementId,
    colors: bool,
}

impl InterfaceSettingsPanel {
    /// `id` names the panel's controls; two panels in one window need
    /// different ids.
    pub fn new(id: impl Into<ElementId>) -> Self {
        InterfaceSettingsPanel {
            id: id.into(),
            colors: true,
        }
    }

    /// Leave out the seven color rows and keep the theme choice, for a
    /// short panel.
    pub fn without_colors(mut self) -> Self {
        self.colors = false;
        self
    }
}

/// A row with its label on the left and a control on the right.
fn labeled(label: &'static str, control: impl IntoElement, cx: &App) -> Div {
    let s = theme::sizes(cx);
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(s.space_l)
        .h(s.control_h)
        .child(widgets::field_label(label, cx))
        .child(control)
}

/// The scale row: step down, the percentage (a click resets it), step up.
fn scale_row(id: &ElementId, scale: f32, cx: &App) -> Div {
    let p = pal(cx);
    let s = theme::sizes(cx);
    // the round buttons follow the density as well as the scale
    let button = theme::tokens(cx).metrics.button_h;
    let child =
        |name: &'static str| ElementId::NamedChild(std::sync::Arc::new(id.clone()), name.into());
    let at_default = (scale - 1.0).abs() < SCALE_EPSILON;
    let readout = div()
        .id(child("scale-reset"))
        .debug_selector(|| SCALE_READOUT.to_string())
        .w(theme::scaled(58.0, cx))
        .h(s.field_h)
        .flex()
        .items_center()
        .justify_center()
        .skin(Skin::new(s.r_control).hover(p.chip_hover), cx)
        .font_family(theme::FONT_MONO)
        .text_size(pt(theme::TEXT_BODY, cx))
        .text_color(if at_default { p.ink_2 } else { p.ink })
        .cursor_pointer()
        .child(scale_text(scale))
        .mark(
            Mark::button("Scale")
                .value(scale_text(scale))
                .numeric((f64::from(scale) * 1e6).round() / 1e6),
        )
        .on_click(|_, _, cx| change(cx, |s| s.scale = 1.0));
    let stepper = div()
        .flex()
        .items_center()
        .gap(s.space_xs)
        .child(widgets::icon_button(
            child("scale-down"),
            Glyph::Minus,
            button,
            ButtonLook::Chip,
            |_, cx| change(cx, |s| *s = s.zoomed_out()),
            cx,
        ))
        .child(readout)
        .child(widgets::icon_button(
            child("scale-up"),
            Glyph::Plus,
            button,
            ButtonLook::Chip,
            |_, cx| change(cx, |s| *s = s.zoomed_in()),
            cx,
        ));
    labeled("Interface scale", stepper, cx)
}

impl RenderOnce for InterfaceSettingsPanel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let s = get(cx);
        let id = self.id;
        let child = |name: &'static str| {
            ElementId::NamedChild(std::sync::Arc::new(id.clone()), name.into())
        };

        // colors changed by hand are no theme: the box then says so
        let mut themes: Vec<String> = ThemePreset::ALL.iter().map(|t| t.name().into()).collect();
        let chosen = match s.theme() {
            Some(theme) => ThemePreset::ALL
                .iter()
                .position(|&t| t == theme)
                .unwrap_or(0),
            None => {
                themes.push("Custom".into());
                themes.len() - 1
            }
        };
        let theme_row = widgets::choice_row(
            child("theme"),
            "Theme",
            chosen,
            &themes,
            |i, _, cx| {
                if let Some(&preset) = ThemePreset::ALL.get(i) {
                    change(cx, |s| s.colors = preset.colors());
                }
            },
            cx,
        );

        let colors = self.colors.then(|| {
            div().flex().flex_col().children(UiRole::ALL.map(|role| {
                labeled(
                    role.label(),
                    color_swatch(
                        ElementId::NamedChild(std::sync::Arc::new(id.clone()), role.key().into()),
                        s.colors.get(role),
                        move |rgb, _, cx| change(cx, |s| s.colors.set(role, rgb)),
                    ),
                    cx,
                )
            }))
        });

        let opacity = SliderRow::new(
            child("opacity"),
            "Glass opacity",
            f64::from(s.glass_opacity),
            SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0))
                .with_default(f64::from(theme::DEFAULT_GLASS_OPACITY))
                .strict(),
        )
        .on_change(|e, _, cx| change(cx, |s| s.glass_opacity = e.value as f32));
        let blur = SliderRow::new(
            child("blur"),
            "Glass blur",
            f64::from(s.blur_radius),
            SliderSpec::new(0.0, 40.0, |v| format!("{v:.0} pt"))
                .with_default(f64::from(theme::DEFAULT_BLUR_RADIUS))
                .limits(0.0, f64::from(theme::MAX_BLUR_RADIUS)),
        )
        .on_change(|e, _, cx| change(cx, |s| s.blur_radius = e.value as f32));

        let density = labeled(
            "Density",
            div().debug_selector(|| DENSITY_SWITCH.to_string()).child(
                Segmented::new(
                    child("density"),
                    s.density,
                    &Density::ALL.map(|d| (d, d.label())),
                )
                .compact()
                // a little under the row, like a number chip
                .height(theme::tokens(cx).metrics.field_h)
                .on_change(|density, _, cx| change(cx, |s| s.density = density)),
            ),
            cx,
        );

        let is_default = s == InterfaceSettings::default();
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(widgets::eyebrow("Scale", cx))
            .child(scale_row(&id, s.scale, cx))
            .child(widgets::caption(
                format!("{0} + and {0} - step it, {0} 0 resets it.", zoom_modifier()),
                cx,
            ))
            .child(density)
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("Colors", cx))
            .child(theme_row)
            .children(colors)
            .child(widgets::hairline(cx))
            .child(widgets::eyebrow("Glass", cx))
            .child(opacity)
            .child(blur)
            .child(widgets::hairline(cx))
            .child(
                div().flex().justify_end().child(
                    widgets::chip_button(
                        child("reset"),
                        "Reset to defaults",
                        |_, cx| change(cx, |s| *s = InterfaceSettings::default()),
                        cx,
                    )
                    .opacity(if is_default { 0.5 } else { 1.0 }),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob import brings its own `test` macro; use the built-in one
    use core::prelude::v1::test;

    #[test]
    fn the_scale_steps_through_its_stops_and_ends_at_the_bounds() {
        let mut s = InterfaceSettings::default();
        let mut seen = vec![s.scale];
        for _ in 0..5 {
            s = s.zoomed_in();
            seen.push(s.scale);
        }
        assert_eq!(seen, [1.0, 1.1, 1.25, 1.5, 1.75, 2.0]);
        assert_eq!(s.zoomed_in().scale, 2.0, "it stops at the top");
        for stop in SCALE_STOPS.into_iter().rev().skip(1) {
            s = s.zoomed_out();
            assert_eq!(s.scale, stop);
        }
        assert_eq!(s.zoomed_out().scale, theme::TEXT_SCALE_MIN);
        assert_eq!(SCALE_STOPS[0], theme::TEXT_SCALE_MIN);
        assert_eq!(SCALE_STOPS[SCALE_STOPS.len() - 1], theme::TEXT_SCALE_MAX);
    }

    #[test]
    fn a_scale_between_stops_steps_to_its_neighbors() {
        let s = InterfaceSettings {
            scale: 1.17,
            ..Default::default()
        };
        assert_eq!(s.zoomed_in().scale, 1.25);
        assert_eq!(s.zoomed_out().scale, 1.1);
        // out of range or not a number: stepped from the clamped scale
        let wild = InterfaceSettings {
            scale: 9.0,
            ..Default::default()
        };
        assert_eq!(wild.zoomed_out().scale, 1.75);
        let nan = InterfaceSettings {
            scale: f32::NAN,
            ..Default::default()
        };
        assert_eq!(nan.zoomed_in().scale, 1.1);
    }

    #[test]
    fn settings_normalize_out_of_range_values() {
        let s = InterfaceSettings {
            glass_opacity: -2.0,
            blur_radius: 900.0,
            scale: f32::INFINITY,
            ..Default::default()
        }
        .normalized();
        assert_eq!(s.glass_opacity, 0.0);
        assert_eq!(s.blur_radius, theme::MAX_BLUR_RADIUS);
        assert_eq!(s.scale, 1.0);
        let nan = InterfaceSettings {
            glass_opacity: f32::NAN,
            blur_radius: f32::NAN,
            ..Default::default()
        }
        .normalized();
        assert_eq!(nan.glass_opacity, theme::DEFAULT_GLASS_OPACITY);
        assert_eq!(nan.blur_radius, 0.0);
    }

    #[test]
    fn a_saved_line_reads_back_the_same() {
        let default = InterfaceSettings::default();
        assert_eq!(default.to_pref(), "1|scale=1 opacity=0.86 blur=18");
        assert_eq!(
            InterfaceSettings::from_pref(&default.to_pref()),
            Some(default)
        );

        let mut s = InterfaceSettings {
            colors: ThemePreset::Ember.colors(),
            glass_opacity: 0.35,
            blur_radius: 27.5,
            scale: 1.25,
            density: Density::Compact,
        };
        s.colors.set(UiRole::Danger, [0x12, 0xAB, 0xEF]);
        let line = s.to_pref();
        assert!(line.contains(" danger=12ABEF"), "{line}");
        assert!(line.contains(" accent=FF9D5C"), "{line}");
        assert!(line.contains(" density=compact"), "{line}");
        assert_eq!(InterfaceSettings::from_pref(&line), Some(s));
        assert_eq!(s.theme(), None, "one color off a theme is custom");
        let kelp = InterfaceSettings {
            colors: ThemePreset::Kelp.colors(),
            ..Default::default()
        };
        assert_eq!(
            InterfaceSettings::from_pref(&kelp.to_pref()).and_then(|s| s.theme()),
            Some(ThemePreset::Kelp)
        );
    }

    #[test]
    fn the_density_is_saved_only_when_it_is_not_the_design() {
        let compact = InterfaceSettings {
            density: Density::Compact,
            ..Default::default()
        };
        assert_eq!(
            compact.to_pref(),
            "1|scale=1 opacity=0.86 blur=18 density=compact"
        );
        assert_eq!(
            InterfaceSettings::from_pref(&compact.to_pref()),
            Some(compact)
        );
        // a line from before the density reads as comfortable, and a
        // density this version does not know is skipped
        for line in ["1|scale=1.1", "1|scale=1.1 density=airy", "1|density=7"] {
            let s = InterfaceSettings::from_pref(line).expect("the tag is there");
            assert_eq!(s.density, Density::Comfortable, "{line}");
        }
        let s = InterfaceSettings::from_pref("1|density=comfortable").expect("tagged");
        assert_eq!(s, InterfaceSettings::default());
    }

    #[test]
    fn settings_write_the_density_and_keep_metrics_of_the_apps_own() {
        let mut tokens = Tokens::default();
        let mut s = InterfaceSettings::of(&tokens);
        assert_eq!(s, InterfaceSettings::default());
        s.density = Density::Compact;
        s.scale = 1.5;
        s.write(&mut tokens);
        assert_eq!(tokens.metrics, theme::Metrics::COMPACT);
        assert_eq!(tokens.text_scale, 1.5);
        assert_eq!(InterfaceSettings::of(&tokens), s);
        // metrics the app set itself outlive a change of scale...
        tokens.metrics.row_h = 20.0;
        let own = tokens.metrics;
        let mut s = InterfaceSettings::of(&tokens);
        assert_eq!(s.density, Density::Compact);
        s.scale = 1.0;
        s.write(&mut tokens);
        assert_eq!(tokens.metrics, own);
        // ...and give way when the user picks the other density
        s.density = Density::Comfortable;
        s.write(&mut tokens);
        assert_eq!(tokens.metrics, theme::Metrics::COMFORTABLE);
    }

    #[test]
    fn a_damaged_line_keeps_what_it_can() {
        assert_eq!(InterfaceSettings::from_pref(""), None);
        assert_eq!(InterfaceSettings::from_pref("scale=1.1"), None, "no tag");
        assert_eq!(InterfaceSettings::from_pref("2|scale=1.1"), None);
        // an empty line under the tag is the defaults
        assert_eq!(
            InterfaceSettings::from_pref(" 1| "),
            Some(InterfaceSettings::default())
        );
        let s = InterfaceSettings::from_pref(
            "1|scale=abc opacity=7 blur=NaN accent=12 text=GGGGGG muted=0A0B0C later=1 junk",
        )
        .expect("the tag is there");
        assert_eq!(s.scale, 1.0, "not a number: the default");
        assert_eq!(s.glass_opacity, 1.0, "clamped");
        assert_eq!(s.blur_radius, theme::DEFAULT_BLUR_RADIUS);
        assert_eq!(
            s.colors.changed().collect::<Vec<_>>(),
            [(UiRole::Muted, [0x0A, 0x0B, 0x0C])],
            "bad colors and unknown names are skipped"
        );
    }

    #[test]
    fn percentages_round_to_whole_numbers() {
        assert_eq!(scale_text(1.0), "100%");
        assert_eq!(scale_text(1.25), "125%");
        assert_eq!(scale_text(0.75), "75%");
    }
}
