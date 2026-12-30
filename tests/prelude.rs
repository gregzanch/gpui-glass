//! The prelude, used the way an app uses it.
//!
//! ```text
//! cargo test -p gpui-glass --test prelude
//! cargo test -p gpui-glass --features test-support --test prelude   # also draws a window
//! ```

/// Every name the prelude adds to gpui's, named once in a file that also
/// imports gpui itself. A name that meant one thing in the prelude and
/// another in gpui would be ambiguous here and not compile, so an app
/// can add the prelude to a file that already has `use gpui_kit::*;`.
mod beside_gpui {
    use gpui_glass::prelude::*;
    // on purpose, though the prelude already brings all of it
    #[allow(unused_imports)]
    use gpui_kit::*;
    // the gpui glob brings its own `test` attribute; with it in scope a
    // file names the built-in one, as it did before the prelude
    use core::prelude::v1::test;

    stroke_icons! {
        /// An app's own icon set, declared through the prelude.
        enum OwnIcon("own/") {
            Dot = "dot" => r#"<circle cx="12" cy="12" r="2"/>"#,
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum OwnPane {
        Only,
    }

    impl Pane for OwnPane {
        const FIXED: &'static [Self] = &[OwnPane::Only];

        fn width(self) -> f32 {
            280.0
        }

        fn key(self) -> Option<&'static str> {
            Some("only")
        }

        fn default_groups() -> Vec<(Vec<Self>, PanelAnchor)> {
            vec![(vec![OwnPane::Only], PanelAnchor::Left(0))]
        }
    }

    impl Titled for OwnPane {
        fn title(self) -> &'static str {
            "Only"
        }
    }

    const HELP: Help = Help {
        label: "Gain",
        text: "How loud.",
        page: "gain.html",
    };

    fn icon_count<I: IconSet>() -> usize {
        I::ALL.len()
    }

    /// The builders, as elements. Never called: it only has to compile.
    #[allow(dead_code)]
    fn elements(camera: Camera, cx: &mut App) -> Vec<AnyElement> {
        let look = settings::get(cx);
        let field = Heatmap::new([0., 1.], [0., 1.], 1, [1.]).unwrap();
        let scale: ColorScale = field.scale().clone();
        vec![
            PolarPlot::new("bearing")
                .series(Series::new("A", [[0., 1.]]))
                .into_any_element(),
            Plot::new("grid")
                .heatmap("Level", &field)
                .into_any_element(),
            scale.into_any_element(),
            MetricTile::new("Peak", "3").into_any_element(),
            app::root(cx).into_any_element(),
            glass(theme::R_CARD, cx).into_any_element(),
            frosted_glass(theme::R_CARD, cx).into_any_element(),
            GlassPanel::<OwnPane>::new("panel", 280.0, "Panel").into_any_element(),
            Layout::row("row")
                .child(Section::new("section"))
                .into_any_element(),
            SliderRow::new(
                "slider",
                "Gain",
                0.5,
                SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}")),
            )
            .on_change(|edit: SliderEdit, _, _| {
                let _: f64 = edit.value;
            })
            .into_any_element(),
            NumberField::new("number", "x", 1.0, |v| format!("{v:.1}")).into_any_element(),
            Segmented::new("segmented", 0, &[(0, "Off"), (1, "On")]).into_any_element(),
            SplitButton::new("save", "Save", |_, _| {})
                .item("Save all", |_, _| {})
                .menu_icon(Glyph::Plus)
                .into_any_element(),
            widgets::icon_button("button", Glyph::Plus, 28.0, ButtonLook::Chip, |_, _| {}, cx)
                .into_any_element(),
            widgets::caption("caption", cx).into_any_element(),
            color_swatch("swatch", [255, 0, 0], |_, _, _| {}).into_any_element(),
            MenuBar::new("menus").into_any_element(),
            Toolbar::new("toolbar")
                .edge(ToolbarEdge::Bottom)
                .tool(ToolButton::new("tool", Glyph::Plus))
                .into_any_element(),
            InterfaceSettingsPanel::new("interface").into_any_element(),
            Viewport::new("viewport", camera).into_any_element(),
            RichText::markup("**b**").into_any_element(),
            widgets::caption("i".italic(), cx).into_any_element(),
            CodeBlock::new("code", "let x = 1;").into_any_element(),
            #[cfg(feature = "math")]
            Math::inline("x").into_any_element(),
            div()
                .id("pressable")
                .key_stop(cx)
                .disabled(true)
                .into_any_element(),
            div()
                .id("help")
                .help(HELP)
                .bg(pal(cx).ground)
                .text_color(accent(cx))
                .w(pt(look.scale * 10.0, cx))
                .into_any_element(),
        ]
    }

    /// The handlers `Bind` makes from a view's context. Never called.
    #[allow(dead_code)]
    fn handlers(cx: &mut Context<OwnView>) -> AnyElement {
        widgets::switch_row("on", "On", false, cx.bind(|view, on| view.on = on), cx)
            .into_any_element()
    }

    struct OwnView {
        on: bool,
    }

    /// The names that are not elements. Never called either.
    #[allow(dead_code)]
    fn values(keystroke: &Keystroke, cx: &mut App) {
        theme::update(cx, |t| t.corners = CornerStyle::SQUIRCLE);
        let _app: GlassApp = GlassApp::new("App").assets(Assets::new().with::<OwnIcon>());
        let layout: PanelLayout<OwnPane> = PanelLayout::default();
        fn assert_send_sync<T: Send + Sync>(_: &T) {}
        assert_send_sync(&layout);
        let _settings: InterfaceSettings = InterfaceSettings::default();
        let _preset: ThemePreset = ThemePreset::Ember;
        let _chrome: Chrome = Chrome::default();
        let _tool: Option<u8> = tool_for_key(keystroke, &[(1u8, "v")]);
        let _backdrop = frost::backdrop(cx);
        let _run: RunLoop = RunLoop::new(60.0);
        let _unit: Unit = Unit::METER;
        let _data: (Option<Plot>, Option<Series>, Option<Table>, Option<Column>) =
            (None, None, None, None);
        let _tree: (Option<Tree>, Option<TreeItem>) = (None, None);
        let _panels: Option<Panels<OwnPane>> = None;
        let _runner: Option<Entity<CommandRunner>> = None;
        let _command = Command::new("quit", "Quit", |_, cx| cx.quit());
        let _progress = controls::progress_row("progress", "Progress", 0.5);
        let _labels = run::TRANSPORT_LABELS;
    }

    #[test]
    fn the_prelude_declares_icon_sets_and_names_the_crates_own() {
        assert_eq!(icon_count::<OwnIcon>(), 1);
        assert!(icon_count::<Glyph>() > 1);
        assert_eq!(OwnIcon::Dot.name(), "dot");
    }
}

