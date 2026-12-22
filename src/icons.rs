//! Stroke icons as SVG on a 24-unit grid, and the asset source that
//! serves them to gpui.
//!
//! [`Glyph`] is the general set this crate draws with and shares (plus,
//! eye, lock, play, gear...); gpui-component's Lucide set covers the rest
//! of the generic ones (chevrons, close...). An app adds icons of its own
//! with [`stroke_icons!`](crate::stroke_icons) and hands every set to
//! [`Assets`], which serves the SVGs from memory and falls back to
//! gpui-kit's bundled assets for everything else.
//!
//! ```
//! gpui_glass::stroke_icons! {
//!     /// My app's icons, served under `demo/`.
//!     pub enum DemoIcon("demo/") {
//!         Dot = "dot" => r#"<circle cx="12" cy="12" r="3"/>"#,
//!     }
//! }
//!
//! let assets = gpui_glass::icons::Assets::new().with::<DemoIcon>();
//! # let _ = assets;
//! assert!(gpui_glass::icons::svg(DemoIcon::Dot).contains("<circle"));
//! ```

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result};

pub use gpui_kit::component::IconNamed;
pub use gpui_kit::SharedString;

/// A set of stroke icons, each a drawing on a 24-unit grid. Implement it
/// with [`stroke_icons!`](crate::stroke_icons).
pub trait IconSet: Copy + PartialEq + 'static {
    /// The asset path the set's SVGs are served under, ending in a slash
    /// (`glass/`). Each set needs its own.
    const PREFIX: &'static str;
    /// Every icon of the set.
    const ALL: &'static [Self];

    /// The icon's file name, without the extension.
    fn name(self) -> &'static str;

    /// The drawing inside the 24-unit stroked SVG.
    fn body(self) -> &'static str;
}

/// The whole SVG document of `icon`: white 1.7-unit strokes with round
/// caps, which gpui tints with the text color.
pub fn svg<I: IconSet>(icon: I) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        icon.body()
    )
}

/// The asset path [`Assets`] serves `icon` under.
pub fn path<I: IconSet>(icon: I) -> SharedString {
    format!("{}{}.svg", I::PREFIX, icon.name()).into()
}

/// The icon of set `I` served under `path`, if it is one.
pub fn from_path<I: IconSet>(path: &str) -> Option<I> {
    let name = path.strip_prefix(I::PREFIX)?.strip_suffix(".svg")?;
    I::ALL.iter().copied().find(|i| i.name() == name)
}

