//! The command runner: a bar that opens over the window, takes a few
//! letters and runs the command they mean, in the manner of macOS
//! Spotlight and of VS Code's command palette.
//!
//! The app keeps one [`CommandRunner`] per window, gives it its
//! [`Command`]s and draws it as the last child of the root view. It draws
//! nothing until it is opened, by [`TOGGLE_KEY`] (once [`bind_key`] was
//! called), by the [`ToggleCommandRunner`] action from a menu, or by
//! [`CommandRunner::open`]:
//!
//! ```no_run
//! use gpui_glass::app::{self, GlassApp};
//! use gpui_glass::command_runner::{self, Command, CommandRunner};
//! use gpui_kit::*;
//!
//! actions!(cad, [JoinBodies]);
//!
//! struct Main {
//!     runner: Entity<CommandRunner>,
//! }
//!
//! impl Main {
//!     fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
//!         let main = cx.entity().downgrade();
//!         let commands = [
//!             // an action of the app's: its shortcut is looked up
//!             Command::action("Join bodies", JoinBodies)
//!                 .description("Merge the selected bodies into one."),
//!             // or any closure
//!             Command::new("collapse", "Collapse all layers", move |_, cx| {
//!                 main.update(cx, |main, cx| main.collapse_layers(cx)).ok();
//!             })
//!             .description("Close every group in the layer list.")
//!             .keywords(["fold", "close"]),
//!         ];
//!         Main {
//!             runner: cx.new(|cx| CommandRunner::new(window, cx).commands(commands)),
//!         }
//!     }
//! #   fn collapse_layers(&mut self, cx: &mut Context<Self>) { cx.notify(); }
//! }
//!
//! impl Render for Main {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         app::root(cx).child("the app").child(self.runner.clone())
//!     }
//! }
//!
//! fn main() {
//!     GlassApp::new("CAD")
//!         .setup(|cx| command_runner::bind_key(cx, command_runner::TOGGLE_KEY))
//!         .run(Main::new);
//! }
//! ```
//!
//! # What it suggests
//!
//! Opened, it is a bar alone; the suggestions come with the first letter
//! (or with Down, or at once with [`CommandRunner::show_all`]). Each shows
//! the command's name with the matching letters bright, its description
//! and its shortcut. A command is found by the start of its name or of any
//! word in it, by initials ("cal" for "Collapse all layers"), by its
//! keywords, and by a word of its description; when nothing fits, one
//! wrong letter is forgiven. Of commands that match about as well, the one
//! that ran last comes first. [`CommandRunner::recent`] is that memory,
//! for the app to save.
//!
//! # Keys
//!
//! | Key | What it does |
//! | --- | --- |
//! | Up, Down (Tab, Shift-Tab, Ctrl-P, Ctrl-N) | Move through the suggestions, round the ends |
//! | Page Up, Page Down | Move by as many as are in view |
//! | Enter | Run the chosen command |
//! | Escape, a press beside the bar, the toggle key | Close and run nothing |
//!
//! On closing the keyboard goes back to where it was, and only then does
//! the command run: an action is dispatched from the view that had the
//! focus, as if its shortcut had been pressed there. So, as with a
//! shortcut, a view hears it only while the keyboard is in it; when nothing
//! has the focus, only the app's own handlers (`cx.on_action`) do.
//!
//! What the user types stays in the runner: a letter or an editing key the
//! app has bound in a key context of its own (V for a tool, Backspace to
//! delete) does nothing to the app while the runner is open. A binding
//! with no context at all is out of its reach, as it is of any text box's:
//! gpui puts it before the box's own keys. Give the app's root view a
//! `key_context` and bind its keys there.

