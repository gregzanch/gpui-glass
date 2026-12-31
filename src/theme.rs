//! Design tokens: every color, radius, type size and spacing the views
//! use, as gpui colors and lengths.
//!
//! The live look has one home: [`Tokens`], kept as a gpui global. Views
//! read it through the app context ([`pal`], [`accent`], [`pt`],
//! [`sizes`], [`tokens`]) and never hard-code a color or a size;
//! [`update`] is the one way to change it, and it points gpui-component's
//! theme at the same tokens and redraws, so stock components match.
//! [`install`] loads the Geist fonts and starts the tokens at the
//! design's look.
//!
//! Sizes come in two steps. [`Metrics`] is the table of spacing steps and
//! control sizes in design points, one table per [`Density`]
//! (comfortable, the design's own, or compact for panels with many
//! rows). [`sizes`] hands a view that table at the interface scale as
//! gpui lengths ([`Sizes`]), so a row built from it grows with the scale
//! and tightens with the density like the crate's own rows do:
//!
//! ```no_run
//! use gpui_glass::theme::{self, pal, pt};
//! use gpui_kit::*;
//!
//! fn title(text: &'static str, cx: &App) -> Div {
//!     div()
//!         .text_size(pt(theme::TEXT_TITLE, cx))
//!         .text_color(pal(cx).ink)
//!         .child(text)
//! }
//!
//! /// A label and a value on one line, as tall as the crate's rows.
//! fn readout(label: &'static str, value: String, cx: &App) -> Div {
//!     let s = theme::sizes(cx);
//!     div()
//!         .h(s.row_h)
//!         .flex()
//!         .items_center()
//!         .justify_between()
//!         .gap(s.space_m)
//!         .child(label)
//!         .child(value)
//! }
//!
//! fn pack_it_tight(cx: &mut App) {
//!     theme::update(cx, |t| t.metrics = theme::Density::Compact.metrics());
//! }
//!
//! fn dim_the_glass(cx: &mut App) {
//!     theme::update(cx, |t| t.glass_opacity = 0.5);
//! }
//! ```

use std::borrow::Cow;

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{px, App, Global, Hsla, Pixels, Rgba};

pub use super::corners::CornerStyle;

/// sRGB color with straight alpha from bytes.
pub const fn rgba8(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a as f32 / 255.0,
    }
}

/// Opaque sRGB color from bytes.
pub const fn rgb8(r: u8, g: u8, b: u8) -> Rgba {
    rgba8(r, g, b, 255)
}

/// White at a CSS-style alpha fraction.
pub const fn white(alpha: f32) -> Rgba {
    Rgba {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: alpha,
    }
}

/// Black at a CSS-style alpha fraction.
pub const fn black(alpha: f32) -> Rgba {
    Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: alpha,
    }
}

// Layout (points)
/// Gap between panels and the window edge.
pub const EDGE: f32 = 14.0;
/// Top of the panel area, below the top bar.
pub const PANEL_TOP: f32 = 58.0;
/// Gap between neighboring panels.
pub const GAP: f32 = 10.0;
/// Panel corner radius.
pub const R_PANEL: f32 = 16.0;
/// Card corner radius.
pub const R_CARD: f32 = 12.0;
/// Popup and menu corner radius.
pub const R_MENU: f32 = 12.0;
/// Panel inner padding.
pub const PANEL_PAD: f32 = 14.0;
/// Side card inner padding.
pub const SIDE_PAD: f32 = 14.0;
/// Every state change eases over this long, in seconds.
pub const EASE_S: f32 = 0.15;
/// Letter spacing of uppercase eyebrows, in points at 11 px (.1em).
pub const CAP_SPACING: f32 = 1.1;

// Type sizes (points)
pub const TEXT_CAPTION: f32 = 11.0;
pub const TEXT_SMALL: f32 = 12.0;
pub const TEXT_BODY: f32 = 13.0;
pub const TEXT_TITLE: f32 = 15.0;

/// The body family (Geist, bundled).
pub const FONT: &str = "Geist";
/// The monospace family for values and readouts.
pub const FONT_MONO: &str = "Geist Mono";

/// Axis letters on transform fields: x red, y green, z blue, as the 3D
/// gizmo draws them.
pub const AXIS_COLORS: [Rgba; 3] = [
    rgb8(0xFF, 0x5A, 0x67),
    rgb8(0x5A, 0xD3, 0x6B),
    rgb8(0x5B, 0x95, 0xFF),
];

/// Default glass panel opacity, 0..1.
pub const DEFAULT_GLASS_OPACITY: f32 = 0.86;
/// Default backdrop blur radius behind the glass, in points.
pub const DEFAULT_BLUR_RADIUS: f32 = 18.0;

/// The largest backdrop blur radius the tokens hold, in points.
pub const MAX_BLUR_RADIUS: f32 = 64.0;

/// Default accent (#9D8CFF, lavender).
pub const DEFAULT_ACCENT: Rgba = rgb8(0x9D, 0x8C, 0xFF);

