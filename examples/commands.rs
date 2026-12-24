//! The command runner over a small modeling app: Cmd-Shift-P (Ctrl-Shift-P
//! off macOS) opens it, and a few letters find the command.
//!
//! ```text
//! cargo run --example commands
//! ```
//!
//! - Try `collapse`, `cal` (its initials), `merge` (a keyword of Join
//!   bodies) or `collpase` (a slip).
//! - Most commands are actions, so the list shows the key each is bound to
//!   and the key does the same as the command. The theme commands are
//!   closures with no key.
//! - Join bodies needs two selected bodies: until then it is listed last
//!   and dimmed. The view hands the runner new commands when that changes.
//! - Down in the empty bar lists everything, the last used first.

mod common;

use std::sync::Arc;
use std::time::Instant;

use gpui_glass::command_runner;
use gpui_glass::prelude::*;
use gpui_glass::settings::{ZoomIn, ZoomOut, ZoomReset};

actions!(
    modeler,
    [
        CollapseLayers,
        ExpandLayers,
        JoinBodies,
        DuplicateBodies,
        DeleteBodies,
        SelectAll,
        ClearSelection,
        ToggleGrid,
        Undo,
        Redo
    ]
);

/// The held key of the app's shortcuts, as each platform has it.
macro_rules! key {
    ($rest:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $rest)
        } else {
            concat!("ctrl-", $rest)
        }
    };
}

/// The key context the app's shortcuts are bound in.
const CONTEXT: &str = "Modeler";

/// Lines across the scene when the grid is on, this far apart.
const GRID: f32 = 48.0;

#[derive(Clone, PartialEq)]
struct Body {
    name: String,
    selected: bool,
}

#[derive(Clone, PartialEq)]
struct Layer {
    name: &'static str,
    open: bool,
    bodies: Vec<Body>,
}

/// What undo goes back through.
#[derive(Clone, PartialEq)]
struct Model {
    layers: Vec<Layer>,
    grid: bool,
}

impl Model {
    fn new() -> Self {
        let layer = |name, bodies: &[&str]| Layer {
            name,
            open: true,
            bodies: bodies
                .iter()
                .map(|name| Body {
                    name: name.to_string(),
                    selected: false,
                })
                .collect(),
        };
        Model {
            layers: vec![
                layer("Housing", &["Shell", "Lid", "Boss"]),
                layer("Drive", &["Motor", "Shaft"]),
                layer("Fasteners", &["Bolt", "Washer", "Nut"]),
            ],
            grid: false,
        }
    }

    fn bodies(&mut self) -> impl Iterator<Item = &mut Body> {
        self.layers.iter_mut().flat_map(|layer| &mut layer.bodies)
    }

    fn selected(&self) -> usize {
        let bodies = self.layers.iter().flat_map(|layer| &layer.bodies);
        bodies.filter(|body| body.selected).count()
    }

    /// The first selected body takes the others in.
    fn join(&mut self) {
        let mut first = true;
        for layer in &mut self.layers {
            layer
                .bodies
                .retain(|body| !body.selected || std::mem::take(&mut first));
        }
    }

    fn duplicate(&mut self) {
        for layer in &mut self.layers {
            let copies: Vec<Body> = layer
                .bodies
                .iter_mut()
                .filter(|body| body.selected)
                .map(|body| {
                    body.selected = false;
                    Body {
                        name: format!("{} copy", body.name),
                        selected: true,
                    }
                })
                .collect();
            layer.bodies.extend(copies);
        }
    }
}

struct Modeler {
    model: Model,
    history: History<Model>,
    runner: Entity<CommandRunner>,
    /// The commands act where the keyboard is, so the app has a place for
    /// it.
    focus: FocusHandle,
    picture: Arc<RenderImage>,
    shot: common::Shot,
}

