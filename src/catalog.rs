//! What the crate has to build with, for a program to read: every widget
//! with an id that stays, its properties, its variants and the Rust that
//! makes it.
//!
//! [`JSON`] is the file `assets/widgets.json`, written from the source of
//! the version it comes with. The user guide's
//! [Widget catalog](https://gregzanch.github.io/gpui-glass/catalog.html)
//! has what each field means.
//!
//! ```
//! let catalog = gpui_glass::catalog::JSON;
//! assert!(catalog.contains(r#""id": "split-button""#));
//! assert!(catalog.contains(r#""path": "gpui_glass::widgets::SplitButton""#));
//! ```

/// The catalog, as JSON in UTF-8.
pub const JSON: &str = include_str!("../assets/widgets.json");