/// Every color token of a palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Glass panel fill before opacity.
    pub glass_rgb: Rgba,
    /// Window background behind everything.
    pub ground: Rgba,
    /// 1 px edge of glass panels.
    pub glass_stroke: Rgba,
    /// Chip and control fill, and on hover.
    pub chip: Rgba,
    pub chip_hover: Rgba,
    /// Segmented-control and slider track.
    pub track: Rgba,
    /// The chosen item of a segmented control or tab strip.
    pub segment_on: Rgba,
    /// Quiet pill fill.
    pub quiet: Rgba,
    /// Row separators.
    pub hairline: Rgba,
    /// Travel and progress bar track.
    pub bar_track: Rgba,
    /// Switch track when off.
    pub switch_off: Rgba,
    /// Chips floating over the scene (#16181C @ 85%) and their edge.
    pub float_chip: Rgba,
    pub float_chip_stroke: Rgba,
    /// Panel drop shadow.
    pub shadow: Rgba,
    /// Primary text.
    pub ink: Rgba,
    /// Secondary text (row labels).
    pub ink_2: Rgba,
    /// Icon strokes.
    pub icon: Rgba,
    /// Captions and labels.
    pub muted: Rgba,
    /// Least important text.
    pub faint: Rgba,
    pub pure_white: Rgba,
    /// Secondary signal: a second trace, a spectrum.
    pub blue: Rgba,
    pub blue_fill: Rgba,
    /// Live / OK status.
    pub live: Rgba,
    pub live_soft: Rgba,
    pub warn: Rgba,
    /// Danger, record and stop.
    pub danger: Rgba,
    pub danger_soft: Rgba,
    pub danger_hover: Rgba,
    pub danger_ink: Rgba,
    /// Plot grid, zero line, markers.
    pub graticule: Rgba,
    pub zero_line: Rgba,
    pub target_line: Rgba,
    pub trigger_line: Rgba,
    pub hold_line: Rgba,
    /// Inset plot well.
    pub plot_bg: Rgba,
    pub tick: Rgba,
    pub tick_major: Rgba,
}

impl Palette {
    /// The design's dark palette.
    pub const DARK: Palette = Palette {
        glass_rgb: rgb8(0x16, 0x18, 0x20),
        ground: rgb8(0x07, 0x08, 0x0C),
        glass_stroke: white(0.09),
        chip: white(0.06),
        chip_hover: white(0.12),
        track: white(0.06),
        segment_on: white(0.14),
        quiet: white(0.08),
        hairline: white(0.06),
        bar_track: white(0.10),
        switch_off: white(0.12),
        float_chip: rgba8(0x16, 0x18, 0x20, 217),
        float_chip_stroke: white(0.08),
        shadow: black(0.45),
        ink: rgb8(0xEE, 0xF0, 0xF6),
        ink_2: rgb8(0xB9, 0xBF, 0xD0),
        icon: rgb8(0xD4, 0xD8, 0xE4),
        muted: rgb8(0x8F, 0x95, 0xA8),
        faint: rgb8(0x70, 0x76, 0x8A),
        pure_white: rgb8(0xFF, 0xFF, 0xFF),
        blue: rgb8(0x7F, 0xAE, 0xFF),
        blue_fill: rgb8(0x4C, 0x8D, 0xFF),
        live: rgb8(0x3D, 0xDC, 0x97),
        live_soft: rgba8(0x3D, 0xDC, 0x97, 41),
        warn: rgb8(0xFF, 0xD8, 0x4A),
        danger: rgb8(0xFF, 0x5A, 0x5F),
        danger_soft: rgba8(0xFF, 0x5A, 0x5F, 41),
        danger_hover: rgba8(0xFF, 0x5A, 0x5F, 66),
        danger_ink: rgb8(0xFF, 0xB3, 0xB5),
        graticule: white(0.045),
        zero_line: white(0.10),
        target_line: white(0.55),
        trigger_line: white(0.22),
        hold_line: white(0.35),
        plot_bg: rgba8(0, 0, 0, 56),
        tick: white(0.22),
        tick_major: white(0.55),
    };
}

/// A color of the interface the user can set in Settings > Interface.
/// Each role sets one or more palette tokens; a token's alpha stays the
/// design's, so a tinted fill or soft danger keeps its strength.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiRole {
    Accent,
    Panel,
    Background,
    Text,
    SecondaryText,
    Muted,
    Danger,
}

impl UiRole {
    pub const ALL: [UiRole; 7] = [
        UiRole::Accent,
        UiRole::Panel,
        UiRole::Background,
        UiRole::Text,
        UiRole::SecondaryText,
        UiRole::Muted,
        UiRole::Danger,
    ];

    /// The role's name in `settings.txt` (after `ui_color_`).
    pub const fn key(self) -> &'static str {
        match self {
            UiRole::Accent => "accent",
            UiRole::Panel => "panel",
            UiRole::Background => "background",
            UiRole::Text => "text",
            UiRole::SecondaryText => "secondary_text",
            UiRole::Muted => "muted",
            UiRole::Danger => "danger",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            UiRole::Accent => "Accent",
            UiRole::Panel => "Panels",
            UiRole::Background => "Background",
            UiRole::Text => "Text",
            UiRole::SecondaryText => "Secondary text",
            UiRole::Muted => "Captions",
            UiRole::Danger => "Danger and record",
        }
    }

    pub fn from_key(key: &str) -> Option<UiRole> {
        Self::ALL.into_iter().find(|r| r.key() == key)
    }

    /// The design's color for the role.
    pub fn default_rgb(self) -> [u8; 3] {
        let p = Palette::DARK;
        rgb_bytes(match self {
            UiRole::Accent => DEFAULT_ACCENT,
            UiRole::Panel => p.glass_rgb,
            UiRole::Background => p.ground,
            UiRole::Text => p.ink,
            UiRole::SecondaryText => p.ink_2,
            UiRole::Muted => p.muted,
            UiRole::Danger => p.danger,
        })
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// `c` as sRGB bytes, ignoring alpha.
fn rgb_bytes(c: Rgba) -> [u8; 3] {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [b(c.r), b(c.g), b(c.b)]
}

/// `c` with its color replaced by `rgb`, keeping its alpha.
fn recolor(c: Rgba, rgb: [u8; 3]) -> Rgba {
    Rgba {
        a: c.a,
        ..rgb8(rgb[0], rgb[1], rgb[2])
    }
}

/// The user's interface colors, one per [`UiRole`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiColors([[u8; 3]; UiRole::ALL.len()]);

impl Default for UiColors {
    fn default() -> Self {
        UiColors(UiRole::ALL.map(UiRole::default_rgb))
    }
}

impl UiColors {
    pub fn get(&self, role: UiRole) -> [u8; 3] {
        self.0[role.index()]
    }

    pub fn set(&mut self, role: UiRole, rgb: [u8; 3]) {
        self.0[role.index()] = rgb;
    }

    /// The colors `tokens` draw with, one per role: what
    /// [`palette`](Self::palette) laid over the design, read back.
    pub fn of(tokens: &Tokens) -> UiColors {
        let p = &tokens.palette;
        UiColors(UiRole::ALL.map(|role| {
            rgb_bytes(match role {
                UiRole::Accent => tokens.accent,
                UiRole::Panel => p.glass_rgb,
                UiRole::Background => p.ground,
                UiRole::Text => p.ink,
                UiRole::SecondaryText => p.ink_2,
                UiRole::Muted => p.muted,
                UiRole::Danger => p.danger,
            })
        }))
    }

    /// The roles changed from the design's colors.
    pub fn changed(&self) -> impl Iterator<Item = (UiRole, [u8; 3])> + '_ {
        UiRole::ALL
            .into_iter()
            .map(|r| (r, self.get(r)))
            .filter(|&(r, c)| c != r.default_rgb())
    }

    /// The dark palette and accent with these colors laid over it.
    /// A role left at its default leaves its tokens exactly as designed
    /// (the icon tint, say, is its own shade until secondary text is set).
    pub fn palette(&self) -> (Palette, Rgba) {
        let mut p = Palette::DARK;
        let mut accent = DEFAULT_ACCENT;
        for (role, rgb) in self.changed() {
            let tokens: &mut [&mut Rgba] = match role {
                UiRole::Accent => {
                    accent = rgb8(rgb[0], rgb[1], rgb[2]);
                    continue;
                }
                UiRole::Panel => &mut [&mut p.glass_rgb, &mut p.float_chip],
                UiRole::Background => &mut [&mut p.ground],
                UiRole::Text => &mut [&mut p.ink],
                UiRole::SecondaryText => &mut [&mut p.ink_2, &mut p.icon],
                UiRole::Muted => &mut [&mut p.muted],
                UiRole::Danger => &mut [&mut p.danger, &mut p.danger_soft, &mut p.danger_hover],
            };
            for t in tokens.iter_mut() {
                **t = recolor(**t, rgb);
            }
        }
        (p, accent)
    }
}

