//! What the source cannot say about a widget: the id it keeps for good,
//! its place in the catalog, and the looks its user brings about.

/// One widget of the catalog.
pub struct Entry {
    /// Names the widget for good. Files made by other tools hold it, so it
    /// stays when the Rust name changes; `tests/catalog/ids.txt` has every
    /// id that was ever given out.
    pub id: &'static str,
    pub name: &'static str,
    /// The functions that make one, by their path in the crate.
    pub makes: &'static [&'static str],
    /// The widgets this is handed to, for what cannot stand on its own.
    pub part_of: &'static [&'static str],
    /// Whether it is a plain box of gpui's that takes children.
    pub holds: bool,
    /// Methods a trait of the crate adds to it.
    pub also: &'static [&'static str],
    /// How it can look by the user's doing, beside at rest.
    pub states: &'static [&'static str],
    /// Which of its on and off properties change what it does and not how
    /// it looks.
    pub behavior: &'static [&'static str],
    /// What the choice between several `makes` is about, when it is one of
    /// look.
    pub axis: Option<&'static str>,
    /// Its page in the user guide.
    pub guide: &'static str,
}

/// An element that is public but not a widget to put in a design.
pub const LEFT_OUT: &[(&str, &str)] = &[
    ("panels::drags", "the invisible layer `Panels::show` adds"),
    ("transition::Part", "what `morph_part` wraps an element in"),
];

const PLAIN: Entry = Entry {
    id: "",
    name: "",
    makes: &[],
    part_of: &[],
    holds: false,
    also: &[],
    states: &[],
    behavior: &[],
    axis: None,
    guide: "",
};

const PRESSED: &[&str] = &["hover", "focus"];
const DISABLED: &[&str] = &["focus::Pressable::disabled"];