impl Modeler {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let model = Model::new();
        let mut history = History::new("Opened");
        history.settle(model.clone());
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let commands = commands(&model);
        Modeler {
            model,
            history,
            runner: cx.new(|cx| CommandRunner::new(window, cx).commands(commands)),
            focus,
            picture: common::backdrop(),
            shot: common::Shot::default(),
        }
    }

    /// Change the model, as one step to undo.
    fn edit(&mut self, name: &str, cx: &mut Context<Self>, change: impl FnOnce(&mut Model)) {
        change(&mut self.model);
        self.history
            .record(self.model.clone(), |_| name.to_string(), Instant::now());
        self.changed(cx);
    }

    /// The runner's commands follow the model: what can be joined, say.
    fn changed(&mut self, cx: &mut Context<Self>) {
        let commands = commands(&self.model);
        self.runner
            .update(cx, |runner, cx| runner.set_commands(commands, cx));
        cx.notify();
    }

    fn layers_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = div().flex().flex_col().gap(sizes(cx).space_s);
        for (l, layer) in self.model.layers.iter().enumerate() {
            let mut group = controls::Collapsing::new(layer.name, layer.name)
                .open(layer.open)
                .detail(layer.bodies.len().to_string())
                .on_toggle(cx.bind(move |app, open| app.model.layers[l].open = open));
            for (b, body) in layer.bodies.iter().enumerate() {
                group = group.child(controls::checkbox_row(
                    SharedString::from(format!("{}-{b}", layer.name)),
                    body.name.clone(),
                    body.selected,
                    cx.bind_with(move |app, on, _, cx| {
                        app.model.layers[l].bodies[b].selected = on;
                        app.changed(cx);
                    }),
                    cx,
                ));
            }
            rows = rows.child(group);
        }
        GlassPanel::<()>::new("layers", 260.0, "Layers").body(rows)
    }
}

/// What the runner offers for `model`.
fn commands(model: &Model) -> Vec<Command> {
    let selected = model.selected();
    let theme = |preset: ThemePreset| {
        Command::new(
            format!("theme-{}", preset.name()),
            format!("Theme: {}", preset.name()),
            move |_, cx| settings::change(cx, |s| s.colors = preset.colors()),
        )
        .description("Change the colors of the interface.")
        .icon(Glyph::Sliders)
    };
    let mut commands = vec![
        Command::action("Collapse all layers", CollapseLayers)
            .description("Close every group in the layer list.")
            .keywords(["fold", "close", "hide"])
            .icon(Glyph::Layers),
        Command::action("Expand all layers", ExpandLayers)
            .description("Open every group in the layer list.")
            .keywords(["unfold", "open", "show"])
            .icon(Glyph::Layers),
        Command::action("Join bodies", JoinBodies)
            .description("Merge the selected bodies into one.")
            .keywords(["merge", "union", "combine"])
            .icon(Glyph::Group)
            .disabled(selected < 2),
        Command::action("Duplicate bodies", DuplicateBodies)
            .description("Copy the selected bodies in place.")
            .keywords(["copy", "clone"])
            .icon(Glyph::Cube)
            .disabled(selected == 0),
        Command::action("Delete bodies", DeleteBodies)
            .description("Remove the selected bodies.")
            .keywords(["remove"])
            .icon(Glyph::Trash)
            .disabled(selected == 0),
        Command::action("Select all", SelectAll)
            .description("Select every body in every layer.")
            .icon(Glyph::Pointer),
        Command::action("Clear selection", ClearSelection)
            .description("Select nothing.")
            .keywords(["deselect", "none"])
            .icon(Glyph::Pointer)
            .disabled(selected == 0),
        Command::action("Toggle grid", ToggleGrid)
            .description("Show or hide the grid over the scene.")
            .icon(Glyph::Crosshair),
        Command::action("Undo", Undo)
            .description("Take back the last change to the model.")
            .icon(Glyph::Reset),
        Command::action("Redo", Redo)
            .description("Make the change that was taken back again.")
            .icon(Glyph::Step),
        // the crate's own actions are commands too
        Command::action("Zoom in", ZoomIn)
            .description("Make the interface larger.")
            .keywords(["scale", "bigger"])
            .icon(Glyph::Plus),
        Command::action("Zoom out", ZoomOut)
            .description("Make the interface smaller.")
            .keywords(["scale", "smaller"])
            .icon(Glyph::Scale),
        Command::action("Reset zoom", ZoomReset)
            .description("Put the interface back at 100%.")
            .keywords(["scale"])
            .icon(Glyph::Reset),
    ];
    commands.extend(ThemePreset::ALL.map(theme));
    commands
}