/// A named set of interface colors, picked in one click in Settings >
/// Interface. A theme only sets the seven [`UiRole`] colors, so each one
/// can still be changed afterwards; every theme is dark, because the
/// palette's fills and edges are white at low alpha over the panel color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemePreset {
    /// The design's own colors: lavender on blue-black.
    Midnight,
    /// Cyan on deep blue.
    DeepSea,
    /// Green on dark teal.
    Kelp,
    /// Orange on warm brown-black.
    Ember,
    /// Soft blue on neutral gray.
    Graphite,
}

impl ThemePreset {
    pub const ALL: [ThemePreset; 5] = [
        ThemePreset::Midnight,
        ThemePreset::DeepSea,
        ThemePreset::Kelp,
        ThemePreset::Ember,
        ThemePreset::Graphite,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            ThemePreset::Midnight => "Midnight",
            ThemePreset::DeepSea => "Deep Sea",
            ThemePreset::Kelp => "Kelp",
            ThemePreset::Ember => "Ember",
            ThemePreset::Graphite => "Graphite",
        }
    }

    /// The theme's colors, one per role in [`UiRole::ALL`] order: accent,
    /// panels, background, text, secondary text, captions, danger.
    pub fn colors(self) -> UiColors {
        let hex = |v: u32| [(v >> 16) as u8, (v >> 8) as u8, v as u8];
        let roles: [u32; 7] = match self {
            ThemePreset::Midnight => return UiColors::default(),
            ThemePreset::DeepSea => [
                0x4FD1E0, 0x0F1C28, 0x050B12, 0xE8F3F8, 0xB1C6D3, 0x8097A7, 0xFF5A5F,
            ],
            ThemePreset::Kelp => [
                0x5FE0A0, 0x14201B, 0x060B09, 0xEAF5EF, 0xB5CCC0, 0x869E92, 0xFF5A5F,
            ],
            ThemePreset::Ember => [
                0xFF9D5C, 0x211A18, 0x0C0908, 0xF7EFEA, 0xD3C3BA, 0xA39288, 0xFF5A5F,
            ],
            ThemePreset::Graphite => [
                0x8AB4F8, 0x1C1C1F, 0x0A0A0B, 0xF2F2F3, 0xC2C2C7, 0x92929A, 0xFF5A5F,
            ],
        };
        UiColors(roles.map(hex))
    }

    /// The theme these colors are, if they are one's exactly.
    pub fn matching(colors: &UiColors) -> Option<ThemePreset> {
        Self::ALL.into_iter().find(|t| t.colors() == *colors)
    }
}

/// How tightly the interface is packed. Text keeps its size; the rows,
/// the controls and the gaps between them change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    /// The design's own spacing.
    #[default]
    Comfortable,
    /// Shorter rows, smaller controls and tighter gaps, for panels with
    /// many rows.
    Compact,
}

impl Density {
    pub const ALL: [Density; 2] = [Density::Comfortable, Density::Compact];

    /// The density's name in a saved settings line.
    pub const fn key(self) -> &'static str {
        match self {
            Density::Comfortable => "comfortable",
            Density::Compact => "compact",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Density::Comfortable => "Comfortable",
            Density::Compact => "Compact",
        }
    }

    pub fn from_key(key: &str) -> Option<Density> {
        Self::ALL.into_iter().find(|d| d.key() == key)
    }

    /// The density's spacing and control sizes.
    pub const fn metrics(self) -> Metrics {
        match self {
            Density::Comfortable => Metrics::COMFORTABLE,
            Density::Compact => Metrics::COMPACT,
        }
    }

    /// The density `metrics` are. Metrics an app set itself are neither
    /// table exactly; they count as the one whose rows are nearer in
    /// height.
    pub fn of(metrics: &Metrics) -> Density {
        let middle = (Metrics::COMFORTABLE.row_h + Metrics::COMPACT.row_h) / 2.0;
        if *metrics != Metrics::COMFORTABLE && metrics.row_h <= middle {
            Density::Compact
        } else {
            Density::Comfortable
        }
    }
}

