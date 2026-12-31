//! One use of each widget, as an app would write it. The catalog takes the
//! text of each body as the widget's `example`, so a body is complete with
//! the prelude alone: what else it needs, it imports itself.
//!
//! The names are the ids in `entries.rs`. `DRAWN` has them all, and a test
//! draws every one.

use gpui_glass::prelude::*;

type Example = fn(&mut Window, &mut App) -> AnyElement;

macro_rules! drawn {
    ($($(#[$when:meta])* $name:ident),+ $(,)?) => {
        /// Every example, by its function's name.
        pub const DRAWN: &[(&str, Example)] = &[$(
            $(#[$when])*
            (stringify!($name), |window, cx| $name(window, cx).into_any_element()),
        )+];
    };
}

drawn! {
    window_root,
    layout,
    section,
    panels,
    pane_content,
    glass_panel,
    glass,
    frosted_glass,
    dialog_backing,
    view_transition,
    collapsing,
    reveal,
    toolbar,
    tool_button,
    toolbar_divider,
    menu_bar,
    command_runner,
    command,
    primary_button,
    split_button,
    chip_button,
    icon_button,
    square_icon_button,
    switch_row,
    checkbox_row,
    segmented,
    dropdown,
    choice_row,
    help_choice_row,
    choice_block,
    multi_select,
    color_swatch,
    slider_row,
    slider_spec,
    slider_rail,
    range_slider,
    number_field,
    variables_panel,
    text_row,
    text_area_row,
    eyebrow,
    field_label,
    caption,
    note,
    warn_note,
    help_label,
    help_caption,
    hairline,
    rich_text,
    code_block,
    liquid_text,
    #[cfg(feature = "math")]
    math,
    metric_tile,
    loader,
    loading_row,
    progress_row,
    skeleton,
    skeleton_lines,
    empty_state,
    badge,
    live_badge,
    toast_stack,
    toast,
    log_console,
    table,
    table_column,
    table_cell,
    tree,
    plot,
    plot_series,
    plot_band,
    plot_span,
    plot_annotation,
    measurement_cursors,
    plot_navigator,
    polar_plot,
    heatmap,
    color_scale,
    waveform,
    node_editor,
    node,
    timeline_editor,
    timeline_track,
    curve_editor,
    player,
    gradient_bar,
    droplets,
    live_picture,
    viewport,
    interface_settings,
}

// layout

fn window_root(_: &mut Window, cx: &mut App) -> impl IntoElement {
    app::root(cx).child(Layout::row("app").child(Section::new("main").title("Main")))
}

fn layout(_: &mut Window, cx: &mut App) -> impl IntoElement {
    Layout::row("app")
        .child(Section::new("controls").title("Controls").size(280.0))
        .child(
            Layout::column("work")
                .child(Section::new("scene").plain())
                .child(
                    Section::new("log")
                        .title("Log")
                        .size(160.0)
                        .content(widgets::note("Nothing yet.", cx)),
                ),
        )
}

fn section(_: &mut Window, cx: &mut App) -> impl IntoElement {
    Layout::row("app").child(
        Section::new("controls")
            .title("Controls")
            .size(280.0)
            .content(widgets::note("Sliders go here.", cx)),
    )
}

fn panels(window: &mut Window, cx: &mut App) -> impl IntoElement {
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum MyPane {
        Controls,
        Readout,
    }

    impl Pane for MyPane {
        const FIXED: &'static [Self] = &[MyPane::Controls, MyPane::Readout];

        fn width(self) -> f32 {
            260.0
        }

        fn key(self) -> Option<&'static str> {
            Some(match self {
                MyPane::Controls => "controls",
                MyPane::Readout => "readout",
            })
        }

        fn default_groups() -> Vec<(Vec<Self>, PanelAnchor)> {
            vec![
                (vec![MyPane::Controls], PanelAnchor::Left(0)),
                (vec![MyPane::Readout], PanelAnchor::Right(0)),
            ]
        }
    }

    impl Titled for MyPane {
        fn title(self) -> &'static str {
            match self {
                MyPane::Controls => "Controls",
                MyPane::Readout => "Readout",
            }
        }
    }

    // kept in the view
    let layout = cx.new(|_| PanelLayout::<MyPane>::default());
    Panels::new(&layout).show(window, cx, |pane, cx| match pane {
        MyPane::Controls => widgets::note("Sliders go here.", cx),
        MyPane::Readout => widgets::note("And the numbers here.", cx),
    })
}

fn pane_content(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::panels::PaneContent;

    #[derive(Clone, Copy, PartialEq, Debug)]
    struct Readout;

    impl Pane for Readout {
        const FIXED: &'static [Self] = &[Readout];

        fn width(self) -> f32 {
            260.0
        }

        fn key(self) -> Option<&'static str> {
            Some("readout")
        }

        fn default_groups() -> Vec<(Vec<Self>, PanelAnchor)> {
            vec![(vec![Readout], PanelAnchor::Right(0))]
        }
    }

    // kept in the view
    let layout = cx.new(|_| PanelLayout::<Readout>::default());
    Panels::titled(&layout, |_| "Readout".into()).show(window, cx, |_, cx| {
        PaneContent::new(widgets::note("42 Hz", cx))
            .eyebrow("Signal")
            .summary("42 Hz")
    })
}