/// Declares an enum of stroke icons: each variant with its file name and
/// the drawing inside its 24-unit SVG. The enum implements [`IconSet`] and
/// gpui-component's `IconNamed`, so a variant goes anywhere an `Icon` is
/// taken once the set is added to [`Assets`].
#[macro_export]
macro_rules! stroke_icons {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident($prefix:literal) {
            $($(#[$vmeta:meta])* $variant:ident = $file:literal => $body:expr),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        $vis enum $name {
            $($(#[$vmeta])* $variant),+
        }

        impl $crate::icons::IconSet for $name {
            const PREFIX: &'static str = $prefix;
            const ALL: &'static [Self] = &[$($name::$variant),+];

            fn name(self) -> &'static str {
                match self {
                    $($name::$variant => $file),+
                }
            }

            fn body(self) -> &'static str {
                match self {
                    $($name::$variant => $body),+
                }
            }
        }

        impl $crate::icons::IconNamed for $name {
            fn path(self) -> $crate::icons::SharedString {
                $crate::icons::path(self)
            }
        }
    };
}

const EYE: &str = concat!(
    r#"<path d="M2 12C5 6.6 8.2 5 12 5S19 6.6 22 12C19 17.4 15.8 19 12 19S5 17.4 2 12Z"/>"#,
    r#"<circle cx="12" cy="12" r="3"/>"#
);

stroke_icons! {
    /// The shared icons, usable anywhere gpui-component takes an `Icon`.
    pub enum Glyph("glass/") {
        Plus = "plus" => r#"<path d="M12 6V18M6 12H18" stroke-width="1.8"/>"#,
        Eye = "eye" => EYE,
        EyeOff = "eye-off" => concat!(
            r#"<path d="M2 12C5 6.6 8.2 5 12 5S19 6.6 22 12C19 17.4 15.8 19 12 19S5 17.4 2 12Z"/>"#,
            r#"<circle cx="12" cy="12" r="3"/><path d="M4 4L20 20"/>"#
        ),
        Lock = "lock" =>
            r#"<rect x="5" y="11" width="14" height="10"/><path d="M8 11V7A4 4 0 0 1 16 7V11"/>"#,
        Unlock = "unlock" =>
            r#"<rect x="5" y="11" width="14" height="10"/><path d="M8 11V4A4 4 0 0 1 16 4"/>"#,
        Group = "group" =>
            r#"<rect x="4" y="8" width="12" height="11" rx="2"/><path d="M8 5H20V15"/>"#,
        Trash = "trash" => r#"<path d="M5 7H19M10 11V17M14 11V17M7 7L8 19H16L17 7M9 7V4H15V7"/>"#,
        Crosshair = "crosshair" =>
            r#"<circle cx="12" cy="12" r="3"/><path d="M12 3V7M12 17V21M3 12H7M17 12H21"/>"#,
        Square = "square" => r#"<rect x="5" y="6" width="14" height="12" rx="1.5"/>"#,
        Ellipse = "ellipse" => r#"<ellipse cx="12" cy="12" rx="4.5" ry="8"/>"#,
        Ruler = "ruler" =>
            r#"<path d="M3 15L15 3L21 9L9 21Z M6 12L8.2 14.2M9 9L11.2 11.2M12 6L14.2 8.2"/>"#,
        Record = "record" =>
            r#"<circle cx="12" cy="12" r="5" fill="white" stroke="none"/><circle cx="12" cy="12" r="7.5"/>"#,
        Cube = "cube" =>
            r#"<path d="M12 3.5L19.5 7.75V16.25L12 20.5L4.5 16.25V7.75Z"/><path d="M4.5 7.75L12 12L19.5 7.75M12 12V20.5"/>"#,
        Play = "play" => r#"<path d="M7 5L19 12L7 19Z" fill="white" stroke="none"/>"#,
        Pause = "pause" =>
            r#"<rect x="6" y="5" width="4" height="14" rx="1" fill="white" stroke="none"/><rect x="14" y="5" width="4" height="14" rx="1" fill="white" stroke="none"/>"#,
        Stop = "stop" =>
            r#"<rect x="6" y="6" width="12" height="12" rx="2" fill="white" stroke="none"/>"#,
        Step = "step" => r#"<path d="M6 5L15 12L6 19Z M18 5V19"/>"#,
        Reset = "reset" => r#"<path d="M4 12A8 8 0 1 0 6.34 6.34"/><path d="M4 4V9H9"/>"#,
        Minus = "minus" => r#"<path d="M6 12H18" stroke-width="1.8"/>"#,
        Camera = "camera" =>
            r#"<path d="M4 8H7L9 5H15L17 8H20V19H4Z"/><circle cx="12" cy="13" r="3.5"/>"#,
        Gear = "gear" =>
            r#"<circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="6.5"/><path d="M18.50 12.00L21.00 12.00 M16.60 16.60L18.36 18.36 M12.00 18.50L12.00 21.00 M7.40 16.60L5.64 18.36 M5.50 12.00L3.00 12.00 M7.40 7.40L5.64 5.64 M12.00 5.50L12.00 3.00 M16.60 7.40L18.36 5.64"/>"#,
        Sliders = "sliders" =>
            r#"<path d="M4 7H13M17 7H20M4 17H7M11 17H20"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>"#,
        Pin = "pin" => r#"<path d="M9 3H15M10 3V9L6.5 13.5H17.5L14 9V3M12 13.5V21"/>"#,
        Pointer = "pointer" =>
            r#"<path d="M6 4L18 11.5L12.5 12.8L9.8 18.5Z" fill="white" stroke-linejoin="round"/>"#,
        Move = "move" =>
            r#"<path d="M12 3V21M3 12H21M12 3L9.5 5.5M12 3L14.5 5.5M12 21L9.5 18.5M12 21L14.5 18.5M3 12L5.5 9.5M3 12L5.5 14.5M21 12L18.5 9.5M21 12L18.5 14.5"/>"#,
        Rotate = "rotate" =>
            r#"<path d="M19.5 12A7.5 7.5 0 1 1 17.3 6.7"/><path d="M19.5 3.5V8H15"/>"#,
        Scale = "scale" =>
            r#"<rect x="4" y="10" width="10" height="10" rx="1"/><path d="M13 4H20V11M20 4L12.5 11.5"/>"#,
        Search = "search" => r#"<circle cx="10.5" cy="10.5" r="6"/><path d="M15 15L20.5 20.5"/>"#,
        ZoomIn = "zoom-in" =>
            r#"<circle cx="10.5" cy="10.5" r="6"/><path d="M15 15L20.5 20.5M10.5 8V13M8 10.5H13"/>"#,
        Hand = "hand" =>
            r#"<path d="M8 13V6.5A1.5 1.5 0 0 1 11 6.5V11M11 11V4.5A1.5 1.5 0 0 1 14 4.5V11M14 11V6A1.5 1.5 0 0 1 17 6V14A6 6 0 0 1 11 20H10.5A5 5 0 0 1 6.3 17.7L4.1 13.6A1.4 1.4 0 0 1 6.4 12L8 14"/>"#,
        Orbit = "orbit" =>
            r#"<circle cx="12" cy="12" r="3.5"/><ellipse cx="12" cy="12" rx="10" ry="4.2" transform="rotate(-25 12 12)"/>"#,
        Frame = "frame" =>
            r#"<path d="M4 9V5.5A1.5 1.5 0 0 1 5.5 4H9M15 4H18.5A1.5 1.5 0 0 1 20 5.5V9M20 15V18.5A1.5 1.5 0 0 1 18.5 20H15M9 20H5.5A1.5 1.5 0 0 1 4 18.5V15"/>"#,
        Pen = "pen" => r#"<path d="M4 20L5 15.5L16 4.5L19.5 8L8.5 19Z M13.5 7L17 10.5"/>"#,
        Type = "type" => r#"<path d="M5 7V5H19V7M12 5V19M9 19H15"/>"#,
        Comment = "comment" => r#"<path d="M4 5H20V16H11L7 20V16H4Z"/>"#,
        Layers = "layers" => r#"<path d="M12 4L21 9L12 14L3 9Z M3 14L12 19L21 14"/>"#,
        DockTop = "dock-top" =>
            r#"<rect x="4" y="5" width="16" height="14" rx="2"/><path d="M8 8.5H16"/>"#,
        DockBottom = "dock-bottom" =>
            r#"<rect x="4" y="5" width="16" height="14" rx="2"/><path d="M8 15.5H16"/>"#,
        Help = "help" =>
            r#"<circle cx="12" cy="12" r="9"/><path d="M9.3 9.4A2.75 2.75 0 0 1 14.7 10.1C14.7 11.9 12 12.3 12 14.1M12 17.2V17.25"/>"#,
    }
}

/// One icon set as [`Assets`] keeps it: how to load and list its SVGs.
#[derive(Clone, Copy)]
struct Served {
    load: fn(&str) -> Option<String>,
    list: fn(&str) -> Vec<SharedString>,
}

fn load_from<I: IconSet>(path: &str) -> Option<String> {
    from_path::<I>(path).map(svg)
}

fn list_under<I: IconSet>(prefix: &str) -> Vec<SharedString> {
    I::ALL
        .iter()
        .map(|&i| path(i))
        .filter(|p| p.starts_with(prefix))
        .collect()
}

/// The asset source for an app drawn with this crate: [`Glyph`] and the
/// app's own icon sets from memory, then gpui-kit's bundle. Hand it to
/// `gpui_kit::application().with_assets(..)`.
#[derive(Clone)]
pub struct Assets {
    sets: Vec<Served>,
}

impl Default for Assets {
    fn default() -> Self {
        Assets::new()
    }
}

impl Assets {
    /// The shared icons and gpui-kit's assets.
    pub fn new() -> Self {
        Assets { sets: Vec::new() }.with::<Glyph>()
    }

    /// Serve the icon set `I` too.
    pub fn with<I: IconSet>(mut self) -> Self {
        self.sets.push(Served {
            load: load_from::<I>,
            list: list_under::<I>,
        });
        self
    }
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match self.sets.iter().find_map(|set| (set.load)(path)) {
            Some(svg) => Ok(Some(Cow::Owned(svg.into_bytes()))),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out = gpui_kit::assets::Assets.list(path)?;
        out.extend(self.sets.iter().flat_map(|set| (set.list)(path)));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    stroke_icons! {
        enum Extra("extra/") {
            Dot = "dot" => r#"<circle cx="12" cy="12" r="3"/>"#,
        }
    }

    #[test]
    fn every_icon_round_trips_through_its_path() {
        for &icon in Glyph::ALL {
            assert_eq!(from_path::<Glyph>(&icon.path()), Some(icon));
        }
        assert_eq!(from_path::<Glyph>("icons/plus.svg"), None);
        assert_eq!(from_path::<Glyph>("extra/dot.svg"), None);
    }

    #[test]
    fn every_icon_is_a_valid_svg() {
        for &icon in Glyph::ALL {
            let svg = svg(icon);
            assert!(
                svg.starts_with("<svg") && svg.ends_with("</svg>"),
                "{icon:?}"
            );
            assert_eq!(
                svg.matches('<').count(),
                svg.matches('>').count(),
                "{icon:?}"
            );
        }
    }

    #[test]
    fn the_assets_serve_every_set_they_were_given() {
        let assets = Assets::new().with::<Extra>();
        let plus = assets.load("glass/plus.svg").unwrap().expect("a glyph");
        assert!(plus.starts_with(b"<svg"));
        let dot = assets
            .load("extra/dot.svg")
            .unwrap()
            .expect("an added icon");
        assert!(String::from_utf8_lossy(&dot).contains("<circle"));
        // a set that was not added is not served (gpui-kit's own bundle,
        // which is asked last, reports a path it does not have as an error)
        assert!(!matches!(Assets::new().load("extra/dot.svg"), Ok(Some(_))));
        let listed = assets.list("extra/").unwrap();
        assert!(listed.iter().any(|p| p.as_ref() == "extra/dot.svg"));
        let glyphs = assets.list("glass/").unwrap();
        assert_eq!(
            glyphs.iter().filter(|p| p.starts_with("glass/")).count(),
            Glyph::ALL.len()
        );
    }
}