mod matching;

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{Icon, IconName, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::corners::{Skin, Skinned};
use crate::debug::{Mark, Marked};
use crate::glass::{filled_glass, frosted_glass};
use crate::motion::{self, Tween};
use crate::theme::{self, accent, fade, pal, pt};
use matching::{rank, Match, Searched};

/// The key that opens and closes the runner in most apps that have one,
/// for [`bind_key`]: Cmd-Shift-P.
#[cfg(target_os = "macos")]
pub const TOGGLE_KEY: &str = "cmd-shift-p";
/// The key that opens and closes the runner in most apps that have one,
/// for [`bind_key`]: Ctrl-Shift-P.
#[cfg(not(target_os = "macos"))]
pub const TOGGLE_KEY: &str = "ctrl-shift-p";

/// How long the bar takes to come in, in seconds, and to go: it leaves
/// quicker, since the user is done with it.
const OPEN_S: f32 = 0.2;
const CLOSE_S: f32 = 0.14;
/// How long the list takes to grow or shrink to the suggestions.
const GROW_S: f32 = 0.18;

// Design points, which grow with the interface scale.
/// The bar's width where the window has the room.
const WIDTH: f32 = 640.0;
/// How much narrower it is when it starts to come in, as a share, and how
/// much higher, in points.
const ENTER_SHRINK: f32 = 0.04;
const ENTER_RISE: f32 = 10.0;
/// The bar's corner radius: the full round of the bar alone.
const RADIUS: f32 = 26.0;
const TEXT_QUERY: f32 = 20.0;
/// How strongly the accent fills the chosen row: white text reads on it.
const CHOSEN_FILL: f32 = 0.42;
/// The top of the bar, as a share of the window's height.
const TOP_SHARE: f32 = 0.2;

/// The suggestions in view before the list scrolls, unless told.
const MAX_ROWS: usize = 7;
/// What having run last adds to a command's score; each one before it
/// adds a share less.
const RECENT_BOOST: f32 = 0.12;
const RECENT_FADE: f32 = 0.8;
/// The commands remembered as recent.
const RECENT_KEPT: usize = 24;

/// The key context the runner's own keys are bound in.
const CONTEXT: &str = "GlassCommandRunner";

actions!(
    glass_command_runner,
    [
        /// Open the active window's command runner, or close it.
        ToggleCommandRunner
    ]
);

/// The keys inside the open runner. They are of no use outside it, so they
/// are not public.
mod keys {
    use gpui_kit::actions;
    actions!(
        glass_command_runner,
        [Next, Previous, NextPage, PreviousPage, Run, Dismiss]
    );
}
use keys::{Dismiss, Next, NextPage, Previous, PreviousPage, Run};

/// The runner of each window, for [`ToggleCommandRunner`].
#[derive(Default)]
struct Runners(HashMap<WindowId, WeakEntity<CommandRunner>>);

impl Global for Runners {}

/// Bind the keys inside the runner and hear [`ToggleCommandRunner`].
/// Called by [`crate::init`].
pub(crate) fn init(cx: &mut App) {
    if cx.has_global::<Runners>() {
        return;
    }
    cx.set_global(Runners::default());
    // `> Input` makes these as deep as the text box's own keys, and a later
    // binding of the same depth wins
    let inside = format!("{CONTEXT} > Input");
    let inside = Some(inside.as_str());
    cx.bind_keys([
        KeyBinding::new("down", Next, inside),
        KeyBinding::new("tab", Next, inside),
        KeyBinding::new("ctrl-n", Next, inside),
        KeyBinding::new("up", Previous, inside),
        KeyBinding::new("shift-tab", Previous, inside),
        KeyBinding::new("ctrl-p", Previous, inside),
        KeyBinding::new("pagedown", NextPage, inside),
        KeyBinding::new("pageup", PreviousPage, inside),
        KeyBinding::new("enter", Run, inside),
        KeyBinding::new("escape", Dismiss, inside),
    ]);
    keep_typing_from_the_app(cx);
    // the action arrives inside its window's update, where that window
    // cannot be reached: act once gpui has put it back
    cx.on_action(|_: &ToggleCommandRunner, cx| cx.defer(toggle_active));
}

/// The keys that edit text, with every held key they are used with: a text
/// box passes one on when it has nothing to do with it, as Backspace in an
/// empty box.
const EDITING_KEYS: [&str; 6] = ["backspace", "delete", "left", "right", "home", "end"];
const EDITING_MODIFIERS: [&str; 7] = [
    "",
    "shift-",
    "alt-",
    "ctrl-",
    "cmd-",
    "alt-shift-",
    "cmd-shift-",
];
/// Select all, the clipboard and undo.
const EDITING_LETTERS: &str = "acvxyz";

/// Keep the keys of someone typing in the runner from the app under it.
/// The runner is drawn inside the app's root view, so a key the app bound
/// there (V for a tool, Backspace to delete what is selected) would
/// otherwise act on the app: a letter instead of being typed, Backspace
/// once the bar is empty. gpui's `NoAction` in the runner's context puts
/// out the bindings of every context around it and leaves the text box's
/// own.
fn keep_typing_from_the_app(cx: &mut App) {
    let typed = (' '..='~')
        // a capital is the letter with Shift
        .filter(|c| !c.is_ascii_uppercase())
        .flat_map(|c| {
            let key = if c == ' ' {
                "space".into()
            } else {
                c.to_string()
            };
            [key.clone(), format!("shift-{key}")]
        });
    let editing = EDITING_MODIFIERS
        .iter()
        .flat_map(|held| EDITING_KEYS.map(|key| format!("{held}{key}")));
    let letters = ["ctrl-", "cmd-", "ctrl-shift-", "cmd-shift-"]
        .iter()
        .flat_map(|held| EDITING_LETTERS.chars().map(move |c| format!("{held}{c}")));
    let inside = KeyBindingContextPredicate::parse(CONTEXT)
        .expect("the runner's own context is a name")
        .into();
    let inside = Some(inside);
    let bindings: Vec<KeyBinding> = typed
        .chain(editing)
        .chain(letters)
        .map(|key| {
            KeyBinding::load(
                &key,
                NoAction.boxed_clone(),
                inside.clone(),
                false,
                None,
                cx,
            )
            .unwrap_or_else(|e| panic!("{key} is a keystroke: {e}"))
        })
        .collect();
    cx.bind_keys(bindings);
}

/// Make `key` open and close the runner of the active window, wherever the
/// keyboard is. [`TOGGLE_KEY`] is the usual one. Call it once at startup,
/// after [`crate::init`] (in [`GlassApp::setup`](crate::app::GlassApp::setup),
/// say).
///
/// # Panics
///
/// `key` is not a keystroke gpui can read (`"cmd-shift-p"`).
pub fn bind_key(cx: &mut App, key: &'static str) {
    cx.bind_keys([KeyBinding::new(key, ToggleCommandRunner, None)]);
}

/// Open or close the runner of the active window, or of the one window that
/// has a runner when gpui knows of no active one.
fn toggle_active(cx: &mut App) {
    let runners = &mut cx.default_global::<Runners>().0;
    runners.retain(|_, runner| runner.upgrade().is_some());
    let only = (runners.len() == 1)
        .then(|| runners.keys().next().copied())
        .flatten();
    let Some(id) = cx.active_window().map(|w| w.window_id()).or(only) else {
        return;
    };
    let runner = cx
        .global::<Runners>()
        .0
        .get(&id)
        .and_then(WeakEntity::upgrade);
    let window = cx.windows().into_iter().find(|w| w.window_id() == id);
    if let (Some(runner), Some(window)) = (runner, window) {
        // a window that has just closed has nothing to open
        let _ = window.update(cx, |_, window, cx| {
            runner.update(cx, |runner, cx| runner.toggle(window, cx));
        });
    }
}

type Call = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a command does when it is chosen.
#[derive(Clone)]
enum Effect {
    Action(Rc<dyn Action>),
    Call(Call),
}

/// Something the user can run by name.
#[derive(Clone)]
pub struct Command {
    id: SharedString,
    name: SharedString,
    description: SharedString,
    keywords: Vec<SharedString>,
    shortcut: Option<SharedString>,
    icon: Option<Icon>,
    disabled: bool,
    effect: Effect,
}

impl Command {
    /// A command called `name` that calls `run`. `id` names it among the
    /// runner's commands: it is what [`CommandRunner::recent`] and
    /// [`CommandRunnerEvent::Ran`] hold, so it should stay the same from one
    /// version of the app to the next.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Command::with_effect(id.into(), name.into(), Effect::Call(Rc::new(run)))
    }

    /// A command called `name` that dispatches `action`. Its id is the
    /// action's name (`cad::JoinBodies`), and it shows the key the action
    /// is bound to, unless [`shortcut`](Self::shortcut) says otherwise.
    pub fn action(name: impl Into<SharedString>, action: impl Action) -> Self {
        let id = action.name().into();
        Command::with_effect(id, name.into(), Effect::Action(Rc::new(action)))
    }

    fn with_effect(id: SharedString, name: SharedString, effect: Effect) -> Self {
        Command {
            id,
            name,
            description: SharedString::default(),
            keywords: Vec::new(),
            shortcut: None,
            icon: None,
            disabled: false,
            effect,
        }
    }

    /// Another id than the one it was made with, for two commands that
    /// dispatch the same action with different contents.
    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = id.into();
        self
    }

    /// What the command does, in a few words. Shown under its name.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = text.into();
        self
    }

    /// Other words a user may type for it. They are searched and not shown.
    pub fn keywords<S: Into<SharedString>>(mut self, words: impl IntoIterator<Item = S>) -> Self {
        self.keywords = words.into_iter().map(Into::into).collect();
        self
    }

    /// The shortcut to show, written as gpui writes keystrokes in lower
    /// case (`"cmd-shift-l"`, `"cmd-k cmd-s"`) and shown the way the
    /// platform writes it (⇧⌘L, or Ctrl+Shift+L). Anything else is shown as it
    /// is. This only shows the key: binding it is the app's part.
    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    /// An icon before the name.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// A disabled command is listed after the others, dimmed, and cannot be
    /// chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// `keys` the way the platform writes them, or as they are if they are not