fn glass_panel(_: &mut Window, cx: &mut App) -> impl IntoElement {
    // `()` for a panel without tabs
    GlassPanel::<()>::new("inspector", 260.0, "Inspector")
        .eyebrow("Selection")
        .body(widgets::note("Nothing is selected.", cx))
        .on_close(|_, _| { /* hide the panel */ })
}

fn glass(_: &mut Window, cx: &mut App) -> impl IntoElement {
    gpui_glass::glass::glass(theme::R_CARD, cx)
        .p(theme::sizes(cx).space_l)
        .child(widgets::note("On glass", cx))
}

fn frosted_glass(_: &mut Window, cx: &mut App) -> impl IntoElement {
    gpui_glass::glass::frosted_glass(theme::R_CARD, cx)
        .p(theme::sizes(cx).space_l)
        .child(widgets::note("Over the scene", cx))
}

fn view_transition(_: &mut Window, cx: &mut App) -> impl IntoElement {
    // the tab on show, kept in the view: a new one starts the change
    let tab = 0;
    let chip = pal(cx).chip;
    ViewTransition::new("body", tab)
        .morph(["first"], ["second"])
        .morph_style(MorphStyle::rain())
        .view(move |tab, _, _| {
            let (part, words) = match tab {
                0 => ("first", "What the first tab says."),
                _ => ("second", "And the other one."),
            };
            div()
                .p(px(14.0))
                .bg(chip)
                .morph_box()
                .child(LiquidText::new(words))
                .morph_part(part)
        })
}

fn dialog_backing(_: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::glass::dialog_backing;

    let dialog = GlassPanel::<()>::new("discard", 320.0, "Discard changes?")
        .body(widgets::primary_button("yes", "Discard", |_, _| {}, cx));
    dialog_backing(dialog, cx)
}

fn collapsing(_: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::controls::Collapsing;

    Collapsing::new("solver", "Solver")
        .detail("3 set")
        .child(widgets::note("The rows that fold away.", cx))
}

fn reveal(_: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::motion::Reveal;

    let open = true;
    Reveal::new("advanced", open).child(widgets::note("The rows that slide open.", cx))
}

// bars

fn toolbar(_: &mut Window, _: &mut App) -> impl IntoElement {
    Toolbar::new("tools")
        .edge(ToolbarEdge::Bottom)
        .modes("mode", 0, &[(0, "Edit"), (1, "Play")], |_, _, _| {})
        .divider()
        .tool(ToolButton::new("add", Glyph::Plus).label("Add"))
        .readout("100 %")
}

fn tool_button(_: &mut Window, _: &mut App) -> impl IntoElement {
    ToolButton::new("move", Glyph::Move)
        .label("Move")
        .shortcut("G")
        .selected(true)
        .on_click(|_, _| { /* choose the tool */ })
}

fn toolbar_divider(_: &mut Window, cx: &mut App) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(theme::sizes(cx).space_s)
        .child(widgets::tool_button(
            "undo",
            Glyph::Reset,
            false,
            |_, _| {},
            cx,
        ))
        .child(widgets::toolbar_divider(cx))
        .child(widgets::tool_button(
            "zoom",
            Glyph::ZoomIn,
            false,
            |_, _| {},
            cx,
        ))
}

