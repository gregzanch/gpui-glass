//! The app's commands: their keys, the menus that list them and what
//! answers the ones that are not for one window.
//!
//! The menus are said once. The system draws them on a Mac, and
//! [`MenuBar`] in the window elsewhere.

use gpui_glass::prelude::*;
use gpui_glass::settings::{ZoomIn, ZoomOut, ZoomReset};
use gpui_kit::component::input;

use crate::about::{GUIDE, ISSUES, NAME, PAGE, SOURCE};
use crate::lab;

actions!(
    morph_lab,
    [
        About,
        /// Open or close the settings of the interface.
        ToggleInterface,
        HideApp,
        HideOthers,
        ShowAll,
        Quit,
        NewStyle,
        NewWindow,
        OpenPreset,
        SavePreset,
        SavePresetAs,
        ShowPresets,
        CloseWindow,
        CopyAsRust,
        /// Fold the panel with the controls to its header, or open it.
        ToggleControls,
        /// Open or close the graphs of what the frames take.
        TogglePerformance,
        ToggleOutlines,
        ToggleBackdrop,
        FullScreen,
        NextPreset,
        PreviousPreset,
        Randomize,
        ResetStyle,
        /// Go from style A to B, or back.
        SwitchStyle,
        PlayPause,
        Reverse,
        OtherWay,
        ToggleLoop,
        ToggleInStep,
        Minimize,
        Zoom,
        Shortcuts,
        Guide,
        SourceCode,
        ReportIssue
    ]
);

/// Start from the preset of this name.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = morph_lab, no_json)]
pub struct PickPreset(pub String);

/// `keys` with the key this platform's shortcuts hold.
macro_rules! shortcut {
    ($keys:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $keys)
        } else {
            concat!("ctrl-", $keys)
        }
    };
}

/// Where a letter or an arrow is not typed: anywhere but in a text box.
const NOT_TYPING: Option<&str> = Some("!Input");

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(shortcut!(","), ToggleInterface, None),
        KeyBinding::new(shortcut!("q"), Quit, None),
        KeyBinding::new(shortcut!("n"), NewStyle, None),
        KeyBinding::new(shortcut!("shift-n"), NewWindow, None),
        KeyBinding::new(shortcut!("o"), OpenPreset, None),
        KeyBinding::new(shortcut!("s"), SavePreset, None),
        KeyBinding::new(shortcut!("shift-s"), SavePresetAs, None),
        KeyBinding::new(shortcut!("w"), CloseWindow, None),
        // a text box answers these itself while it has the keyboard
        KeyBinding::new(shortcut!("z"), input::Undo, None),
        KeyBinding::new(shortcut!("shift-z"), input::Redo, None),
        KeyBinding::new(shortcut!("shift-c"), CopyAsRust, None),
        KeyBinding::new(shortcut!("e"), ToggleControls, None),
        KeyBinding::new(shortcut!("p"), TogglePerformance, None),
        KeyBinding::new(shortcut!("shift-o"), ToggleOutlines, None),
        KeyBinding::new(shortcut!("b"), ToggleBackdrop, None),
        KeyBinding::new("shift-right", NextPreset, NOT_TYPING),
        KeyBinding::new("shift-left", PreviousPreset, NOT_TYPING),
        KeyBinding::new(shortcut!("r"), Randomize, None),
        KeyBinding::new(shortcut!("shift-r"), ResetStyle, None),
        KeyBinding::new(shortcut!("t"), SwitchStyle, None),
        KeyBinding::new("space", PlayPause, NOT_TYPING),
        KeyBinding::new(shortcut!("l"), ToggleLoop, None),
        KeyBinding::new(shortcut!("/"), Shortcuts, None),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-h", HideApp, None),
            KeyBinding::new("cmd-alt-h", HideOthers, None),
            KeyBinding::new("cmd-m", Minimize, None),
            KeyBinding::new("ctrl-cmd-f", FullScreen, None),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-y", input::Redo, None),
            KeyBinding::new("f11", FullScreen, None),
        ]);
    }
}

/// Bind the keys, answer what is for the whole app and set the menus up.
pub fn init(cx: &mut App) {
    bind_keys(cx);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &HideApp, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &NewWindow, cx| lab::open_window(cx));
    cx.on_action(|_: &Guide, cx| cx.open_url(&format!("{GUIDE}{PAGE}")));
    cx.on_action(|_: &SourceCode, cx| cx.open_url(SOURCE));
    cx.on_action(|_: &ReportIssue, cx| cx.open_url(ISSUES));
    cx.on_window_closed(|cx, id| {
        let shown = cx.default_global::<Shown>();
        if shown.window == Some(id) {
            *shown = Shown::default();
        }
    })
    .detach();
    // after the keys: a Mac's menus read them when they are set
    cx.set_menus(menus(&Marks::default()));
}