/// keystrokes in lower case.
fn written_keys(keys: &str, cx: &App) -> SharedString {
    if keys.contains(|c: char| c.is_uppercase()) {
        return keys.to_string().into();
    }
    let os = cx.platform_info().os;
    let strokes: Result<Vec<String>, _> = keys
        .split_whitespace()
        .map(|key| Keystroke::parse_with_os(key, os).map(|stroke| Kbd::format(&stroke)))
        .collect();
    match strokes {
        Ok(strokes) if !strokes.is_empty() => strokes.join(" ").into(),
        _ => keys.to_string().into(),
    }
}

/// What a [`CommandRunner`] tells its observers (`cx.subscribe`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandRunnerEvent {
    /// It was opened.
    Opened,
    /// It was closed, with or without a command chosen.
    Closed,
    /// The command with this id was chosen and is about to run.
    /// [`CommandRunner::recent`] has it first by now.
    Ran(SharedString),
}

/// A bar that opens over the window, suggests the app's commands as the
/// user types and runs the chosen one. It holds the commands, and what is
/// typed and chosen while it is open. See the [module docs](self).
pub struct CommandRunner {
    commands: Vec<Command>,
    input: Entity<InputState>,
    placeholder: SharedString,
    show_all: bool,
    max_rows: usize,
    /// The ids of the commands that ran, the last one first.
    recent: Vec<SharedString>,