fn menu_bar(_: &mut Window, _: &mut App) -> impl IntoElement {
    // the menus are the app's own, from `GlassApp::menus` or `cx.set_menus`
    MenuBar::new("menus")
}

fn command_runner(window: &mut Window, cx: &mut App) -> impl IntoElement {
    // kept in the view, one per window, and drawn last
    cx.new(|cx| {
        CommandRunner::new(window, cx).commands([Command::new(
            "collapse",
            "Collapse all layers",
            |_, _| { /* collapse them */ },
        )])
    })
}

fn command(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let collapse = Command::new("collapse", "Collapse all layers", |_, _| {})
        .description("Close every group in the layer list.")
        .icon(Glyph::Layers);
    cx.new(|cx| CommandRunner::new(window, cx).commands([collapse]))
}

// buttons

fn primary_button(_: &mut Window, cx: &mut App) -> impl IntoElement {
    widgets::primary_button("run", "Run", |_, _| { /* run */ }, cx)
}

fn split_button(_: &mut Window, _: &mut App) -> impl IntoElement {
    SplitButton::new("merge", "Merge", |_, _| { /* merge */ })
        .item("Rebase and merge", |_, _| { /* rebase, then merge */ })
        .item("Squash and merge", |_, _| { /* squash, then merge */ })
}

fn chip_button(_: &mut Window, cx: &mut App) -> impl IntoElement {
    widgets::chip_button("apply", "Apply", |_, _| { /* apply */ }, cx)
}

fn icon_button(_: &mut Window, cx: &mut App) -> impl IntoElement {
    widgets::icon_button(
        "rewind",
        Glyph::Reset,
        28.0,
        ButtonLook::Chip,
        |_, _| { /* rewind */ },
        cx,
    )
}

fn square_icon_button(_: &mut Window, cx: &mut App) -> impl IntoElement {
    let on = true;
    widgets::tool_button(
        "layers",
        Glyph::Layers,
        on,
        |_, _| { /* open the pane */ },
        cx,
    )
}

// choices

fn switch_row(_: &mut Window, cx: &mut App) -> impl IntoElement {
    let muted = false;
    widgets::switch_row("muted", "Muted", muted, |_on, _, _| { /* store it */ }, cx)
}

fn checkbox_row(_: &mut Window, cx: &mut App) -> impl IntoElement {
    let damping = true;
    controls::checkbox_row(
        "damping",
        "Include damping",
        damping,
        |_on, _, _| { /* store it */ },
        cx,
    )
}

fn segmented(_: &mut Window, _: &mut App) -> impl IntoElement {
    let wave = "sine";
    Segmented::new("wave", wave, &[("sine", "Sine"), ("pulse", "Pulse")])
        .on_change(|_wave, _, _| { /* store it */ })
}

fn dropdown(_: &mut Window, cx: &mut App) -> impl IntoElement {
    let names = ["Draft", "Good", "Best"].map(String::from);
    widgets::dropdown("quality", 1, &names, |_index, _, _| { /* store it */ }, cx)
}

fn choice_row(_: &mut Window, cx: &mut App) -> impl IntoElement {
    let names = ["Draft", "Good", "Best"].map(String::from);
    widgets::choice_row(
        "quality",
        "Quality",
        1,
        &names,
        |_index, _, _| { /* store it */ },
        cx,
    )
}

fn help_choice_row(_: &mut Window, cx: &mut App) -> impl IntoElement {
    const QUALITY: Help = Help {
        label: "Quality",
        text: "How finely the picture is worked out.",
        page: "render.html#quality",
    };
    let names = ["Draft", "Good", "Best"].map(String::from);
    widgets::help_choice_row(
        "quality",
        QUALITY,
        1,
        &names,
        |_index, _, _| { /* store it */ },
        cx,
    )
}

fn choice_block(_: &mut Window, cx: &mut App) -> impl IntoElement {
    let names = ["Golden hour, low sun", "Overcast"].map(String::from);
    widgets::choice_block(
        "light",
        "Lighting preset",
        0,
        &names,
        |_index, _, _| { /* store it */ },
        cx,
    )
}