/// Thin lines across the window.
fn grid(cx: &App) -> impl IntoElement {
    let color = pal(cx).bar_track;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let mut line = |x: f32, y: f32, w: f32, h: f32| {
                let at = bounds.origin + point(px(x), px(y));
                window.paint_quad(fill(Bounds::new(at, size(px(w), px(h))), color));
            };
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            for i in 1..=(w / GRID) as usize {
                line(i as f32 * GRID, 0.0, 1.0, h);
            }
            for i in 1..=(h / GRID) as usize {
                line(0.0, i as f32 * GRID, w, 1.0);
            }
        },
    )
    .absolute()
    .inset_0()
}

impl Render for Modeler {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        gpui_glass::debug::record(cx, "selected", self.model.selected());
        gpui_glass::debug::record(cx, "grid", self.model.grid);
        let hint = if cfg!(target_os = "macos") {
            "⇧⌘P runs a command"
        } else {
            "Ctrl+Shift+P runs a command"
        };
        common::root(cx)
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|app, _: &CollapseLayers, _, cx| {
                app.edit("Collapse", cx, |m| {
                    m.layers.iter_mut().for_each(|l| l.open = false)
                })
            }))
            .on_action(cx.listener(|app, _: &ExpandLayers, _, cx| {
                app.edit("Expand", cx, |m| {
                    m.layers.iter_mut().for_each(|l| l.open = true)
                })
            }))
            .on_action(
                cx.listener(|app, _: &JoinBodies, _, cx| app.edit("Join bodies", cx, Model::join)),
            )
            .on_action(cx.listener(|app, _: &DuplicateBodies, _, cx| {
                app.edit("Duplicate bodies", cx, Model::duplicate)
            }))
            .on_action(cx.listener(|app, _: &DeleteBodies, _, cx| {
                app.edit("Delete bodies", cx, |m| {
                    for layer in &mut m.layers {
                        layer.bodies.retain(|body| !body.selected);
                    }
                })
            }))
            .on_action(cx.listener(|app, _: &SelectAll, _, cx| {
                app.edit("Select", cx, |m| m.bodies().for_each(|b| b.selected = true))
            }))
            .on_action(cx.listener(|app, _: &ClearSelection, _, cx| {
                app.edit("Select", cx, |m| {
                    m.bodies().for_each(|b| b.selected = false)
                })
            }))
            .on_action(
                cx.listener(|app, _: &ToggleGrid, _, cx| {
                    app.edit("Grid", cx, |m| m.grid = !m.grid)
                }),
            )
            .on_action(cx.listener(|app, _: &Undo, _, cx| {
                if let Some(model) = app.history.undo().cloned() {
                    app.model = model;
                    app.changed(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &Redo, _, cx| {
                if let Some(model) = app.history.redo().cloned() {
                    app.model = model;
                    app.changed(cx);
                }
            }))
            .child(common::scene(self.picture.clone(), common::PICTURE))
            .children(self.model.grid.then(|| grid(cx)))
            .child(common::place(24.0, 24.0, self.layers_panel(cx)))
            .child(
                div()
                    .absolute()
                    .bottom(px(20.0))
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(widgets::caption(hint, cx)),
            )
            // last, so that it is drawn over the rest
            .child(self.runner.clone())
    }
}

fn main() {
    common::run(
        "gpui-glass: commands",
        [1100.0, 720.0],
        Assets::new(),
        |cx| {
            settings::init(cx, InterfaceSettings::default());
            command_runner::bind_key(cx, command_runner::TOGGLE_KEY);
            // in the app's own context, so that Backspace in the runner
            // takes a letter back and deletes no body
            let app = Some(CONTEXT);
            cx.bind_keys([
                KeyBinding::new(key!("shift-["), CollapseLayers, app),
                KeyBinding::new(key!("shift-]"), ExpandLayers, app),
                KeyBinding::new(key!("j"), JoinBodies, app),
                KeyBinding::new(key!("d"), DuplicateBodies, app),
                KeyBinding::new("delete", DeleteBodies, app),
                KeyBinding::new("backspace", DeleteBodies, app),
                KeyBinding::new(key!("a"), SelectAll, app),
                KeyBinding::new(key!("shift-a"), ClearSelection, app),
                KeyBinding::new(key!("g"), ToggleGrid, app),
                KeyBinding::new(key!("z"), Undo, app),
                KeyBinding::new(key!("shift-z"), Redo, app),
            ]);
        },
        Modeler::new,
    );
}
