//! Morph Lab: a bench for the morphs of gpui-glass. The window is full of
//! examples, one for each kind of change, all looping in one style over a
//! moving backdrop. A panel over them has a slider for every number of that
//! `MorphStyle` and a clock that plays, runs slowly or is held by hand.
//! What you land on is copied as Rust code, and is still there the next
//! time.
//!
//! - **Preset** starts from a style that comes with the app or one you
//!   saved (Shift+Left and Shift+Right go through them), **Randomize** from
//!   numbers thrown at random.
//! - **Save** keeps the style on show under a name, as a file in
//!   `~/.config/gpui-glass/morph-lab/presets`.
//! - **Style A and B** are two sets of numbers to compare; Cmd+T (Ctrl+T
//!   off macOS) goes from one to the other.
//! - The panel is dragged by its header and folds to it (Cmd+E), and takes
//!   no room from the examples.
//! - Cmd+P opens graphs of what the frames take, Cmd+, the settings of the
//!   interface, Cmd+/ the list of keys.
//!
//! ```sh
//! cargo run --release -p morph-lab
//! ```
//!
//! `MORPH_LAB` sets it up at the start, for a picture of one moment (`at`
//! is how far every change has come, and `focus=0` leaves the keyboard to
//! the app that has it). `GLASS_MENU_BAR=1` draws the menus in
//! the window on a Mac too, as on the other platforms:
//!
//! ```text
//! MORPH_LAB="preset=syrup at=0.45 back=1 outlines=1 speed=0.2 backdrop=0"
//! ```

mod about;
mod lab;
mod menus;
mod meter;
mod presets;
mod scenes;

use gpui_glass::menu_bar;
use gpui_glass::prelude::*;

use lab::Lab;

fn main() {
    let [width, height] = lab::SIZE;
    let words = std::env::var("MORPH_LAB").unwrap_or_default();
    let focus = !words.split_whitespace().any(|word| word == "focus=0");
    GlassApp::new(about::NAME)
        .size(width, height)
        .min_size(480.0, 360.0)
        .focus(focus)
        .assets(Assets::new())
        .setup(|cx| {
            menu_bar::show_on_macos(cx, std::env::var_os("GLASS_MENU_BAR").is_some());
            lab::init(lab::settings_folder(), cx);
        })
        .run(Lab::new);
}