fn multi_select(_: &mut Window, _: &mut App) -> impl IntoElement {
    MultiSelect::new(
        "channels",
        "Channels",
        ["Left", "Right", "Side"],
        &[0, 1],
        |_chosen, _, _| { /* store them */ },
    )
}

fn color_swatch(_: &mut Window, _: &mut App) -> impl IntoElement {
    gpui_glass::color_picker::color_swatch("tint", [79, 209, 224], |_rgb, _, _| { /* store it */ })
}

// numbers

fn slider_row(_: &mut Window, _: &mut App) -> impl IntoElement {
    let gain = 0.5;
    SliderRow::new(
        "gain",
        "Gain",
        gain,
        SliderSpec::new(0.0, 1.0, |v| format!("{:.0} %", v * 100.0)),
    )
    .on_change(|_edit, _, _| { /* store `_edit.value` */ })
}

fn slider_spec(_: &mut Window, _: &mut App) -> impl IntoElement {
    let spec = SliderSpec::with_unit(20.0, 20_000.0, Unit::HERTZ)
        .log()
        .with_default(1000.0);
    SliderRow::new("cutoff", "Cutoff", 440.0, spec)
}

fn slider_rail(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let spec = SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}"));
    widgets::rail("level".into(), 0.5, spec, None, window, cx)
}

fn range_slider(_: &mut Window, _: &mut App) -> impl IntoElement {
    RangeSlider::new(
        "band",
        "Pass band",
        [300.0, 3000.0],
        SliderSpec::new(20.0, 20_000.0, |v| format!("{v:.0} Hz")).log(),
    )
    .on_change(|_ends, _, _| { /* store them */ })
}

fn number_field(_: &mut Window, _: &mut App) -> impl IntoElement {
    NumberField::new("width", "w", 12.5, |v| format!("{v:.1}"))
        .range(0.0, 100.0)
        .step(0.5)
        .on_change(|_edit, _, _| { /* store `_edit.value` */ })
}

fn variables_panel(_: &mut Window, _: &mut App) -> impl IntoElement {
    VariablesPanel::new("variables")
}

// text

fn text_row(_: &mut Window, _: &mut App) -> impl IntoElement {
    widgets::text_row("name", "Name", "Layer 1", |_text, _, _| { /* store it */ })
        .placeholder("Untitled")
}

fn text_area_row(_: &mut Window, _: &mut App) -> impl IntoElement {
    widgets::text_area_row("notes", "Notes", "", 3, |_text, _, _| { /* store it */ })
}

fn eyebrow(_: &mut Window, cx: &mut App) -> impl IntoElement {
    widgets::eyebrow("Sliders", cx)
}

fn field_label(_: &mut Window, cx: &mut App) -> impl IntoElement {
    widgets::field_label("Tint", cx)
}

fn caption(_: &mut Window, cx: &mut App) -> impl IntoElement {
    widgets::caption("Pick a bearing", cx)
}

fn note(_: &mut Window, cx: &mut App) -> impl IntoElement {
    widgets::note("The rows above change the next run, not this one.", cx)
}

fn warn_note(_: &mut Window, cx: &mut App) -> impl IntoElement {
    widgets::warn_note("The mesh is too coarse for this frequency.", cx)
}

fn help_label(_: &mut Window, cx: &mut App) -> impl IntoElement {
    const GAIN: Help = Help {
        label: "Gain",
        text: "How much louder the output is than the input.",
        page: "controls.html#gain",
    };
    widgets::help_label("gain-label", GAIN, cx)
}

fn help_caption(_: &mut Window, cx: &mut App) -> impl IntoElement {
    const GAIN: Help = Help {
        label: "Gain",
        text: "How much louder the output is than the input.",
        page: "controls.html#gain",
    };
    widgets::help_caption("gain-caption", GAIN, cx)
}

fn hairline(_: &mut Window, cx: &mut App) -> impl IntoElement {
    widgets::hairline(cx)
}

fn rich_text(_: &mut Window, _: &mut App) -> impl IntoElement {
    RichText::new()
        .text("Press ")
        .code("Space")
        .text(" to ")
        .bold("play")
}