/// Declares [`Metrics`] (design points) and [`Sizes`] (the same tokens as
/// gpui lengths) from one table: a token's name, then its comfortable and
/// its compact value.
macro_rules! metrics {
    ($( $(#[$doc:meta])* $name:ident: $comfortable:expr, $compact:expr; )*) => {
        /// Spacing steps and control sizes in design points: what they
        /// measure at an interface scale of 100%. [`Density::metrics`] is
        /// the table of each density; the live one is
        /// [`Tokens::metrics`], and an app may change any value there
        /// with [`update`]. Views draw with [`sizes`], which is this
        /// table at the interface scale.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Metrics {
            $( $(#[$doc])* pub $name: f32, )*
        }

        impl Metrics {
            /// The design's own spacing.
            pub const COMFORTABLE: Metrics = Metrics { $( $name: $comfortable, )* };
            /// Shorter rows, smaller controls and tighter gaps.
            pub const COMPACT: Metrics = Metrics { $( $name: $compact, )* };

            /// Every token's name, in the order declared.
            pub const NAMES: &'static [&'static str] = &[ $( stringify!($name), )* ];

            /// Every token's value, in the order of [`NAMES`](Self::NAMES).
            pub fn values(&self) -> Vec<f32> {
                vec![ $( self.$name, )* ]
            }

            /// These metrics with every value finite and not negative: a
            /// value that is not takes the comfortable one.
            pub fn clamped(self) -> Self {
                let ok = |v: f32, design: f32| if v.is_finite() && v >= 0.0 { v } else { design };
                Metrics { $( $name: ok(self.$name, $comfortable), )* }
            }

            /// The lengths to draw with at interface `scale`: each token
            /// times the scale, rounded to a whole point so edges stay
            /// sharp (and never under one point unless the token is 0).
            pub fn at(&self, scale: f32) -> Sizes {
                let len = |v: f32| {
                    let scaled = (v * scale).round();
                    px(if v > 0.0 { scaled.max(1.0) } else { 0.0 })
                };
                Sizes { $( $name: len(self.$name), )* }
            }
        }

        /// The [`Metrics`] at the interface scale, as gpui lengths: what a
        /// view draws with. Read them with [`sizes`].
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Sizes {
            $( $(#[$doc])* pub $name: Pixels, )*
        }
    };
}

metrics! {
    // Spacing steps, smallest first: gaps and paddings come from these.
    /// The smallest step: between the items of one grouped control (a
    /// segmented control, a tab strip) and around them.
    space_xxs: 2.0, 1.0;
    /// Between small buttons that sit together, and between a label and
    /// the box under it.
    space_xs: 4.0, 3.0;
    /// Between the rows of a form.
    space_s: 6.0, 4.0;
    /// Between the parts of one row: a label and its value, a title and
    /// its buttons.
    space_m: 8.0, 6.0;
    /// Between a label and the control beside it, and between the groups
    /// of a row.
    space_l: 10.0, 8.0;
    /// Between the sections of a panel: its header and its body.
    space_xl: 12.0, 8.0;

    // Padding inside containers and controls.
    /// Inside a glass panel or a section of the window, on every side.
    /// In the floating panel layout a panel's outer size is the
    /// layout's, so a smaller padding leaves more room for the content.
    panel_pad: 14.0, 10.0;
    /// Sideways inside a segmented control's items and a dropdown box.
    control_pad: 14.0, 10.0;
    /// Sideways inside a text button and a tab.
    button_pad: 12.0, 9.0;
    /// Sideways inside a number chip.
    field_pad: 8.0, 6.0;
    /// Above and below a tab's label.
    tab_pad_y: 5.0, 3.0;

    // Heights.
    /// A one-line row: a label and a switch.
    row_h: 30.0, 24.0;
    /// A full-size control: a dropdown box, a square tool button, and a
    /// row that holds one.
    control_h: 34.0, 26.0;
    /// An item of a segmented control.
    segment_h: 32.0, 24.0;
    /// A text button, a small round button, and a panel's title line.
    button_h: 28.0, 22.0;
    /// A number chip, and the square buttons in a panel's header.
    field_h: 26.0, 22.0;
    /// The line of a slider's label and value over its rail, and a line
    /// of a multi-line text box.
    label_h: 18.0, 16.0;
    /// The strip a slider's rail is drawn and pressed in.
    rail_h: 20.0, 16.0;
    /// Radius of a slider's handle.
    handle_r: 7.0, 6.0;
    /// The toolbar.
    toolbar_h: 44.0, 34.0;
    /// A color swatch.
    swatch: 28.0, 22.0;

    // Corner radii.
    /// Of a control: a number chip, a segmented item, a tab, a header
    /// button.
    r_control: 7.0, 6.0;
    /// Of what holds controls: a segmented control's track, a tool
    /// button.
    r_group: 9.0, 7.0;
}

impl Default for Metrics {
    /// The comfortable metrics, the design's own.
    fn default() -> Self {
        Metrics::COMFORTABLE
    }
}

/// The live look: the palette plus what the Settings panel changes. It is
/// a gpui global, the one place the look is kept; read it with [`tokens`]
/// and change it with [`update`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub palette: Palette,
    pub accent: Rgba,
    /// Glass panel opacity, 0..1.
    pub glass_opacity: f32,
    /// Backdrop blur radius in points (0 disables it).
    pub blur_radius: f32,
    /// Interface scale, `TEXT_SCALE_MIN..=TEXT_SCALE_MAX`: text
    /// ([`pt`]) and every size in [`sizes`] are multiplied by it.
    pub text_scale: f32,
    /// Spacing steps and control sizes in design points (at a scale of
    /// 100%): a [`Density`]'s table, or values of the app's own.
    pub metrics: Metrics,
    /// How corners are shaped: plain round ones, or squircles
    /// ([`corners`](crate::corners)).
    pub corners: CornerStyle,
}

impl Global for Tokens {}

/// The interface scale range. gpui has no window zoom outside tests, so
/// the scale is applied token by token: text, pane widths and every size
/// in [`sizes`] grow with it. Under the low end text is too small to
/// read; past the high end the panel layout's own fixed gaps look thin.
pub const TEXT_SCALE_MIN: f32 = 0.75;
pub const TEXT_SCALE_MAX: f32 = 2.0;

/// `v` clamped to the interface scale range (1 for NaN).
pub fn clamp_text_scale(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(TEXT_SCALE_MIN, TEXT_SCALE_MAX)
    } else {
        1.0
    }
}

/// `v` clamped to a glass opacity, 0..1 (the default for NaN).
pub fn clamp_glass_opacity(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        DEFAULT_GLASS_OPACITY
    }
}

/// `v` clamped to a blur radius, `0..=MAX_BLUR_RADIUS` points (0, no
/// blur, for NaN).
pub fn clamp_blur_radius(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, MAX_BLUR_RADIUS)
    } else {
        0.0
    }
}