/// The groups in the order the catalog lists them, with their widgets.
pub const GROUPS: &[(&str, &[Entry])] = &[
    (
        "layout",
        &[
            Entry {
                id: "window-root",
                name: "Window root",
                makes: &["app::root"],
                holds: true,
                guide: "getting-started",
                ..PLAIN
            },
            Entry {
                id: "layout",
                name: "Layout",
                makes: &["app_layout::Layout::row", "app_layout::Layout::column"],
                axis: Some("direction"),
                behavior: &["below_menu_bar"],
                guide: "tiled-layouts",
                ..PLAIN
            },
            Entry {
                id: "section",
                name: "Section",
                makes: &["app_layout::Section::new"],
                part_of: &["layout"],
                behavior: &["no_scroll"],
                guide: "tiled-layouts",
                ..PLAIN
            },
            Entry {
                id: "panels",
                name: "Floating panels",
                makes: &["panels::Panels::new", "panels::Panels::titled"],
                states: &["dragging"],
                guide: "floating-panels",
                ..PLAIN
            },
            Entry {
                id: "pane-content",
                name: "Pane content",
                makes: &["panels::PaneContent::new"],
                part_of: &["panels"],
                guide: "floating-panels",
                ..PLAIN
            },
            Entry {
                id: "glass-panel",
                name: "Glass panel",
                makes: &["glass::GlassPanel::new"],
                guide: "glass",
                ..PLAIN
            },
            Entry {
                id: "glass",
                name: "Glass",
                makes: &["glass::glass"],
                holds: true,
                guide: "glass",
                ..PLAIN
            },
            Entry {
                id: "frosted-glass",
                name: "Frosted glass",
                makes: &["glass::frosted_glass"],
                holds: true,
                guide: "glass",
                ..PLAIN
            },
            Entry {
                id: "dialog-backing",
                name: "Dialog backing",
                makes: &["glass::dialog_backing"],
                guide: "glass",
                ..PLAIN
            },
            Entry {
                id: "view-transition",
                name: "View transition",
                makes: &["transition::ViewTransition::new"],
                behavior: &["show_outlines"],
                guide: "view-transitions",
                ..PLAIN
            },
            Entry {
                id: "collapsing",
                name: "Collapsing group",
                makes: &["controls::Collapsing::new"],
                states: PRESSED,
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "reveal",
                name: "Reveal",
                makes: &["motion::Reveal::new"],
                guide: "motion",
                ..PLAIN
            },
        ],
    ),
    (
        "bars",
        &[
            Entry {
                id: "toolbar",
                name: "Toolbar",
                makes: &["toolbar::Toolbar::new"],
                behavior: &["inline"],
                guide: "toolbar",
                ..PLAIN
            },
            Entry {
                id: "tool-button",
                name: "Tool button",
                makes: &["toolbar::ToolButton::new"],
                states: PRESSED,
                guide: "toolbar",
                ..PLAIN
            },
            Entry {
                id: "toolbar-divider",
                name: "Toolbar divider",
                makes: &["widgets::toolbar_divider"],
                guide: "toolbar",
                ..PLAIN
            },
            Entry {
                id: "menu-bar",
                name: "Menu bar",
                makes: &["menu_bar::MenuBar::new"],
                states: &["hover", "focus", "open"],
                guide: "menu-bar",
                ..PLAIN
            },
            Entry {
                id: "command-runner",
                name: "Command runner",
                makes: &["command_runner::CommandRunner::new"],
                states: &["open"],
                behavior: &["show_all"],
                guide: "command-runner",
                ..PLAIN
            },
            Entry {
                id: "command",
                name: "Command",
                makes: &[
                    "command_runner::Command::new",
                    "command_runner::Command::action",
                ],
                part_of: &["command-runner"],
                states: &["chosen"],
                guide: "command-runner",
                ..PLAIN
            },
        ],
    ),
    (
        "buttons",
        &[
            Entry {
                id: "primary-button",
                name: "Primary button",
                makes: &["widgets::primary_button"],
                also: DISABLED,
                states: PRESSED,
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "split-button",
                name: "Split button",
                makes: &["widgets::SplitButton::new"],
                states: &["hover", "focus", "open"],
                guide: "split-button",
                ..PLAIN
            },
            Entry {
                id: "chip-button",
                name: "Chip button",
                makes: &["widgets::chip_button"],
                also: DISABLED,
                states: PRESSED,
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "icon-button",
                name: "Icon button",
                makes: &["widgets::icon_button"],
                also: DISABLED,
                states: PRESSED,
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "square-icon-button",
                name: "Square icon button",
                makes: &["widgets::tool_button"],
                also: DISABLED,
                states: PRESSED,
                guide: "controls",
                ..PLAIN
            },
        ],
    ),
    (
        "choices",
        &[
            Entry {
                id: "switch-row",
                name: "Switch row",
                makes: &["widgets::switch_row"],
                states: &["focus"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "checkbox-row",
                name: "Checkbox row",
                makes: &["controls::checkbox_row"],
                states: &["focus"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "segmented",
                name: "Segmented",
                makes: &["widgets::Segmented::new"],
                states: PRESSED,
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "dropdown",
                name: "Dropdown",
                makes: &["widgets::dropdown"],
                states: &["hover", "focus", "open"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "choice-row",
                name: "Choice row",
                makes: &["widgets::choice_row"],
                states: &["hover", "focus", "open"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "help-choice-row",
                name: "Choice row with help",
                makes: &["widgets::help_choice_row"],
                states: &["hover", "focus", "open"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "choice-block",
                name: "Choice block",
                makes: &["widgets::choice_block"],
                states: &["hover", "focus", "open"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "multi-select",
                name: "Multi-select",
                makes: &["widgets::MultiSelect::new"],
                states: &["hover", "focus", "open"],
                guide: "workbench",
                ..PLAIN
            },
            Entry {
                id: "color-swatch",
                name: "Color swatch",
                makes: &["color_picker::color_swatch"],
                states: &["open"],
                guide: "controls",
                ..PLAIN
            },
        ],
    ),
    (
        "numbers",
        &[
            Entry {
                id: "slider-row",
                name: "Slider row",
                makes: &["widgets::SliderRow::new"],
                states: &["hover", "focus", "dragging", "editing"],
                guide: "numbers",
                ..PLAIN
            },
            Entry {
                id: "slider-spec",
                name: "Slider range",
                makes: &["widgets::SliderSpec::new", "widgets::SliderSpec::with_unit"],
                part_of: &["slider-row", "slider-rail", "range-slider"],
                behavior: &["log", "strict"],
                guide: "numbers",
                ..PLAIN
            },
            Entry {
                id: "slider-rail",
                name: "Slider rail",
                makes: &["widgets::rail"],
                states: &["hover", "dragging"],
                guide: "numbers",
                ..PLAIN
            },
            Entry {
                id: "range-slider",
                name: "Range slider",
                makes: &["widgets::RangeSlider::new"],
                states: &["focus", "dragging"],
                guide: "workbench",
                ..PLAIN
            },
            Entry {
                id: "number-field",
                name: "Number field",
                makes: &[
                    "widgets::NumberField::new",
                    "widgets::NumberField::with_unit",
                ],
                states: &["hover", "focus", "dragging", "editing"],
                guide: "numbers",
                ..PLAIN
            },
            Entry {
                id: "variables-panel",
                name: "Variables panel",
                makes: &["variables::VariablesPanel::new"],
                states: &["editing"],
                guide: "expressions",
                ..PLAIN
            },
        ],
    ),
    (
        "text",
        &[
            Entry {
                id: "text-row",
                name: "Text row",
                makes: &["widgets::text_row"],
                states: &["focus"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "text-area-row",
                name: "Text area row",
                makes: &["widgets::text_area_row"],
                states: &["focus"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "eyebrow",
                name: "Eyebrow",
                makes: &["widgets::eyebrow"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "field-label",
                name: "Field label",
                makes: &["widgets::field_label"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "caption",
                name: "Caption",
                makes: &["widgets::caption"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "note",
                name: "Note",
                makes: &["widgets::note"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "warn-note",
                name: "Warning note",
                makes: &["widgets::warn_note"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "help-label",
                name: "Label with help",
                makes: &["widgets::help_label"],
                states: &["hover"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "help-caption",
                name: "Caption with help",
                makes: &["widgets::help_caption"],
                states: &["hover"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "hairline",
                name: "Hairline",
                makes: &["widgets::hairline"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "rich-text",
                name: "Styled text",
                makes: &["rich_text::RichText::new", "rich_text::RichText::markup"],
                guide: "styled-text",
                ..PLAIN
            },
            Entry {
                id: "code-block",
                name: "Code block",
                makes: &["code::CodeBlock::new"],
                states: &["hover"],
                guide: "styled-text",
                ..PLAIN
            },
            Entry {
                id: "liquid-text",
                name: "Liquid text",
                makes: &["transition::LiquidText::new"],
                guide: "view-transitions",
                ..PLAIN
            },
            Entry {
                id: "math",
                name: "Math",
                makes: &["math::Math::inline", "math::Math::display"],
                axis: Some("placement"),
                guide: "styled-text",
                ..PLAIN
            },
            Entry {
                id: "metric-tile",
                name: "Metric tile",
                makes: &["widgets::MetricTile::new"],
                guide: "scientific",
                ..PLAIN
            },
        ],
    ),
    (
        "feedback",
        &[
            Entry {
                id: "loader",
                name: "Loader",
                makes: &[
                    "feedback::Loader::new",
                    "feedback::spinner",
                    "feedback::dots",
                    "feedback::bars",
                    "feedback::pulse",
                ],
                guide: "feedback",
                ..PLAIN
            },
            Entry {
                id: "loading-row",
                name: "Loading row",
                makes: &["feedback::loading_row"],
                guide: "feedback",
                ..PLAIN
            },
            Entry {
                id: "progress-row",
                name: "Progress row",
                makes: &["controls::progress_row"],
                guide: "controls",
                ..PLAIN
            },
            Entry {
                id: "skeleton",
                name: "Skeleton",
                makes: &["feedback::skeleton"],
                guide: "feedback",
                ..PLAIN
            },
            Entry {
                id: "skeleton-lines",
                name: "Skeleton lines",
                makes: &["feedback::skeleton_lines"],
                guide: "feedback",
                ..PLAIN
            },
            Entry {
                id: "empty-state",
                name: "Empty state",
                makes: &["feedback::empty_state"],
                guide: "feedback",
                ..PLAIN
            },
            Entry {
                id: "badge",
                name: "Badge",
                makes: &["feedback::badge"],
                guide: "feedback",
                ..PLAIN
            },
            Entry {
                id: "live-badge",
                name: "Live badge",
                makes: &["feedback::live_badge"],
                guide: "feedback",
                ..PLAIN
            },
            Entry {
                id: "toast-stack",
                name: "Toast stack",
                makes: &["feedback::ToastStack::default"],
                guide: "workbench",
                ..PLAIN
            },
            Entry {
                id: "toast",
                name: "Toast",
                makes: &["feedback::Toast::new"],
                part_of: &["toast-stack"],
                guide: "workbench",
                ..PLAIN
            },
            Entry {
                id: "log-console",
                name: "Log console",
                makes: &["feedback::LogConsole::new"],
                guide: "workbench",
                ..PLAIN
            },
        ],
    ),
    (
        "data",
        &[
            Entry {
                id: "table",
                name: "Table",
                makes: &["table::Table::new"],
                states: &["hover", "focus", "editing"],
                behavior: &["read_only", "unsorted", "fill"],
                guide: "tables-and-trees",
                ..PLAIN
            },
            Entry {
                id: "table-column",
                name: "Table column",
                makes: &["table::Column::new"],
                part_of: &["table"],
                behavior: &["fixed_width", "sortable"],
                guide: "tables-and-trees",
                ..PLAIN
            },
            Entry {
                id: "table-cell",
                name: "Table cell",
                makes: &[
                    "table::Cell::text",
                    "table::Cell::number",
                    "table::Cell::value",
                    "table::Cell::element",
                ],
                part_of: &["table"],
                guide: "tables-and-trees",
                ..PLAIN
            },
            Entry {
                id: "tree",
                name: "Tree",
                makes: &["tree::Tree::new", "tree::Tree::with_state"],
                states: PRESSED,
                behavior: &["fill"],
                guide: "tables-and-trees",
                ..PLAIN
            },
        ],
    ),
    (
        "plots",
        &[
            Entry {
                id: "plot",
                name: "Plot",
                makes: &["plot::Plot::new"],
                states: &["hover", "dragging"],
                behavior: &["interactive", "lock_x", "lock_y", "fill"],
                guide: "plots",
                ..PLAIN
            },
            Entry {
                id: "plot-series",
                name: "Plot series",
                makes: &[
                    "plot::Series::new",
                    "plot::Series::xy",
                    "plot::Series::samples",
                    "plot::Series::shared",
                    "plot::Series::signal",
                ],
                part_of: &[
                    "plot",
                    "polar-plot",
                    "plot-navigator",
                    "measurement-cursors",
                ],
                guide: "plots",
                ..PLAIN
            },
            Entry {
                id: "plot-band",
                name: "Uncertainty band",
                makes: &["plot::Band::new"],
                part_of: &["plot"],
                guide: "scientific",
                ..PLAIN
            },
            Entry {
                id: "plot-span",
                name: "Shaded interval",
                makes: &["plot::Span::x", "plot::Span::y"],
                part_of: &["plot"],
                axis: Some("across"),
                guide: "scientific",
                ..PLAIN
            },
            Entry {
                id: "plot-annotation",
                name: "Plot annotation",
                makes: &[
                    "plot::Annotation::vertical",
                    "plot::Annotation::horizontal",
                    "plot::Annotation::callout",
                ],
                part_of: &["plot"],
                axis: Some("shape"),
                guide: "plots",
                ..PLAIN
            },
            Entry {
                id: "measurement-cursors",
                name: "Measurement cursors",
                makes: &["plot::MeasurementCursors::new"],
                part_of: &["plot"],
                states: &["dragging"],
                guide: "workbench",
                ..PLAIN
            },
            Entry {
                id: "plot-navigator",
                name: "Plot navigator",
                makes: &["plot::PlotNavigator::new"],
                states: &["dragging"],
                guide: "workbench",
                ..PLAIN
            },
            Entry {
                id: "polar-plot",
                name: "Polar plot",
                makes: &["plot::PolarPlot::new"],
                states: &["hover"],
                behavior: &["interactive", "fill"],
                guide: "scientific",
                ..PLAIN
            },
            Entry {
                id: "heatmap",
                name: "Heatmap",
                makes: &["plot::Heatmap::new"],
                part_of: &["plot"],
                guide: "scientific",
                ..PLAIN
            },
            Entry {
                id: "color-scale",
                name: "Color scale",
                makes: &["plot::ColorScale::new"],
                guide: "scientific",
                ..PLAIN
            },
            Entry {
                id: "waveform",
                name: "Waveform",
                makes: &["plot::Waveform::new"],
                states: &["hover", "dragging"],
                behavior: &["fit_level"],
                guide: "plots",
                ..PLAIN
            },
        ],
    ),
    (
        "editors",
        &[
            Entry {
                id: "node-editor",
                name: "Node editor",
                makes: &["editors::NodeEditor::new"],
                states: &["dragging"],
                guide: "workbench",
                ..PLAIN
            },
            Entry {
                id: "node",
                name: "Node",
                makes: &["editors::Node::new"],
                part_of: &["node-editor"],
                guide: "workbench",
                ..PLAIN
            },
            Entry {
                id: "timeline-editor",
                name: "Timeline editor",
                makes: &["editors::TimelineEditor::new"],
                states: &["dragging"],
                guide: "workbench",
                ..PLAIN
            },
            Entry {
                id: "timeline-track",
                name: "Timeline track",
                makes: &["editors::Track::new"],
                part_of: &["timeline-editor"],
                guide: "workbench",
                ..PLAIN
            },
            Entry {
                id: "curve-editor",
                name: "Curve editor",
                makes: &["editors::CurveEditor::new"],
                states: &["dragging"],
                guide: "workbench",
                ..PLAIN
            },
        ],
    ),
    (
        "media",
        &[
            Entry {
                id: "player",
                name: "Player",
                makes: &["player::Player::new"],
                states: &["hover", "focus", "dragging"],
                guide: "player",
                ..PLAIN
            },
            Entry {
                id: "gradient-bar",
                name: "Gradient bar",
                makes: &["gradient::gradient_bar"],
                guide: "gradients",
                ..PLAIN
            },
            Entry {
                id: "droplets",
                name: "Droplets",
                makes: &["transition::Droplets::new"],
                guide: "view-transitions",
                ..PLAIN
            },
            Entry {
                id: "live-picture",
                name: "Live picture",
                makes: &["live::LivePicture::new"],
                guide: "glass",
                ..PLAIN
            },
            Entry {
                id: "viewport",
                name: "Viewport",
                makes: &["viewport::Viewport::new"],
                behavior: &["flat", "trackpad"],
                guide: "viewport",
                ..PLAIN
            },
        ],
    ),
    (
        "settings",
        &[Entry {
            id: "interface-settings",
            name: "Interface settings",
            makes: &["settings::InterfaceSettingsPanel::new"],
            guide: "settings",
            ..PLAIN
        }],
    ),
];

/// Every widget with its group.
pub fn all() -> impl Iterator<Item = (&'static str, &'static Entry)> {
    GROUPS
        .iter()
        .flat_map(|(group, entries)| entries.iter().map(move |entry| (*group, entry)))
}