fn liquid_text(_: &mut Window, cx: &mut App) -> impl IntoElement {
    // bends while a `ViewTransition` around it moves the part
    div()
        .p(px(14.0))
        .rounded(px(12.0))
        .bg(pal(cx).chip)
        .morph_box()
        .child(LiquidText::new("What the first tab says."))
        .morph_part("note")
}

fn code_block(_: &mut Window, _: &mut App) -> impl IntoElement {
    CodeBlock::new("snippet", "let gain = 0.5;")
        .language("rust")
        .title("main.rs")
        .line_numbers()
}

#[cfg(feature = "math")]
fn math(_: &mut Window, _: &mut App) -> impl IntoElement {
    Math::display(r"f = \frac{1}{2\pi\sqrt{LC}}")
}

fn metric_tile(_: &mut Window, _: &mut App) -> impl IntoElement {
    MetricTile::new("Bearing", "+25.0°").detail("Selected direction")
}

// feedback

fn loader(_: &mut Window, _: &mut App) -> impl IntoElement {
    feedback::spinner("solving").size(20.0)
}

fn loading_row(_: &mut Window, cx: &mut App) -> impl IntoElement {
    feedback::loading_row("layers", "Loading layers", cx)
}

fn progress_row(_: &mut Window, _: &mut App) -> impl IntoElement {
    controls::progress_row("mesh", "Meshing", 0.62)
}

fn skeleton(_: &mut Window, _: &mut App) -> impl IntoElement {
    feedback::skeleton("avatar").round(32.0)
}

fn skeleton_lines(_: &mut Window, _: &mut App) -> impl IntoElement {
    feedback::skeleton_lines("text", 3)
}

fn empty_state(_: &mut Window, cx: &mut App) -> impl IntoElement {
    feedback::empty_state("No layers yet")
        .detail("Add one with the plus button.")
        .icon(Glyph::Layers)
        .action(widgets::chip_button("add", "Add a layer", |_, _| {}, cx))
}

fn badge(_: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::feedback::Tone;

    feedback::badge("Saved", Tone::Good, cx)
}

fn live_badge(_: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::feedback::Tone;

    feedback::live_badge("recording", "Live", Tone::Danger, cx)
}

fn toast_stack(_: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::feedback::Tone;

    // kept in the view, and drawn last in the window's root
    let toasts = cx.new(|_| ToastStack::default());
    toasts.update(cx, |toasts, cx| {
        toasts.push(Toast::new("Export finished", Tone::Good), cx);
    });
    toasts
}

fn toast(_: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::feedback::Tone;

    let toast = Toast::new("Layer deleted", Tone::Neutral).action("Undo", |_, _| { /* undo */ });
    let toasts = cx.new(|_| ToastStack::default());
    toasts.update(cx, |toasts, cx| {
        toasts.push(toast, cx);
    });
    toasts
}

fn log_console(_: &mut Window, cx: &mut App) -> impl IntoElement {
    // kept in the view
    cx.new(|cx| {
        let mut log = LogConsole::new(2000);
        log.push(LogLevel::Info, "Ready", cx);
        log
    })
}

// data

fn table(_: &mut Window, _: &mut App) -> impl IntoElement {
    use gpui_glass::table::Cell;

    let modes = [("First", 41.2), ("Second", 118.7)];
    Table::new("modes")
        .column(Column::new("Mode").width(140.0).sortable())
        .column(Column::new("Frequency").right().sortable())
        .rows(modes.len(), move |row, col| match col {
            0 => Cell::text(modes[row].0),
            _ => Cell::number(modes[row].1, format!("{:.1} Hz", modes[row].1)),
        })
        .height(160.0)
}

fn table_column(_: &mut Window, _: &mut App) -> impl IntoElement {
    use gpui_glass::table::Cell;

    Table::new("modes")
        .column(Column::new("Frequency").width(120.0).right().sortable())
        .rows(1, |_, _| Cell::value(41.2))
        .height(120.0)
}

fn table_cell(_: &mut Window, _: &mut App) -> impl IntoElement {
    use gpui_glass::table::Cell;

    Table::new("modes")
        .column(Column::new("Frequency"))
        .rows(1, |_, _| Cell::number(41.2, "41.2 Hz").muted())
        .height(120.0)
}