impl Default for Tokens {
    fn default() -> Self {
        Tokens {
            palette: Palette::DARK,
            accent: DEFAULT_ACCENT,
            glass_opacity: DEFAULT_GLASS_OPACITY,
            blur_radius: DEFAULT_BLUR_RADIUS,
            text_scale: 1.0,
            metrics: Metrics::COMFORTABLE,
            corners: CornerStyle::ROUND,
        }
    }
}

impl Tokens {
    /// These tokens with the opacity, blur, scale, metrics and corners in
    /// range.
    pub fn clamped(mut self) -> Self {
        self.glass_opacity = clamp_glass_opacity(self.glass_opacity);
        self.blur_radius = clamp_blur_radius(self.blur_radius);
        self.text_scale = clamp_text_scale(self.text_scale);
        self.metrics = self.metrics.clamped();
        self.corners = self.corners.clamped();
        self
    }

    /// The density the metrics are ([`Density::of`]).
    pub fn density(&self) -> Density {
        Density::of(&self.metrics)
    }

    /// The metrics at the interface scale, as gpui lengths.
    pub fn sizes(&self) -> Sizes {
        self.metrics.at(self.text_scale)
    }

    /// A length of `v` design points at the interface scale, rounded to
    /// a whole point: for the one-off size no metric names (a fixed box
    /// width, an icon).
    pub fn scaled(&self, v: f32) -> Pixels {
        px((v * self.text_scale).round())
    }

    /// The outline of a focused text box, also kept on free-standing
    /// number boxes so their bounds show.
    pub fn ring(&self) -> Rgba {
        fade(self.accent, 0.6)
    }

    /// The color of an icon or a word drawn on the accent: the palette's
    /// dark ground on a light accent, white on a dark one.
    pub fn on_accent(&self) -> Rgba {
        // about where dark and white text contrast equally with the fill
        if luminance(self.accent) > 0.18 {
            self.palette.ground
        } else {
            self.palette.pure_white
        }
    }

    /// Fill and foreground for primary and split buttons, including icons and spinners.
    /// The default lavender gets a deeper purple fill for contrast with white labels.
    /// Other accents keep their configured color and contrasting foreground.
    pub fn primary_button_colors(&self) -> (Rgba, Rgba) {
        if self.accent == DEFAULT_ACCENT {
            (rgb8(0x70, 0x54, 0xD8), self.palette.pure_white)
        } else {
            (self.accent, self.on_accent())
        }
    }

    /// Glass panel fill at the opacity.
    pub fn glass_fill(&self) -> Rgba {
        Rgba {
            a: self.glass_opacity,
            ..self.palette.glass_rgb
        }
    }

    /// Text points, for gpui, at the interface scale.
    pub fn pt(&self, v: f32) -> Pixels {
        px(v * self.text_scale)
    }
}

/// A copy of the live tokens: the design's look until something sets them.
pub fn tokens(cx: &App) -> Tokens {
    cx.try_global::<Tokens>().copied().unwrap_or_default()
}

/// Change the live tokens. The opacity, blur, scale, metrics and corners
/// are clamped, then gpui-component's theme is pointed at the result and
/// every window is redrawn. A change that leaves the tokens as they were
/// does nothing, so `cx.observe_global::<Tokens>(..)` hears only real
/// changes.
pub fn update(cx: &mut App, f: impl FnOnce(&mut Tokens)) {
    let before = tokens(cx);
    let mut after = before;
    f(&mut after);
    let after = after.clamped();
    if after == before && cx.has_global::<Tokens>() {
        return;
    }
    cx.set_global(after);
    apply_component_theme(cx);
    cx.refresh_windows();
}

/// The live palette.
pub fn pal(cx: &App) -> Palette {
    tokens(cx).palette
}

/// The live accent.
pub fn accent(cx: &App) -> Rgba {
    tokens(cx).accent
}

/// The outline of a focused text box, also kept on free-standing number
/// boxes so their bounds show.
pub fn ring(cx: &App) -> Rgba {
    tokens(cx).ring()
}

/// The color of an icon or a word drawn on the accent: the palette's dark
/// ground on a light accent, white on a dark one.
pub fn on_accent(cx: &App) -> Rgba {
    tokens(cx).on_accent()
}

