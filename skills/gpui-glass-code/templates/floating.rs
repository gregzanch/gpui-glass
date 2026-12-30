//! A scene that fills the window, panels the user moves over it, a toolbar
//! at the bottom, and a simulation that plays, pauses and steps.
//!
//! The app drops balls in a box. Keep the shape, replace the balls: the
//! numbered comments say what goes where.

use std::rc::Rc;

use gpui_glass::bind::PressHandler;
use gpui_glass::debug::{Mark, Marked};
use gpui_glass::panels::PaneContent;
use gpui_glass::prelude::*;
use gpui_glass::viewport::{Gesture, Up};

// 1. The domain: plain Rust, no gpui.

/// Steps of the simulation in a second.
const RATE: f64 = 120.0;
/// Half the box's side, in meters. A scene unit is a meter.
const HALF: f32 = 1.5;

#[derive(Clone)]
struct Ball {
    id: u64, // stays the same when others are removed
    name: String,
    color: [u8; 3], // red, green, blue
    radius: f64,    // cm
    at: [f32; 3],   // m
    speed: f32,     // m/s, up
}

impl Ball {
    fn new(id: u64) -> Self {
        let along = (id as f32 * 0.7) % 2.0 - 1.0;
        Ball {
            id,
            name: format!("Ball {id}"),
            color: [94, 160, 255],
            radius: 10.0,
            at: [along, -along * 0.6, 2.0],
            speed: 0.0,
        }
    }

    fn step(&mut self) {
        let dt = (1.0 / RATE) as f32;
        self.speed -= 9.81 * dt;
        self.at[2] += self.speed * dt;
        if self.at[2] < 0.0 {
            self.at[2] = 0.0;
            self.speed = -self.speed * 0.9;
        }
    }
}

// 2. The panels: one name for each, and where it starts.

#[derive(Clone, Copy, Debug, PartialEq)]
enum Panel {
    Balls,
    Ball,
    Time,
}

impl Pane for Panel {
    /// Every panel, once.
    const FIXED: &'static [Self] = &[Panel::Balls, Panel::Ball, Panel::Time];

    fn width(self) -> f32 {
        280.0
    }

    /// The name in a saved layout: letters, digits and underscores.
    fn key(self) -> Option<&'static str> {
        Some(match self {
            Panel::Balls => "balls",
            Panel::Ball => "ball",
            Panel::Time => "time",
        })
    }

    /// Panels in one `vec!` share a frame as tabs.
    fn default_groups() -> Vec<(Vec<Self>, PanelAnchor)> {
        vec![
            (vec![Panel::Balls], PanelAnchor::Left(0)),
            (vec![Panel::Ball], PanelAnchor::Right(0)),
            (vec![Panel::Time], PanelAnchor::Right(1)),
        ]
    }
}

impl Titled for Panel {
    fn title(self) -> &'static str {
        match self {
            Panel::Balls => "Balls",
            Panel::Ball => "Selected ball",
            Panel::Time => "Time",
        }
    }
}

// 3. The keys. A key without Cmd or Ctrl must leave text boxes alone.

actions!(balls, [Delete]);

const CONTEXT: &str = "Balls";

const TOOLS: &[(Gesture, &str)] = &[(Gesture::Orbit, "O"), (Gesture::Pan, "H")];

/// Called once, in `main`.
fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Delete, Some(CONTEXT)),
        KeyBinding::new("delete", Delete, Some(CONTEXT)),
    ]);
}

// 4. The view: everything the window shows is a field here.

/// The camera at the start, and after a double click on the scene.
const HOME: Camera = Camera::new(140.0).with_up(Up::Z).turned(0.7, 0.4);

struct Main {
    focus: FocusHandle,
    layout: Entity<PanelLayout<Panel>>,
    run: Entity<RunLoop>,
    camera: Camera,
    tool: Gesture,
    balls: Vec<Ball>,
    chosen: Option<u64>, // a ball's id
    next: u64,
    trails: bool,
    pace: f64, // times real time
}