fn tree(_: &mut Window, _: &mut App) -> impl IntoElement {
    let rig = TreeItem::new("rig", "Test rig")
        .expanded(true)
        .child(TreeItem::new("rig/arm", "Arm"))
        .child(TreeItem::new("rig/base", "Base plate"));
    Tree::new("parts", vec![rig])
        .on_select(|_id, _, _| { /* store it */ })
        .height(200.0)
}

// plots

fn plot(_: &mut Window, _: &mut App) -> impl IntoElement {
    let points = (0..=100).map(|i| [i as f64, (i as f64 * 0.1).sin()]);
    Plot::new("response")
        .series(Series::new("Measured", points))
        .x_label("Time (ms)")
        .y_label("Level")
        .height(220.0)
}

fn plot_series(_: &mut Window, _: &mut App) -> impl IntoElement {
    Plot::new("steps")
        .series(Series::samples("Levels", 0.0, 1.0, &[0.2, 0.7, 0.4]).steps())
        .height(220.0)
}

fn plot_band(_: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::plot::Band;

    // x, low and high
    let spread = [[0.0, 0.8, 1.2], [1.0, 1.6, 2.4], [2.0, 2.4, 3.6]];
    Plot::new("spread")
        .series(Series::new("Mean", [[0.0, 1.0], [1.0, 2.0], [2.0, 3.0]]))
        .band(Band::new(spread).color(accent(cx)))
        .height(220.0)
}

fn plot_span(_: &mut Window, _: &mut App) -> impl IntoElement {
    use gpui_glass::plot::Span;

    Plot::new("window")
        .series(Series::new("Input", [[0.0, 1.0], [10.0, 2.0]]))
        .span(Span::x(2.0, 5.0, "Pass band"))
        .height(220.0)
}

fn plot_annotation(_: &mut Window, _: &mut App) -> impl IntoElement {
    use gpui_glass::plot::Annotation;

    Plot::new("filter")
        .series(Series::new("Gain", [[0.0, 0.0], [1000.0, -12.0]]))
        .annotation(Annotation::vertical(707.0, "-3 dB").dotted())
        .annotation(Annotation::callout([1000.0, -12.0], "Stop band"))
        .height(220.0)
}

fn measurement_cursors(_: &mut Window, _: &mut App) -> impl IntoElement {
    let trace = Series::samples("Input", 0.0, 0.1, &[0.0, 0.6, 1.0, 0.6, 0.0]);
    let cursors =
        MeasurementCursors::new(&trace, [0.1, 0.3]).on_change(|_x, _, _| { /* store them */ });
    Plot::new("input")
        .series(trace)
        .cursors(cursors)
        .height(220.0)
}

fn plot_navigator(_: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::plot::PlotState;

    // kept in the view, and shared with the plot it steers
    let state = cx.new(|_| PlotState::default());
    let trace = Series::samples("Input", 0.0, 0.1, &[0.0, 0.6, 1.0, 0.6, 0.0]);
    div()
        .child(PlotNavigator::new("overview", &trace, &state))
        .child(Plot::new("input").series(trace).state(&state).height(220.0))
}

fn polar_plot(_: &mut Window, _: &mut App) -> impl IntoElement {
    let level = (-180..=180).map(|a| [a as f64, -20.0 + 20.0 * (a as f64).to_radians().cos()]);
    PolarPlot::new("direction")
        .series(Series::new("1 kHz", level))
        .radial_range(-40.0, 0.0)
        .unit("dB")
        .selected(25.0)
        .height(260.0)
}

fn heatmap(_: &mut Window, _: &mut App) -> impl IntoElement {
    let levels = vec![0.0, 0.5, 1.0, 0.2, 0.7, 0.4];
    // two rows of three, the bottom one first
    let field = Heatmap::new([0.0, 3.0], [0.0, 2.0], 3, levels).expect("whole rows");
    Plot::new("field").heatmap("Level", &field).height(220.0)
}

fn color_scale(_: &mut Window, _: &mut App) -> impl IntoElement {
    ColorScale::new([-40.0, 0.0], Gradient::preset(GradientPreset::Magma))
        .expect("a range that rises")
        .unit("dB")
}