/// What the menus say about the window in front.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    pub controls: bool,
    pub interface: bool,
    pub performance: bool,
    pub outlines: bool,
    pub backdrop: bool,
    pub playing: bool,
    pub looping: bool,
    pub in_step: bool,
    /// Which of the two styles is on show.
    pub slot: usize,
    pub preset: String,
    pub presets: Vec<String>,
}

/// The window the menus speak of, and what they say.
#[derive(Default)]
struct Shown {
    window: Option<WindowId>,
    marks: Marks,
}

impl Global for Shown {}

/// Say in the menus how `window` is set, if it is the one in front or the
/// one that was. Cheap when nothing has changed.
pub fn show(marks: Marks, window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let shown = cx.default_global::<Shown>();
    let ours = window.is_window_active() || shown.window.is_none_or(|w| w == id);
    if !ours || (shown.window == Some(id) && shown.marks == marks) {
        return;
    }
    let menus = menus(&marks);
    *shown = Shown {
        window: Some(id),
        marks,
    };
    // the menus are read while the window is drawn
    let handle = window.window_handle();
    cx.defer(move |cx| {
        cx.set_menus(menus);
        // an error is a window that has closed
        let _ = handle.update(cx, |_, window, _| window.refresh());
    });
}

pub fn menus(marks: &Marks) -> Vec<Menu> {
    let mac = cfg!(target_os = "macos");
    let line = MenuItem::separator;
    let settings =
        || MenuItem::action("Settings\u{2026}", ToggleInterface).checked(marks.interface);

    let mut app = vec![
        MenuItem::action(format!("About {NAME}"), About),
        line(),
        settings(),
        line(),
    ];
    if mac {
        app.extend([
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            line(),
            MenuItem::action(format!("Hide {NAME}"), HideApp),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            line(),
        ]);
    }
    app.push(MenuItem::action(format!("Quit {NAME}"), Quit));

    let folder = if mac {
        "Show Presets in Finder"
    } else {
        "Show Presets Folder"
    };
    let presets = marks.presets.iter().map(|name| {
        MenuItem::action(name.clone(), PickPreset(name.clone())).checked(*name == marks.preset)
    });
    let style = if marks.slot == 0 { "B" } else { "A" };

    vec![
        Menu::new(NAME).items(app),
        Menu::new("File").items([
            MenuItem::action("New Style", NewStyle),
            MenuItem::action("New Window", NewWindow),
            line(),
            MenuItem::action("Open Preset\u{2026}", OpenPreset),
            MenuItem::action("Save Preset", SavePreset),
            MenuItem::action("Save Preset As\u{2026}", SavePresetAs),
            line(),
            MenuItem::action(folder, ShowPresets),
            line(),
            MenuItem::action("Close Window", CloseWindow),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", input::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", input::Redo, OsAction::Redo),
            line(),
            MenuItem::os_action("Cut", input::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", input::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", input::Paste, OsAction::Paste),
            MenuItem::os_action("Select All", input::SelectAll, OsAction::SelectAll),
            line(),
            MenuItem::action("Copy Style as Rust", CopyAsRust),
        ]),
        Menu::new("View").items([
            MenuItem::action("Controls", ToggleControls).checked(marks.controls),
            MenuItem::action("Performance", TogglePerformance).checked(marks.performance),
            MenuItem::action("Outlines", ToggleOutlines).checked(marks.outlines),
            MenuItem::action("Moving Backdrop", ToggleBackdrop).checked(marks.backdrop),
            line(),
            MenuItem::action("Actual Size", ZoomReset),
            MenuItem::action("Zoom In", ZoomIn),
            MenuItem::action("Zoom Out", ZoomOut),
            line(),
            MenuItem::action("Full Screen", FullScreen),
        ]),
        Menu::new("Style").items([
            MenuItem::action("Next Preset", NextPreset),
            MenuItem::action("Previous Preset", PreviousPreset),
            MenuItem::submenu(Menu::new("Presets").items(presets)),
            line(),
            MenuItem::action("Randomize", Randomize),
            MenuItem::action("Reset to Preset", ResetStyle),
            line(),
            MenuItem::action(format!("Switch to Style {style}"), SwitchStyle),
        ]),
        Menu::new("Playback").items([
            MenuItem::action(if marks.playing { "Pause" } else { "Play" }, PlayPause),
            MenuItem::action("Reverse", Reverse),
            MenuItem::action("Other Way", OtherWay),
            line(),
            MenuItem::action("Loop", ToggleLoop).checked(marks.looping),
            MenuItem::action("In Step", ToggleInStep).checked(marks.in_step),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimize", Minimize),
            MenuItem::action("Zoom", Zoom),
        ]),
        Menu::new("Help").items([
            MenuItem::action(format!("{NAME} Help"), Guide),
            MenuItem::action("Keyboard Shortcuts", Shortcuts),
            line(),
            MenuItem::action("Source Code", SourceCode),
            MenuItem::action("Report an Issue", ReportIssue),
        ]),
    ]
}