impl Main {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        // the loop says how many steps are due, the view takes them
        let run = run::drive(RATE, cx, |main: &mut Main, steps, _| {
            for _ in 0..steps {
                main.balls.iter_mut().for_each(Ball::step);
            }
        });
        Main {
            focus,
            layout: cx.new(|_| PanelLayout::default()),
            run,
            camera: HOME,
            tool: Gesture::Orbit,
            balls: (1..4).map(Ball::new).collect(),
            chosen: Some(1),
            next: 4,
            trails: true,
            pace: 1.0,
        }
    }

    fn add(&mut self) {
        self.balls.push(Ball::new(self.next));
        self.chosen = Some(self.next);
        self.next += 1;
    }

    fn delete(&mut self) {
        self.balls.retain(|ball| Some(ball.id) != self.chosen);
        self.chosen = None;
    }

    /// Changes the chosen ball, if there is one.
    fn edit(&mut self, change: impl FnOnce(&mut Ball)) {
        let chosen = self.chosen;
        if let Some(ball) = self.balls.iter_mut().find(|b| Some(b.id) == chosen) {
            change(ball);
        }
    }

    // 5. The scene. `paint` runs later, so it takes copies.

    fn scene(&self, cx: &mut Context<Self>) -> Viewport {
        let balls: Rc<[Ball]> = self.balls.as_slice().into();
        let (chosen, trails) = (self.chosen, self.trails);
        Viewport::new("scene", self.camera)
            .absolute()
            .inset_0()
            .home(HOME)
            .drag(MouseButton::Left, self.tool)
            .scale_range(30.0, 900.0)
            .on_change(cx.listener(|main, camera: &Camera, _, cx| {
                main.camera = *camera;
                cx.notify();
            }))
            .paint(move |draw, cx| {
                draw.ground(6, HALF / 3.0);
                draw.axes(HALF);
                for ball in balls.iter() {
                    if trails {
                        let [x, y, z] = ball.at;
                        draw.line([x, y, 0.0], [x, y, z], 1.0, pal(cx).muted);
                    }
                    if Some(ball.id) == chosen {
                        draw.dot(ball.at, ball.radius as f32 + 3.0, accent(cx));
                    }
                    draw.dot(ball.at, ball.radius as f32, color(ball.color));
                }
            })
    }

    // 6. The panels' contents. A header button must keep its press.

    fn list(&self, cx: &mut Context<Self>) -> PaneContent {
        let add = widgets::icon_button(
            "add",
            Glyph::Plus,
            26.0,
            ButtonLook::Chip,
            cx.press(Main::add),
            cx,
        )
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let rows = self.balls.iter().map(|ball| {
            let id = ball.id;
            let choose: PressHandler = cx.press(move |main| main.chosen = Some(id));
            row(ball, self.chosen == Some(id), choose, cx)
        });
        let rows = div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_xs)
            .children(rows.collect::<Vec<_>>());
        PaneContent::new(rows).actions(add)
    }

    fn details(&self, cx: &mut Context<Self>) -> Div {
        let Some(ball) = self.balls.iter().find(|b| Some(b.id) == self.chosen) else {
            return widgets::note("Choose a ball in the list", cx);
        };
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(
                widgets::text_row(
                    "name",
                    "Name",
                    &ball.name,
                    cx.bind(|main, name| main.edit(|ball| ball.name = name)),
                )
                .placeholder("Ball name"),
            )
            .child(
                NumberField::with_unit("radius", "Radius", ball.radius, Unit::new("cm").up_to(1))
                    .on_change(cx.bind_value(|main, v| main.edit(|ball| ball.radius = v.max(1.0)))),
            )
            .child(color_swatch(
                "color",
                ball.color,
                cx.bind(|main, color| main.edit(|ball| ball.color = color)),
            ))
            .child(widgets::chip_button(
                "delete",
                "Delete ball",
                cx.press(Main::delete),
                cx,
            ))
    }

    fn time(&self, cx: &mut Context<Self>) -> Div {
        let seconds = self.run.read(cx).steps() as f64 / RATE;
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_s)
            .child(
                SliderRow::new(
                    "pace",
                    "Speed",
                    self.pace,
                    SliderSpec::new(0.1, 4.0, |v| format!("{v:.1}\u{d7}")).with_default(1.0),
                )
                // the run loop is another entity, so this needs the context
                .on_change(cx.bind_with(|main, edit: SliderEdit, _, cx| {
                    main.pace = edit.value;
                    main.run.update(cx, |run, cx| run.set_speed(edit.value, cx));
                })),
            )
            .child(widgets::caption(format!("{seconds:.1} s"), cx))
    }

    // 7. The toolbar. It tells the layout where it is, so panels keep off it.

    fn toolbar(&self, cx: &mut Context<Self>) -> Toolbar {
        let layout = self.layout.clone();
        let tool = |id: &'static str, icon, tool, key, cx: &mut Context<Self>| {
            ToolButton::new(id, icon)
                .label(id)
                .shortcut(key)
                .selected(self.tool == tool)
                .on_click(cx.press(move |main| main.tool = tool))
        };
        Toolbar::new("toolbar")
            .edge(ToolbarEdge::Bottom)
            .on_bounds(move |bounds, cx| layout.update(cx, |l, _| l.set_dock(bounds)))
            .tools(run::transport(&self.run, cx)) // play or pause, and step
            .divider()
            .tool(tool("Orbit", Glyph::Orbit, Gesture::Orbit, "O", cx))
            .tool(tool("Pan", Glyph::Hand, Gesture::Pan, "H", cx))
            .divider()
            .tool(
                ToolButton::new("trails", Glyph::Ruler)
                    .label("Height lines")
                    .toggled(self.trails)
                    .on_click(cx.press(|main| main.trails = !main.trails)),
            )
            .readout(format!("{} balls", self.balls.len()))
    }
}