fn waveform(_: &mut Window, _: &mut App) -> impl IntoElement {
    use gpui_glass::plot::{Signal, Waveform};
    use std::rc::Rc;

    let tone: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.05).sin()).collect();
    // built once and kept in the view
    let signal = Rc::new(Signal::from_rate(tone, 48_000.0));
    Waveform::new("take").channel("Left", &signal).cursor(0.05)
}

// editors

fn node_editor(_: &mut Window, _: &mut App) -> impl IntoElement {
    let mut graph = NodeGraph::new(vec![
        Node::new("Source", [0.0, 0.2]).output("audio"),
        Node::new("Monitor", [1.0, 0.2]).input("audio"),
    ]);
    graph.connect((0, 0), (1, 0));
    NodeEditor::new("graph", &graph, |_graph, _, _| { /* store it */ }).height(220.0)
}

fn node(_: &mut Window, _: &mut App) -> impl IntoElement {
    let node = Node::new("Band pass", [0.5, 0.5])
        .input("audio")
        .output("audio");
    NodeEditor::new("graph", &NodeGraph::new(vec![node]), |_graph, _, _| {})
}

fn timeline_editor(_: &mut Window, _: &mut App) -> impl IntoElement {
    let track = Track::new("Input").region("Sweep", 0.0, 4.0);
    let timeline = Timeline::new(10.0, vec![track]).expect("regions inside the length");
    TimelineEditor::new("timeline", &timeline, |_timeline, _, _| { /* store it */ })
}

fn timeline_track(_: &mut Window, _: &mut App) -> impl IntoElement {
    let track = Track::new("Input")
        .region("Sweep", 0.0, 4.0)
        .keys([1.0, 3.0]);
    let timeline = Timeline::new(10.0, vec![track]).expect("regions inside the length");
    TimelineEditor::new("timeline", &timeline, |_timeline, _, _| {})
}

fn curve_editor(_: &mut Window, _: &mut App) -> impl IntoElement {
    let ends = vec![Knot::new(0.0, 0.0), Knot::new(1.0, 1.0)];
    let curve = Curve::new(ends, Interpolation::Linear).expect("two knots in order");
    CurveEditor::new("fade", &curve, |_curve, _, _| { /* store it */ })
}

// media

fn player(_: &mut Window, _: &mut App) -> impl IntoElement {
    use std::rc::Rc;

    let samples: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.05).sin()).collect();
    // built once and kept in the view
    let peaks = Rc::new(Peaks::of(&samples));
    Player::new("take", &peaks, 0.1)
        .position(0.02)
        .on_seek(|_seconds, _, _| { /* move the playhead */ })
        .on_toggle(|_, _| { /* play or pause */ })
}

fn gradient_bar(_: &mut Window, _: &mut App) -> impl IntoElement {
    gpui_glass::gradient::gradient_bar(&Gradient::preset(GradientPreset::Viridis)).height(12.0)
}

fn viewport(_: &mut Window, _: &mut App) -> impl IntoElement {
    Viewport::new("scene", Camera::new(80.0))
        .paint(|draw, _| {
            draw.ground(5, 1.0);
            draw.axes(1.0);
        })
        .on_change(|_camera, _, _| { /* store it */ })
}

fn droplets(_: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::transition::{Droplet, Droplets};

    let blue = pal(cx).blue;
    let drop = |x: f32| Droplet {
        bounds: Bounds::new(point(px(x), px(20.0)), size(px(48.0), px(48.0))),
        radius: 24.0,
        fill: blue,
    };
    // fills its parent, which needs a size
    div()
        .relative()
        .h(px(90.0))
        .child(Droplets::new("two", [drop(20.0), drop(72.0)]))
}

fn live_picture(_: &mut Window, cx: &mut App) -> impl IntoElement {
    use gpui_glass::live::{Hopf, LivePicture};

    // kept in the view, behind the glass
    cx.new(|_| LivePicture::new(Hopf::new()))
}

// settings

fn interface_settings(_: &mut Window, _: &mut App) -> impl IntoElement {
    InterfaceSettingsPanel::new("interface")
}