    open: bool,
    /// Down was pressed with nothing typed: the whole list shows.
    browsing: bool,
    /// The suggestions, those that can be chosen first.
    matches: Vec<Match>,
    /// How many of the matches can be chosen.
    choosable: usize,
    selected: usize,
    scroll: UniformListScrollHandle,
    /// Where the keyboard was before the runner took it.
    came_from: Option<FocusHandle>,

    /// 0 closed, 1 open.
    shown: Tween,
    /// The list's height, in points.
    height: Tween,
    _typing: Subscription,
}

impl EventEmitter<CommandRunnerEvent> for CommandRunner {}

impl CommandRunner {
    /// The runner of `window`, closed and with no commands. A window has
    /// one: of two, [`ToggleCommandRunner`] opens the one made last.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = SharedString::from("Run a command");
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder.clone()));
        let typing = cx.subscribe(&input, |this: &mut Self, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.browsing = false;
                this.search(cx);
            }
        });
        let runner = cx.weak_entity();
        cx.default_global::<Runners>()
            .0
            .insert(window.window_handle().window_id(), runner);
        CommandRunner {
            commands: Vec::new(),
            input,
            placeholder,
            show_all: false,
            max_rows: MAX_ROWS,
            recent: Vec::new(),
            open: false,
            browsing: false,
            matches: Vec::new(),
            choosable: 0,
            selected: 0,
            scroll: UniformListScrollHandle::new(),
            came_from: None,
            shown: Tween::at(0.0),
            height: Tween::at(0.0),
            _typing: typing,
        }
    }

    /// The commands it offers. Ones that match equally well are listed in
    /// this order.
    pub fn commands(mut self, commands: impl IntoIterator<Item = Command>) -> Self {
        self.commands = commands.into_iter().collect();
        self
    }

    /// The gray text in the empty bar: "Run a command" unless told.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// List every command as soon as the runner opens, the recent ones
    /// first, instead of waiting for a letter.
    pub fn show_all(mut self, show_all: bool) -> Self {
        self.show_all = show_all;
        self
    }

    /// How many suggestions show before the list scrolls: 7 unless told,
    /// and fewer in a window too low for them. At least 1.
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.max_rows = rows.max(1);
        self
    }

    /// The ids of the commands that ran before, the last one first: what
    /// [`recent`](Self::recent) gave when the app last ran.
    pub fn with_recent<S: Into<SharedString>>(mut self, ids: impl IntoIterator<Item = S>) -> Self {
        self.recent = ids.into_iter().map(Into::into).take(RECENT_KEPT).collect();
        self
    }

    /// Replace the commands: some came or went, or changed whether they can
    /// be chosen. An open runner searches the new ones at once and keeps
    /// the choice if it is still there.
    pub fn set_commands(
        &mut self,
        commands: impl IntoIterator<Item = Command>,
        cx: &mut Context<Self>,
    ) {
        let chosen = self.chosen().map(|command| command.id.clone());
        self.commands = commands.into_iter().collect();
        self.search(cx);
        if let Some(at) = chosen.and_then(|id| {
            self.matches[..self.choosable]
                .iter()
                .position(|m| self.commands[m.index].id == id)
        }) {
            self.select(at, cx);
        }
    }

    /// The ids of the commands that ran, the last one first (at most 24):
    /// what the runner prefers among commands that match alike. Save them
    /// on [`CommandRunnerEvent::Ran`] and hand them to
    /// [`with_recent`](Self::with_recent) at the next start.
    pub fn recent(&self) -> &[SharedString] {
        &self.recent
    }

    /// Whether the runner is open. It is closed from the moment it starts
    /// to leave.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Open the runner with an empty bar and give it the keyboard. An open
    /// one stays as it is.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            return;
        }
        self.open = true;
        self.browsing = false;
        self.came_from = window.focused(cx);
        self.input.update(cx, |input, cx| {
            input.set_placeholder(self.placeholder.clone(), window, cx);
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.search(cx);
        // the bar comes in at its own size, the list with it
        self.height = Tween::at(self.height.target());
        cx.emit(CommandRunnerEvent::Opened);
        cx.notify();
    }

    /// Close the runner, run nothing, and give the keyboard back to where
    /// it was.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        // whoever took the keyboard from the bar meanwhile keeps it
        if self.input.read(cx).focus_handle(cx).is_focused(window) {
            // kept until the next opening: the rows on their way out still
            // look their shortcuts up from there
            match &self.came_from {
                Some(handle) => handle.focus(window, cx),
                None => window.blur(cx),
            }
        }
        cx.emit(CommandRunnerEvent::Closed);
        cx.notify();
    }

    /// Open a closed runner and close an open one.
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.close(window, cx);
        } else {
            self.open(window, cx);
        }
    }

    /// The command Enter would run.
    fn chosen(&self) -> Option<&Command> {
        let at = (self.selected < self.choosable).then_some(self.selected)?;
        Some(&self.commands[self.matches[at].index])
    }

    /// Whether suggestions, or the word that there are none, are to show.
    fn listing(&self, cx: &App) -> bool {
        self.browsing || self.show_all || !self.input.read(cx).value().trim().is_empty()
    }

    /// Fill `matches` from what is typed and choose the first.
    fn search(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value();
        let place = |command: &Command| self.recent.iter().position(|id| *id == command.id);
        let mut matches: Vec<Match> = if !text.trim().is_empty() {
            let searched: Vec<Searched> = self
                .commands
                .iter()
                .map(|command| Searched {
                    name: &command.name,
                    keywords: command.keywords.iter().map(AsRef::as_ref).collect(),
                    description: &command.description,
                    boost: place(command)
                        .map_or(0.0, |n| RECENT_BOOST * RECENT_FADE.powi(n as i32)),
                })
                .collect();
            rank(&text, &searched)
        } else if self.listing(cx) {
            let mut all: Vec<usize> = (0..self.commands.len()).collect();
            // a stable sort: those that never ran keep the app's order
            all.sort_by_key(|&i| place(&self.commands[i]).unwrap_or(usize::MAX));
            all.into_iter()
                .map(|index| Match {
                    index,
                    score: 0.0,
                    marks: Vec::new(),
                })
                .collect()
        } else {
            Vec::new()
        };
        matches.sort_by_key(|m| self.commands[m.index].disabled);
        self.choosable = matches
            .iter()
            .filter(|m| !self.commands[m.index].disabled)
            .count();
        self.matches = matches;
        self.selected = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn select(&mut self, at: usize, cx: &mut Context<Self>) {
        if at < self.choosable && at != self.selected {
            self.selected = at;
            self.scroll.scroll_to_item(at, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    /// Move the choice by one, round the ends. With nothing listed yet,
    /// list everything.
    fn step(&mut self, back: bool, cx: &mut Context<Self>) {
        if !self.listing(cx) {
            self.browsing = true;
            self.search(cx);
        } else if self.choosable > 0 {
            let by = if back { self.choosable - 1 } else { 1 };
            self.select((self.selected + by) % self.choosable, cx);
        }
    }

    /// Move the choice by a listful and stop at the ends.
    fn page(&mut self, back: bool, cx: &mut Context<Self>) {
        let last = self.choosable.saturating_sub(1);
        let at = if back {
            self.selected.saturating_sub(self.max_rows)
        } else {
            (self.selected + self.max_rows).min(last)
        };
        self.select(at, cx);
    }

    /// Close, and then run the chosen command from where the keyboard was.
    fn run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(command) = self.chosen().filter(|_| self.open).cloned() else {
            return;
        };
        self.recent.retain(|id| *id != command.id);
        self.recent.insert(0, command.id.clone());
        self.recent.truncate(RECENT_KEPT);
        // the keyboard is back where it was before the action is sent
        self.close(window, cx);
        cx.emit(CommandRunnerEvent::Ran(command.id));
        match command.effect {
            Effect::Action(action) => window.dispatch_action(action.boxed_clone(), cx),
            // after this update, so that the command may open the runner
            // or change its commands
            Effect::Call(run) => window.defer(cx, move |window, cx| run(window, cx)),
        }
    }

    /// The shortcut a command shows, if it has one.
    fn shortcut_of(&self, command: &Command, window: &Window, cx: &App) -> Option<SharedString> {
        if let Some(keys) = &command.shortcut {
            return Some(written_keys(keys, cx)).filter(|keys| !keys.is_empty());
        }
        let Effect::Action(action) = &command.effect else {
            return None;
        };
        let action = action.as_ref();
        // the key that works where the keyboard was, or else one that works
        // anywhere
        let binding = self
            .came_from
            .as_ref()
            .and_then(|from| window.highest_precedence_binding_for_action_in(action, from))
            .or_else(|| {
                window
                    .highest_precedence_binding_for_action_in_context(action, KeyContext::default())
            })?;
        let keys: Vec<String> = binding
            .keystrokes()
            .iter()
            .map(|key| {
                // as it was bound, not as the keyboard reports it
                Kbd::format(&Keystroke {
                    modifiers: *key.modifiers(),
                    key: key.key().into(),
                    key_char: None,
                })
            })
            .collect();
        Some(keys.join(" ").into())
    }

    /// The rows of the list in view.
    fn rows(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Stateful<Div>> {
        range
            .filter(|&at| at < self.matches.len())
            .map(|at| self.row(at, window, cx))
            .collect()
    }

    fn row(&self, at: usize, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = pal(cx);
        let s = theme::sizes(cx);
        let found = &self.matches[at];
        let command = &self.commands[found.index];
        let selected = at == self.selected && !command.disabled;
        let shortcut = self.shortcut_of(command, window, cx);
        // where letters matched they are bright and the rest steps back
        let ink = if found.marks.is_empty() {
            p.ink
        } else {
            p.ink_2
        };
        let bright = HighlightStyle {
            color: Some(p.pure_white.into()),
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        };
        let name = StyledText::new(command.name.clone())
            .with_highlights(found.marks.iter().map(|range| (range.clone(), bright)));
        let mark = Mark::new(Role::ListBoxOption, command.name.clone())
            .value(match &shortcut {
                Some(keys) if command.description.is_empty() => keys.clone(),
                Some(keys) => format!("{} ({keys})", command.description).into(),
                None => command.description.clone(),
            })
            .selected(selected)
            .disabled(command.disabled);
        div()
            .id(command.id.clone())
            .role(Role::ListBoxOption)
            .aria_label(command.name.clone())
            .aria_selected(selected)
            .w_full()
            .h(row_height(cx))
            .px(s.space_l)
            .flex()
            .items_center()
            .gap(s.space_xl)
            .skin(
                Skin::new(row_radius(cx)).when(selected, |s| s.fill(fade(accent(cx), CHOSEN_FILL))),
                cx,
            )
            .when(command.disabled, |d| {
                d.opacity(crate::focus::DISABLED_OPACITY)
            })
            .children(command.icon.clone().map(|icon| {
                div()
                    .size(s.button_h)
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .skin(Skin::new(s.r_control).fill(p.chip), cx)
                    .child(
                        icon.with_size(theme::scaled(16.0, cx))
                            .text_color(if selected { p.pure_white } else { p.icon }),
                    )
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .text_size(pt(theme::TEXT_BODY, cx))
                            .line_height(pt(18.0, cx))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ink)
                            .child(name),
                    )
                    .when(!command.description.is_empty(), |d| {
                        d.child(
                            div()
                                .truncate()
                                .text_size(pt(theme::TEXT_SMALL, cx))
                                .line_height(pt(16.0, cx))
                                .text_color(if selected { p.ink_2 } else { p.muted })
                                .child(command.description.clone()),
                        )
                    }),
            )
            .children(shortcut.map(|keys| {
                div()
                    .flex_none()
                    .px(s.space_s)
                    .py(s.space_xxs)
                    .skin(Skin::new(s.r_control).fill(p.chip), cx)
                    .text_size(pt(theme::TEXT_SMALL, cx))
                    .line_height(pt(16.0, cx))
                    .text_color(p.ink_2)
                    .child(keys)
            }))
            .mark(mark)
            .when(!command.disabled, |d| {
                d.cursor_pointer()
                    // a move and not a hover: a list that grows under a
                    // still pointer does not take the choice from the first
                    .on_mouse_move(cx.listener(move |this, _, _, cx| this.select(at, cx)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.selected = at;
                        this.run(window, cx);
                    }))
            })
    }
}

/// The bar's height, and with it the full round of its corners.
fn bar_height(cx: &App) -> Pixels {
    theme::scaled(2.0 * RADIUS, cx)
}

/// A suggestion's height: two lines of text and the room around them, which
/// is the density's.
fn row_height(cx: &App) -> Pixels {
    theme::scaled(34.0, cx) + theme::sizes(cx).space_m * 2.0
}

/// The list's padding.
fn list_pad(cx: &App) -> Pixels {
    theme::sizes(cx).space_m
}

/// A row's corners, which run along the bar's.
fn row_radius(cx: &App) -> Pixels {
    theme::scaled(RADIUS, cx) - list_pad(cx)
}

impl Render for CommandRunner {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let (target, seconds) = if self.open {
            (1.0, OPEN_S)
        } else {
            (0.0, CLOSE_S)
        };
        let (shown, moving) = self.shown.step_over(target, now, reduce, seconds);
        if !self.open && shown <= 0.0 {
            return div().into_any_element();
        }

        let s = theme::sizes(cx);
        let p = pal(cx);
        let content = crate::window_frame::content(window, cx);
        let view = content.size;
        let edge = theme::scaled(theme::EDGE, cx);
        let (bar_h, row_h, pad) = (bar_height(cx), row_height(cx), list_pad(cx));
        let top = (view.height * TOP_SHARE).round();

        // as many rows as fit above the window's edge
        let room = (view.height - top - bar_h - pad * 2.0 - edge) / row_h;
        let fits = (room.floor().max(1.0) as usize).min(self.max_rows);
        let listing = self.listing(cx);
        let rows = self.matches.len();
        let list_h = if listing {
            row_h * rows.clamp(1, fits) as f32 + pad * 2.0
        } else {
            px(0.0)
        };
        // while it leaves, the list keeps the height it had
        let goal = if self.open {
            f32::from(list_h)
        } else {
            self.height.target()
        };
        let (height, growing) = self.height.step_over(goal, now, reduce, GROW_S);
        if moving || growing {
            window.request_animation_frame();
        }

        let width = theme::scaled(WIDTH, cx).min((view.width - edge * 2.0).max(px(0.0)));
        let width = width * motion::lerp(1.0 - ENTER_SHRINK, 1.0, shown);
        let rise = theme::scaled(ENTER_RISE, cx) * (1.0 - shown);

        let bar = div()
            .h(bar_h)
            .flex_none()
            .flex()
            .items_center()
            .gap(s.space_l)
            .px(theme::scaled(18.0, cx))
            .child(
                Icon::new(IconName::Search)
                    .with_size(theme::scaled(20.0, cx))
                    .text_color(p.muted),
            )
            .child(
                Input::new(&self.input)
                    .appearance(false)
                    .aria_label(self.placeholder.clone())
                    .px(px(0.0))
                    .h(bar_h)
                    .flex_1()
                    .text_size(pt(TEXT_QUERY, cx))
                    .line_height(pt(TEXT_QUERY * 1.4, cx)),
            );

        let list = (listing || height > 0.0).then(|| {
            let body = if rows == 0 {
                div()
                    .h(row_h)
                    .flex()
                    .items_center()
                    .px(s.space_l)
                    .text_size(pt(theme::TEXT_BODY, cx))
                    .text_color(p.muted)
                    .when(listing, |d| d.child("No matching command"))
                    .into_any_element()
            } else {
                uniform_list("commands", rows, cx.processor(Self::rows))
                    .track_scroll(&self.scroll)
                    .h(row_h * rows.min(fits) as f32)
                    .w_full()
                    .into_any_element()
            };
            div()
                .h(px(height))
                .flex_none()
                .overflow_hidden()
                .border_t_1()
                .border_color(p.hairline)
                .child(div().p(pad).child(body))
        });

        // over what shows through, words read badly: with no picture behind
        // the glass it is solid
        let radius = f32::from(theme::scaled(RADIUS, cx));
        let solid = crate::frost::backdrop_in(window, cx).is_none();
        let open = self.open;
        let glass = if solid {
            filled_glass(radius, p.glass_rgb, cx)
        } else {
            frosted_glass(radius, cx)
        };
        let panel = glass
            .id("command-runner")
            .role(Role::Dialog)
            .aria_label("Command runner")
            .absolute()
            .left(((view.width - width) / 2.0).round())
            .top(top - rise)
            .w(width)
            .flex()
            .flex_col()
            .overflow_hidden()
            .opacity(shown)
            .font_family(theme::FONT)
            .text_color(p.ink)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &Next, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &Previous, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &NextPage, _, cx| this.page(false, cx)))
            .on_action(cx.listener(|this, _: &PreviousPage, _, cx| this.page(true, cx)))
            .on_action(cx.listener(|this, _: &Run, window, cx| this.run(window, cx)))
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.close(window, cx)))
            // a press on it is not one beside it, and does not take the
            // keyboard from the bar
            .on_any_mouse_down(|_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .child(bar)
            .children(list)
            .mark(Mark::new(Role::Dialog, "Command runner"));

        // over the whole window wherever the app put the runner
        deferred(
            anchored().position(content.origin).child(
                div()
                    .relative()
                    .w(view.width)
                    .h(view.height)
                    // the window under it is out of reach while it is open;
                    // one that is leaving is no longer in the way
                    .when(open, |d| {
                        d.occlude()
                            .on_any_mouse_down(cx.listener(|this, _, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                                this.close(window, cx);
                            }))
                    })
                    .child(panel),
            ),
        )
        .with_priority(PRIORITY)
        .into_any_element()
    }
}

/// Over gpui-component's menus and popovers, which are drawn at 100, and
/// under its dialogs, which start at 1000 and keep the window to
/// themselves.
const PRIORITY: usize = 101;