/// A small app written with the prelude as its only import, drawn in one
/// of gpui's headless windows. `#[test]` and `#[gpui_kit::test]` are
/// written plainly: the prelude brings the built-in attribute.
#[cfg(feature = "test-support")]
mod one_import {
    use gpui_glass::prelude::*;

    struct Main {
        gain: f64,
        muted: bool,
    }

    impl Render for Main {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let controls = div()
                .flex()
                .flex_col()
                .gap(pt(6.0, cx))
                .child(
                    SliderRow::new(
                        "gain",
                        "Gain",
                        self.gain,
                        SliderSpec::new(0.0, 1.0, |v| format!("{:.0}%", v * 100.0)),
                    )
                    .on_change(cx.bind_value(|main, v| main.gain = v)),
                )
                .child(widgets::switch_row(
                    "muted",
                    "Muted",
                    self.muted,
                    cx.bind(|main, on| main.muted = on),
                    cx,
                ))
                .when(self.muted, |rows| {
                    rows.child(widgets::caption("Silent.", cx))
                });
            app::root(cx).child(
                Layout::row("app")
                    .child(
                        Section::new("controls")
                            .title("Controls")
                            .size(280.0)
                            .content(controls),
                    )
                    .child(Section::new("scene").plain()),
            )
        }
    }

    #[test]
    fn a_plain_test_is_the_built_in_kind() {
        assert_eq!(Section::selector("scene"), "section:scene");
    }

    #[gpui_kit::test]
    fn an_app_written_with_the_prelude_alone_draws(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_glass::init(cx);
        });
        let (_, cx) = cx.add_window_view(|_, _| Main {
            gain: 0.5,
            muted: true,
        });
        cx.run_until_parked();
        let controls = cx
            .debug_bounds(Box::leak(Section::selector("controls").into_boxed_str()))
            .expect("the controls section was drawn");
        let scene = cx
            .debug_bounds(Box::leak(Section::selector("scene").into_boxed_str()))
            .expect("the scene section was drawn");
        assert_eq!(controls.size.width, px(280.0));
        assert!(
            scene.left() > controls.right(),
            "the scene sits to the right"
        );
    }
}