/// WCAG relative luminance of `c`, 0 (black) to 1 (white), ignoring alpha.
pub fn luminance(c: Rgba) -> f32 {
    let lin = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// `c` with its alpha multiplied by `k`.
pub fn fade(c: Rgba, k: f32) -> Rgba {
    Rgba {
        a: c.a * k.clamp(0.0, 1.0),
        ..c
    }
}

/// Glass panel fill at the live opacity.
pub fn glass_fill(cx: &App) -> Rgba {
    tokens(cx).glass_fill()
}

/// Text points, for gpui, at the interface scale.
pub fn pt(v: f32, cx: &App) -> Pixels {
    tokens(cx).pt(v)
}

/// The live spacing steps and control sizes at the interface scale, as
/// gpui lengths: `div().h(sizes(cx).row_h)`. They follow the density and
/// the scale, so nothing built from them needs either.
pub fn sizes(cx: &App) -> Sizes {
    tokens(cx).sizes()
}

/// The radius drawn where the design says `radius`, for a box that stays
/// round-cornered beside squircles: the live corners' scale is applied to
/// it. An element with a fill or an edge takes a
/// [`Skin`](crate::corners::Skin) instead.
pub fn corner_radius(radius: Pixels, cx: &App) -> Pixels {
    tokens(cx).corners.radius(radius)
}

/// The live density.
pub fn density(cx: &App) -> Density {
    tokens(cx).density()
}

/// A length of `v` design points at the interface scale, rounded to a
/// whole point: for the one-off size no metric names.
pub fn scaled(v: f32, cx: &App) -> Pixels {
    tokens(cx).scaled(v)
}

/// The bundled faces: every weight the design uses, and the bold and
/// italic ones that styled text needs. gpui does not slant or thicken a
/// face that is missing: it draws the nearest one there is.
const FACES: [(&str, &[u8]); 11] = [
    (
        "Geist-Light",
        include_bytes!("../assets/fonts/Geist-Light.ttf"),
    ),
    (
        "Geist-Regular",
        include_bytes!("../assets/fonts/Geist-Regular.ttf"),
    ),
    (
        "Geist-Medium",
        include_bytes!("../assets/fonts/Geist-Medium.ttf"),
    ),
    (
        "Geist-SemiBold",
        include_bytes!("../assets/fonts/Geist-SemiBold.ttf"),
    ),
    (
        "Geist-Bold",
        include_bytes!("../assets/fonts/Geist-Bold.ttf"),
    ),
    (
        "Geist-Italic",
        include_bytes!("../assets/fonts/Geist-Italic.ttf"),
    ),
    (
        "Geist-BoldItalic",
        include_bytes!("../assets/fonts/Geist-BoldItalic.ttf"),
    ),
    (
        "GeistMono-Regular",
        include_bytes!("../assets/fonts/GeistMono-Regular.ttf"),
    ),
    (
        "GeistMono-Bold",
        include_bytes!("../assets/fonts/GeistMono-Bold.ttf"),
    ),
    (
        "GeistMono-Italic",
        include_bytes!("../assets/fonts/GeistMono-Italic.ttf"),
    ),
    (
        "GeistMono-BoldItalic",
        include_bytes!("../assets/fonts/GeistMono-BoldItalic.ttf"),
    ),
];

/// The bundled faces as font files, for what reads their outlines.
pub(crate) fn face_files() -> impl Iterator<Item = &'static [u8]> {
    FACES.iter().map(|(_, bytes)| *bytes)
}

/// Load the bundled fonts, start the tokens at the design's look (tokens
/// set before this call are kept) and make gpui-component's theme follow
/// them. Call once at startup, after `gpui_kit::init`.
pub fn install(cx: &mut App) {
    let fonts = FACES
        .iter()
        .map(|(_, bytes)| Cow::Borrowed(*bytes))
        .collect();
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        eprintln!("could not load the Geist fonts: {e}");
    }
    Theme::change(ThemeMode::Dark, None, cx);
    let start = tokens(cx).clamped();
    cx.set_global(start);
    apply_component_theme(cx);
}