/// A color of the data, for text, a background or a scene.
fn color([r, g, b]: [u8; 3]) -> Hsla {
    theme::rgb8(r, g, b).into()
}

/// A list row of your own that can be pressed. It needs an id made from the
/// item, `key_stop` for Tab and Return, and a mark for tests.
fn row(ball: &Ball, on: bool, choose: PressHandler, cx: &App) -> impl IntoElement {
    let (p, s) = (pal(cx), theme::sizes(cx));
    div()
        .id(("ball", ball.id))
        .h(s.row_h)
        .px(s.space_s)
        .flex()
        .items_center()
        .gap(s.space_s)
        .rounded(s.r_control)
        .cursor_pointer()
        .when(on, |d| d.bg(p.segment_on))
        .hover(|d| d.bg(p.chip_hover))
        .text_size(pt(theme::TEXT_BODY, cx))
        .text_color(if on { p.ink } else { p.ink_2 })
        .on_click(move |_, window, cx| choose(window, cx))
        .child(div().size(s.space_m).rounded_full().bg(color(ball.color)))
        .child(ball.name.clone())
        .key_stop(cx)
        .mark(Mark::button(ball.name.clone()).selected(on))
}

// 8. The window, in this order: scene, panels, toolbar.

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // for the debug dump, which does not name the density itself
        gpui_glass::debug::record(cx, "density", settings::get(cx).density.key());
        let scene = self.scene(cx);
        let toolbar = self.toolbar(cx);
        let panels = Panels::new(&self.layout).show(window, cx, |panel, cx| match panel {
            Panel::Balls => self.list(cx),
            Panel::Ball => PaneContent::new(self.details(cx)),
            Panel::Time => PaneContent::new(self.time(cx)),
        });
        app::root(cx)
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|main, _: &Delete, _, cx| {
                main.delete();
                cx.notify();
            }))
            .on_key_down(cx.listener(|main, e: &KeyDownEvent, window, cx| {
                // not while a text box has the focus
                if !main.focus.is_focused(window) {
                    return;
                }
                if let Some(tool) = tool_for_key(&e.keystroke, TOOLS) {
                    main.tool = tool;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(scene)
            .child(panels)
            .child(toolbar)
    }
}

/// The look at the start. Set the variable to check the app at another scale
/// and density: `GLASS_SETTINGS="1|scale=1.25 density=compact" cargo run`.
/// An app that saves the look falls back on its saved line instead.
fn look() -> InterfaceSettings {
    std::env::var("GLASS_SETTINGS")
        .ok()
        .and_then(|line| InterfaceSettings::from_pref(&line))
        .unwrap_or_default()
}

fn main() {
    GlassApp::new("Balls")
        .size(1200.0, 780.0)
        .setup(|cx| {
            settings::init(cx, look());
            bind_keys(cx);
        })
        .run(Main::new);
}

// 9. The tests press the controls in a window that is never shown.
// Run them with `cargo test --features test-support`.

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use gpui_kit::test::TestQueryExt;

    fn open(cx: &mut TestAppContext) -> (Entity<Main>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
            bind_keys(cx);
        });
        let (view, cx) = cx.add_window_view(Main::new);
        cx.run_until_parked();
        // the first draw measures the panels, and a press counts from the next
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        (view, cx)
    }

    /// Press the middle of what has this label.
    fn press(label: &str, cx: &mut VisualTestContext) {
        let at = cx.update(|window, _| window.find_by_label(label).bounds().center());
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn a_ball_is_added_chosen_and_deleted(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let state = |cx: &mut VisualTestContext| {
            view.read_with(cx, |main, _| (main.balls.len(), main.chosen))
        };
        press("add", cx); // an icon button goes by its id
        assert_eq!(state(cx), (4, Some(4)));
        press("Ball 2", cx);
        assert_eq!(state(cx), (4, Some(2)));
        press("Delete ball", cx);
        assert_eq!(state(cx), (3, None));
    }

    #[gpui_kit::test]
    fn keys_reach_the_view_but_not_from_a_text_box(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        press("Ball name", cx); // a text box goes by its placeholder
        cx.simulate_keystrokes("h backspace");
        view.read_with(cx, |main, _| {
            assert!(main.tool == Gesture::Orbit);
            assert_eq!(main.balls.len(), 3);
        });

        press("Ball 2", cx);
        let focus = view.read_with(cx, |main, _| main.focus.clone());
        cx.update(|window, cx| focus.focus(window, cx));
        cx.simulate_keystrokes("h backspace");
        view.read_with(cx, |main, _| {
            assert!(main.tool == Gesture::Pan);
            assert_eq!(main.balls.len(), 2);
        });
    }

    #[gpui_kit::test]
    fn a_step_moves_the_balls(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let run = view.read_with(cx, |main, _| main.run.clone());
        run.update(cx, |run, cx| run.step(cx));
        cx.run_until_parked();
        view.read_with(cx, |main, _| assert!(main.balls[0].at[2] < 2.0));
    }
}
