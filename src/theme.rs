//! Design tokens: every color, radius and type size the views use, as gpui
//! colors.
//!
//! The live look has one home: [`Tokens`], kept as a gpui global. Views
//! read it through the app context ([`pal`], [`accent`], [`pt`],
//! [`tokens`]) and never hard-code a color; [`update`] is the one way to
//! change it, and it points gpui-component's theme at the same tokens and
//! redraws, so stock components match. [`install`] loads the Geist fonts
//! and starts the tokens at the design's look.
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
//! fn dim_the_glass(cx: &mut App) {
//!     theme::update(cx, |t| t.glass_opacity = 0.5);
//! }
//! ```

use std::borrow::Cow;

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{px, App, Global, Hsla, Pixels, Rgba};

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
pub const DEFAULT_GLASS_OPACITY: f32 = 0.8;
/// Default backdrop blur radius behind the glass, in points.
pub const DEFAULT_BLUR_RADIUS: f32 = 12.0;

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
    /// Interface text scale, `TEXT_SCALE_MIN..=TEXT_SCALE_MAX`.
    pub text_scale: f32,
}

impl Global for Tokens {}

/// The interface scale range gpui can honor. gpui has no window zoom
/// outside tests, so the scale enlarges text and pane widths while
/// control heights stay put; past these bounds text clips or blurs.
pub const TEXT_SCALE_MIN: f32 = 0.75;
pub const TEXT_SCALE_MAX: f32 = 1.5;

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
        }
    }
}

impl Tokens {
    /// These tokens with the opacity, blur and scale in range.
    pub fn clamped(mut self) -> Self {
        self.glass_opacity = clamp_glass_opacity(self.glass_opacity);
        self.blur_radius = clamp_blur_radius(self.blur_radius);
        self.text_scale = clamp_text_scale(self.text_scale);
        self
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

/// Change the live tokens. The opacity, blur and scale are clamped, then
/// gpui-component's theme is pointed at the result and every window is
/// redrawn. A change that leaves the tokens as they were does nothing, so
/// `cx.observe_global::<Tokens>(..)` hears only real changes.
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

/// Load the bundled fonts, start the tokens at the design's look (tokens
/// set before this call are kept) and make gpui-component's theme follow
/// them. Call once at startup, after `gpui_kit::init`.
pub fn install(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Light.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/GeistMono-Regular.ttf")),
    ];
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
        assert_eq!(clamp_text_scale(0.1), TEXT_SCALE_MIN);
        assert_eq!(clamp_text_scale(f32::NAN), 1.0);
        assert_eq!(Tokens::default().clamped(), Tokens::default());
        assert_eq!(Tokens::default().glass_fill().a, DEFAULT_GLASS_OPACITY);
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

    #[test]
    fn colors_come_from_bytes() {
        assert_eq!(rgb8(255, 0, 0).r, 1.0);
        assert_eq!(fade(white(0.5), 0.5).a, 0.25);
    }
}