/// Point gpui-component's theme at the tokens. [`update`] and [`install`]
/// do this; an app calls it only after it has changed gpui-component's
/// theme itself (its mode, say).
pub fn apply_component_theme(cx: &mut App) {
    let t = tokens(cx);
    let p = t.palette;
    let h = |c: Rgba| -> Hsla { c.into() };
    let glass = h(t.glass_fill());
    Theme::update(cx, |th| {
        th.font_family = FONT.into();
        th.mono_font_family = FONT_MONO.into();
        // the component Root sets the window's rem size from this, so
        // component text follows the interface scale
        let scale = t.text_scale;
        th.font_size = px(TEXT_BODY * scale);
        th.mono_font_size = px(TEXT_BODY * scale);
        th.radius = px(10.0);
        th.radius_lg = px(R_MENU);
        th.window_radius = px(super::window_frame::RADIUS);
        th.shadow = true;
        let c = &mut th.colors;
        c.background = h(p.ground);
        c.foreground = h(p.ink);
        c.border = h(p.glass_stroke);
        c.input = h(p.chip_hover);
        c.ring = h(t.ring());
        c.caret = h(t.accent);
        c.selection = h(fade(t.accent, 0.35));
        c.muted = h(p.chip);
        c.muted_foreground = h(p.muted);
        c.accent = h(p.chip_hover);
        c.accent_foreground = h(p.ink);
        c.primary = h(p.pure_white);
        c.primary_hover = h(p.ink);
        c.primary_active = h(p.ink_2);
        c.primary_foreground = h(p.ground);
        c.secondary = h(p.chip);
        c.secondary_hover = h(p.chip_hover);
        c.secondary_active = h(p.quiet);
        c.secondary_foreground = h(p.ink);
        c.danger = h(p.danger);
        c.danger_foreground = h(p.danger_ink);
        c.warning = h(p.warn);
        c.success = h(p.live);
        c.info = h(p.blue);
        c.popover = glass;
        c.popover_foreground = h(p.ink);
        c.list = glass;
        c.list_hover = h(p.chip);
        c.list_active = h(p.chip_hover);
        c.list_active_border = h(p.glass_stroke);
        c.slider_bar = h(t.accent);
        c.slider_thumb = h(p.ink);
        c.switch = h(p.switch_off);
        c.switch_thumb = h(p.pure_white);
        c.tab_bar = h(p.track);
        c.tab = h(p.track);
        c.tab_active = h(p.pure_white);
        c.tab_active_foreground = h(p.ground);
        c.tab_foreground = h(p.ink_2);
        c.scrollbar = h(black(0.0));
        c.scrollbar_thumb = h(white(0.18));
        c.scrollbar_thumb_hover = h(white(0.3));
        c.link = h(t.accent);
        c.chart_1 = h(t.accent);
        c.chart_2 = h(p.blue);
        c.chart_grid = h(p.graticule);
        c.overlay = h(black(0.4));
        c.window_border = h(p.glass_stroke);
        c.title_bar = h(p.ground);
        c.title_bar_border = h(p.hairline);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_clamp_out_of_range_settings() {
        let wild = Tokens {
            glass_opacity: 3.0,
            blur_radius: f32::NAN,
            text_scale: 9.0,
            ..Tokens::default()
        }
        .clamped();
        assert_eq!(wild.glass_opacity, 1.0);
        assert_eq!(wild.blur_radius, 0.0);
        assert_eq!(wild.text_scale, TEXT_SCALE_MAX);
        assert_eq!(wild.metrics, Metrics::COMFORTABLE);
        assert_eq!(clamp_text_scale(0.1), TEXT_SCALE_MIN);
        assert_eq!(clamp_text_scale(f32::NAN), 1.0);
        assert_eq!(Tokens::default().clamped(), Tokens::default());
        assert_eq!(Tokens::default().glass_fill().a, DEFAULT_GLASS_OPACITY);
    }

    #[test]
    fn the_comfortable_metrics_are_the_design_and_compact_is_never_larger() {
        assert_eq!(Metrics::default(), Metrics::COMFORTABLE);
        assert_eq!(Tokens::default().metrics, Metrics::COMFORTABLE);
        let (roomy, tight) = (Metrics::COMFORTABLE.values(), Metrics::COMPACT.values());
        assert_eq!(roomy.len(), Metrics::NAMES.len());
        for ((name, roomy), tight) in Metrics::NAMES.iter().zip(roomy).zip(tight) {
            assert!(tight > 0.0, "{name} is a real size when compact");
            assert!(tight <= roomy, "{name}: compact {tight} over {roomy}");
        }
        assert_ne!(Metrics::COMPACT, Metrics::COMFORTABLE);
        // the sizes other modules were written to
        let m = Metrics::COMFORTABLE;
        assert_eq!((m.panel_pad, m.space_l), (PANEL_PAD, GAP));
        assert!(
            EDGE + m.toolbar_h <= PANEL_TOP,
            "the bar fits above the panels"
        );
    }

    #[test]
    fn body_text_fits_every_control_at_either_density() {
        // a line of text is about 1.3 times its size
        let line = TEXT_BODY * 1.3;
        for density in Density::ALL {
            let m = density.metrics();
            for (name, h) in [
                ("row_h", m.row_h),
                ("control_h", m.control_h),
                ("segment_h", m.segment_h),
                ("button_h", m.button_h),
                ("field_h", m.field_h),
            ] {
                assert!(h >= line, "{}: {name} {h} under a line", density.label());
            }
            // a slider's handle stays inside its strip, a tool inside the bar
            assert!(2.0 * m.handle_r <= m.rail_h, "{}", density.label());
            assert!(m.control_h <= m.toolbar_h, "{}", density.label());
            // a row that holds a control is no shorter than a plain one
            assert!(m.control_h >= m.row_h, "{}", density.label());
        }
    }

    #[test]
    fn sizes_are_the_metrics_at_the_scale_in_whole_points() {
        let m = Metrics::COMFORTABLE;
        let at = |scale: f32| m.at(scale);
        assert_eq!(at(1.0).row_h, px(m.row_h));
        assert_eq!(at(1.0).space_xxs, px(m.space_xxs));
        assert_eq!(at(2.0).control_h, px(2.0 * m.control_h));
        assert_eq!(at(1.5).field_h, px(39.0));
        // 30 at 110% is 33; 26 at 110% is 28.6, drawn as 29
        assert_eq!(at(1.1).row_h, px(33.0));
        assert_eq!(at(1.1).field_h, px(29.0));
        // the smallest step never vanishes
        assert_eq!(Metrics::COMPACT.at(0.3).space_xxs, px(1.0));
        // the tokens hand out the same sizes, and one-off lengths alike
        let tokens = Tokens {
            text_scale: 1.5,
            metrics: Metrics::COMPACT,
            ..Tokens::default()
        };
        assert_eq!(tokens.sizes(), Metrics::COMPACT.at(1.5));
        assert_eq!(tokens.sizes().row_h, px(36.0));
        assert_eq!(tokens.scaled(110.0), px(165.0));
        assert_eq!(tokens.scaled(5.0), px(8.0), "7.5 rounds to a whole point");
        assert_eq!(Tokens::default().scaled(5.0), px(5.0));
    }

    #[test]
    fn a_density_names_its_metrics_and_reads_back_from_them() {
        for density in Density::ALL {
            assert_eq!(Density::of(&density.metrics()), density);
            assert_eq!(Density::from_key(density.key()), Some(density));
        }
        assert_eq!(Density::default(), Density::Comfortable);
        assert_eq!(Density::from_key("cosy"), None);
        assert_eq!(Tokens::default().density(), Density::Comfortable);
        // metrics of the app's own count as the density they are nearer
        let mut own = Metrics::COMFORTABLE;
        own.row_h = 25.0;
        assert_eq!(Density::of(&own), Density::Compact);
        own.row_h = 29.0;
        assert_eq!(Density::of(&own), Density::Comfortable);
    }

    #[test]
    fn metrics_that_are_not_sizes_take_the_design_value() {
        let mut wild = Metrics::COMPACT;
        wild.row_h = f32::NAN;
        wild.space_m = -4.0;
        wild.field_h = f32::INFINITY;
        let fixed = wild.clamped();
        assert_eq!(fixed.row_h, Metrics::COMFORTABLE.row_h);
        assert_eq!(fixed.space_m, Metrics::COMFORTABLE.space_m);
        assert_eq!(fixed.field_h, Metrics::COMFORTABLE.field_h);
        assert_eq!(
            fixed.control_h,
            Metrics::COMPACT.control_h,
            "the rest stays"
        );
        assert_eq!(Metrics::COMPACT.clamped(), Metrics::COMPACT);
        // zero is a size: an app may close a gap
        let mut flush = Metrics::COMPACT;
        flush.space_xxs = 0.0;
        assert_eq!(flush.clamped().space_xxs, 0.0);
        assert_eq!(flush.at(2.0).space_xxs, px(0.0));
    }

    #[test]
    fn primary_buttons_keep_white_text_legible_without_changing_other_accents() {
        let default = Tokens::default();
        let (fill, ink) = default.primary_button_colors();
        assert_eq!((fill, ink), (rgb8(112, 84, 216), rgb8(255, 255, 255)));
        assert!((super::luminance(ink) + 0.05) / (super::luminance(fill) + 0.05) >= 4.5);
        assert_eq!(default.accent, rgb8(157, 140, 255));
        for accent in [rgb8(79, 209, 224), rgb8(18, 36, 72)] {
            let custom = Tokens { accent, ..default };
            assert_eq!(custom.primary_button_colors(), (accent, custom.on_accent()));
        }
    }

    #[test]
    fn colors_read_back_from_the_tokens_they_made() {
        let design = Tokens::default();
        assert_eq!(UiColors::of(&design), UiColors::default());
        for theme in ThemePreset::ALL {
            let mut colors = theme.colors();
            colors.set(UiRole::SecondaryText, [1, 2, 3]);
            let (palette, accent) = colors.palette();
            let tokens = Tokens {
                palette,
                accent,
                ..design
            };
            assert_eq!(UiColors::of(&tokens), colors, "{}", theme.name());
        }
    }

    #[test]
    fn ui_colors_recolor_their_tokens_and_keep_alpha() {
        let mut c = UiColors::default();
        let (p, accent) = c.palette();
        assert_eq!(p, Palette::DARK, "the defaults are the design");
        assert_eq!(accent, DEFAULT_ACCENT);
        c.set(UiRole::Danger, [0, 255, 0]);
        c.set(UiRole::Accent, [255, 0, 0]);
        let (p, accent) = c.palette();
        assert_eq!((p.danger.g, p.danger.a), (1.0, 1.0));
        assert_eq!(p.danger_soft.g, 1.0);
        assert_eq!(p.danger_soft.a, Palette::DARK.danger_soft.a);
        assert_eq!(accent, rgb8(255, 0, 0));
        assert_eq!(
            c.changed().map(|(r, _)| r).collect::<Vec<_>>(),
            [UiRole::Accent, UiRole::Danger]
        );
        for r in UiRole::ALL {
            assert_eq!(UiRole::from_key(r.key()), Some(r));
        }
    }

    /// WCAG relative luminance of an sRGB color.
    fn luminance(rgb: [u8; 3]) -> f32 {
        super::luminance(rgb8(rgb[0], rgb[1], rgb[2]))
    }

    /// WCAG contrast ratio between two colors, 1 to 21.
    fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn themes_are_distinct_and_the_first_is_the_design() {
        assert_eq!(ThemePreset::Midnight.colors(), UiColors::default());
        assert_eq!(
            ThemePreset::matching(&UiColors::default()),
            Some(ThemePreset::Midnight)
        );
        for (i, a) in ThemePreset::ALL.into_iter().enumerate() {
            assert_eq!(ThemePreset::matching(&a.colors()), Some(a));
            for b in &ThemePreset::ALL[i + 1..] {
                assert_ne!(a.colors(), b.colors(), "{} and {}", a.name(), b.name());
                assert_ne!(a.name(), b.name());
            }
        }
        // one color changed by hand is no longer a theme
        let mut custom = ThemePreset::Ember.colors();
        custom.set(UiRole::Accent, [1, 2, 3]);
        assert_eq!(ThemePreset::matching(&custom), None);
    }

    #[test]
    fn every_theme_keeps_text_readable_on_its_panels() {
        for t in ThemePreset::ALL {
            let c = t.colors();
            let panel = c.get(UiRole::Panel);
            let ground = c.get(UiRole::Background);
            // body text at AAA, secondary text and captions at AA, on the
            // panel color (text over glass sits on at least this dark)
            for (role, least) in [
                (UiRole::Text, 7.0),
                (UiRole::SecondaryText, 7.0),
                (UiRole::Muted, 4.5),
                (UiRole::Accent, 4.5),
                (UiRole::Danger, 4.5),
            ] {
                let ratio = contrast(c.get(role), panel);
                assert!(
                    ratio >= least,
                    "{}: {} on panels is {ratio:.1}:1, under {least}:1",
                    t.name(),
                    role.label()
                );
            }
            // panels stand off the background, and both stay dark
            assert!(luminance(panel) > luminance(ground), "{}", t.name());
            assert!(luminance(panel) < 0.03, "{}: every theme is dark", t.name());
        }
    }

    /// Reads the faces with the parser the math fonts are read with.
    #[test]
    fn every_bundled_face_is_the_one_it_is_named() {
        for (name, bytes) in FACES {
            let face = ttf_parser::Face::parse(bytes, 0).unwrap();
            let weight = match name.split('-').next_back().unwrap() {
                "Light" => 300,
                "Regular" | "Italic" => 400,
                "Medium" => 500,
                "SemiBold" => 600,
                "Bold" | "BoldItalic" => 700,
                other => panic!("{other}"),
            };
            assert_eq!(face.weight().to_number(), weight, "{name}");
            assert_eq!(face.is_italic(), name.ends_with("Italic"), "{name}");
            assert_eq!(face.is_monospaced(), name.contains("Mono"), "{name}");
            // gpui takes no face without one, and the rest is what every
            // other face has
            for c in ['m', 'é', '…', '€', '→', '−'] {
                assert_eq!(
                    face.glyph_index(c).is_some(),
                    ttf_parser::Face::parse(FACES[1].1, 0)
                        .unwrap()
                        .glyph_index(c)
                        .is_some(),
                    "{name}: {c}"
                );
            }
        }
    }

    #[test]
    fn colors_come_from_bytes() {
        assert_eq!(rgb8(255, 0, 0).r, 1.0);
        assert_eq!(fade(white(0.5), 0.5).a, 0.25);
    }
}
