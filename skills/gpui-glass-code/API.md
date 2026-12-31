# The calls of gpui-glass

Made from the source with `scripts/glass api`. It has the methods, fields and variants of the parts that
apps use most, without those that only draw a part by hand. **Do not call a method that is not listed**
until `scripts/glass find NAME` has shown it to you: there is no `.tooltip` on a `ToolButton`, no
`.disabled` on a `RangeSlider`, no `Tone::Bad`.

How to read it: `text` is a string (`&str`, `String` or `SharedString`), `id` a string or a pair like
`("row", 3)`, `element` anything that can be a child. `handler(bool)` is what `cx.bind(|view, on| ..)`
makes, and `handler()` what `cx.press(|view| ..)` makes. A method that takes `cx` is on something kept in
an `Entity`: call it as `thing.update(cx, |thing, cx| thing.method(.., cx))`. Builders return themselves.
A name marked with a path is not in the prelude: import it with that path.

## The app

**GlassApp**

- `GlassApp::new(title: text)`
- `.size(width: f32, height: f32)` `.min_size(width: f32, height: f32)` `.assets(assets: Assets)` `.focus(focus: bool)` `.setup(setup: impl FnOnce(&mut App))` `.menus(menus: items of Menu)` `.run(build: impl FnOnce(&mut Window, &mut Context<V>) -> V)`

**app**

- `app::root(cx)`

**Layout**

- `Layout::row(key: text)` `Layout::column(key: text)`
- `.child(tile: Tile)` `.children(tiles: items of T)` `.size(points: f32)` `.flex(weight: f32)` `.min(points: f32)` `.gap(points: f32)` `.margin(points: f32)` `.frame(width: f32, height: f32)` `.below_menu_bar()` `.sizes(sizes: &Entity<LayoutSizes>)`

**Section**

- `Section::new(key: text)`
- `.size(points: f32)` `.flex(weight: f32)` `.min(points: f32)` `.max(points: f32)` `.title(title: text)` `.actions(element)` `.content(element)` `.plain()` `.no_scroll()`

**LayoutSizes** `use gpui_glass::app_layout::LayoutSizes;`

- `LayoutSizes::new()` `LayoutSizes::from_pref(text: &str) -> Option<LayoutSizes>`
- `.revision() -> u64` `.is_empty() -> bool` `.length(layout: &str, child: &str) -> Option<f32>` `.set(layout: text, lengths: items of (SharedString, f32))` `.reset(layout: &str)` `.clear()` `.to_pref() -> String`

**MenuBar**

- `MenuBar::new(id)`

**menu_bar** `use gpui_glass::menu_bar;`

- `menu_bar::show_on_macos(cx, shown: bool)`
- `menu_bar::height(cx) -> f32`

## Handlers and pressing

**Bind**

- `bind(set: impl Fn(&mut V, T)) -> Handler<T>`
- `bind_with(set: impl Fn(&mut V, T, &mut Window, &mut Context<V>)) -> Handler<T>`
- `bind_value(set: impl Fn(&mut V, f64)) -> Handler<SliderEdit>`
- `press(act: impl Fn(&mut V)) -> PressHandler`

**Pressable**

- `key_stop(cx)`
- `key_stop_ring(ring: Rgba)`
- `disabled(disabled: bool)`

**Mark** `use gpui_glass::debug::Mark;`

- `Mark::new(role: Role, label: text)` `Mark::button(label: text)` `Mark::switch(label: text, on: bool)` `Mark::checkbox(label: text, checked: bool)` `Mark::group(label: text)`
- `.id(id)` `.value(value: text)` `.numeric(value: f64)` `.checked(checked: bool)` `.selected(selected: bool)` `.expanded(expanded: bool)` `.disabled(disabled: bool)`

**Marked** `use gpui_glass::debug::Marked;`

- `mark(mark: Mark)`

## Values

**SliderRow**

- `SliderRow::new(id, label: text, value: f64, spec: SliderSpec)`
- `.formula(current: Option<String>)` `.expression(current: Option<String>, parse: impl Fn(&str) -> Result<f64, String>)` `.disabled(disabled: bool)` `.help(help: Help)` `.on_change(f: handler(SliderEdit))` `.on_change_end(f: handler(SliderEdit))`

**NumberField**

- `NumberField::new(id, prefix: text, value: f64, format: impl Fn(f64) -> String)` `NumberField::with_unit(id, prefix: text, value: f64, unit: Unit)`
- `.unit(unit: Unit)` `.prefix_color(color: Rgba)` `.range(min: f64, max: f64)` `.step(step: f64)` `.drag_speed(speed: f64)` `.snap(snap: f64)` `.number_parser(parse: impl Fn(&str) -> Option<f64>)` `.formula(current: Option<String>)` `.expression(current: Option<String>, parse: impl Fn(&str) -> Result<f64, String>)` `.on_change(f: handler(SliderEdit))` `.disabled(disabled: bool)`

**RangeSlider**

- `RangeSlider::new(id, label: text, range: [f64; 2], spec: SliderSpec)`
- `.on_change(f: handler([f64; 2]))`

**SliderSpec**

Fields: `min: f64`, `max: f64`, `logarithmic: bool`, `step: Option<f64>`, `format: Rc<dyn Fn(f64) -> String>`, `limits: Option<(f64, f64)>`, `restricted: bool`, `default: Option<f64>`, `unit: Option<Unit>`

- `SliderSpec::new(min: f64, max: f64, format: impl Fn(f64) -> String)` `SliderSpec::with_unit(min: f64, max: f64, unit: Unit)`
- `.unit(unit: Unit)` `.with_default(value: f64)` `.log()` `.step(step: f64)` `.strict()` `.limits(lo: f64, hi: f64)`

**SliderEdit**

Fields: `value: f64`, `expression: Option<Option<String>>`

- `.store(value: &mut f64, expression: &mut Option<String>)`

**Segmented**

- `Segmented::new(id, value: T, options: &[(T, &str)])`
- `.disabled(disabled: bool)` `.help(help: Help)` `.height(height: f32)` `.compact()` `.on_change(f: handler(T))`

**MultiSelect**

- `MultiSelect::new(id, label: text, options: items of text, selected: &[usize], change: handler(Vec<usize>))`

**Unit**

- `Unit::METER` `Unit::SECOND` `Unit::HERTZ` `Unit::GRAM` `Unit::KILOGRAM` `Unit::PASCAL` `Unit::NEWTON` `Unit::JOULE` `Unit::WATT` `Unit::VOLT` `Unit::AMPERE` `Unit::KELVIN` `Unit::DEGREE` `Unit::RADIAN` `Unit::RADIANS_AS_DEGREES` `Unit::PERCENT` `Unit::FRACTION_AS_PERCENT` `Unit::DECIBEL` `Unit::NUMBER` `Unit::new(symbol: &str) -> Unit` `Unit::si(symbol: &str) -> Unit`
- `.prefix(prefix: Prefix) -> Unit` `.nano() -> Unit` `.micro() -> Unit` `.milli() -> Unit` `.centi() -> Unit` `.kilo() -> Unit` `.mega() -> Unit` `.giga() -> Unit` `.scaled(factor: f64) -> Unit` `.show(prefix: Prefix) -> Unit` `.auto() -> Unit` `.auto_between(smallest: Prefix, largest: Prefix) -> Unit` `.also(others: &'static [(&str, f64)]) -> Unit` `.decimals(n: u8) -> Unit` `.up_to(n: u8) -> Unit` `.digits(n: u8) -> Unit` `.tight() -> Unit` `.shorthand() -> Unit` `.symbol() -> &str` `.label(value: f64) -> String` `.format(value: f64) -> String` `.parse(text: &str) -> Result<f64, UnitError>` `.parse_beside(text: &str, current: f64) -> Result<f64, UnitError>`

## Rows, buttons and words

**widgets**

- `widgets::chip_button(id, label: text, on_click: handler(), cx)`
- `widgets::primary_button(id, label: text, on_click: handler(), cx)`
- `widgets::icon_button(id, icon: Icon, diameter: f32, look: ButtonLook, on_click: handler(), cx)`
- `widgets::tool_button(id, icon: Icon, on: bool, on_click: handler(), cx)`
- `widgets::icon(name: IconName) -> Icon`
- `widgets::dropdown(id, value: usize, options: &[String], on_change: handler(usize), cx) -> impl IntoElement`
- `widgets::choice_row(id, label: text, value: usize, options: &[String], on_change: handler(usize), cx) -> impl IntoElement`
- `widgets::help_choice_row(id, help: Help, value: usize, options: &[String], on_change: handler(usize), cx) -> impl IntoElement`
- `widgets::choice_block(id, caption: text, value: usize, options: &[String], on_change: handler(usize), cx) -> impl IntoElement`
- `widgets::eyebrow(text: text, cx)`
- `widgets::caption(text: text, cx)`
- `widgets::note(text: text, cx)`
- `widgets::warn_note(text: text, cx)`
- `widgets::hairline(cx)`
- `widgets::field_label(text: text, cx)`
- `widgets::help_label(id, help: Help, cx)`
- `widgets::help_caption(id, help: Help, cx)`
- `widgets::text_row(id, label: text, value: &str, on_change: handler(String)) -> TextRow`
- `widgets::text_area_row(id, label: text, value: &str, rows: usize, on_change: handler(String)) -> TextAreaRow`
- `widgets::switch_row(id, label: text, on: bool, on_change: handler(bool), cx) -> impl IntoElement`
- `widgets::parse_number(text: &str) -> Option<f64>`
- `widgets::degrees_text(v: f64) -> String`
- `widgets::trim_number(v: f64) -> String`

**TextRow** `use gpui_glass::widgets::TextRow;`

- `.box_height(height: f32)` `.placeholder(text: text)`

**TextAreaRow** `use gpui_glass::widgets::TextAreaRow;`

**controls**

- `controls::checkbox_row(id, label: text, on: bool, on_change: handler(bool), cx) -> impl IntoElement`
- `controls::progress_row(id, label: text, fraction: f32) -> ProgressRow`

**ProgressRow** `use gpui_glass::controls::ProgressRow;`

- `.text(text: text)` `.busy()` `.color(color: Rgba)`

**Collapsing** `use gpui_glass::controls::Collapsing;`

- `Collapsing::new(id, title: text)`
- `.closed()` `.open(open: bool)` `.on_toggle(on_toggle: handler(bool))` `.detail(text: text)`
- and `.child(element)`

**color_picker** `use gpui_glass::color_picker;`

- `color_picker::rgb_bytes(c: Rgba) -> [u8; 3]`
- `color_picker::hex_text([r, g, b]: [u8; 3]) -> String`
- `color_picker::parse_hex(text: &str) -> Option<[u8; 3]>`
- `color_picker::color_swatch(id, value: [u8; 3], on_change: handler([u8; 3])) -> ColorSwatch`

**SplitButton**

- `SplitButton::new(id, label: text, on_click: handler())`
- `.item(label: text, on_click: handler())` `.menu_icon(icon: Icon)` `.menu_label(label: text)` `.disabled(disabled: bool)`

**ButtonLook**

`Chip`, `Selected`

**MetricTile**

- `MetricTile::new(label: text, value: text)`
- `.detail(text: text)` `.color(color: Rgba)`

**HelpExt**

- `help(help: Help)`

**Help**

Fields: `label: &'static str`, `text: &'static str`, `page: &'static str`

- `.url() -> Option<String>`

**Emphasis**

- `bold() -> Span`
- `italic() -> Span`
- `underline() -> Span`
- `strike() -> Span`
- `code() -> Span`
- `highlight() -> Span`

**RichText**

- `RichText::new()` `RichText::markup(source: &str)`
- `.text(text: text)` `.bold(text: text)` `.italic(text: text)` `.underline(text: text)` `.strike(text: text)` `.code(text: text)` `.highlight(text: text)` `.span(span: Span)` `.math(source: text)` `.display_math(source: text)` `.append(other: text)` `.is_empty() -> bool` `.plain_text() -> SharedString`

## Tables and trees

**Table**

- `Table::new(id)`
- `.column(column: Column)` `.columns(columns: items of Column)` `.rows(rows: usize, cell: impl Fn(usize, usize) -> Cell)` `.version(version: u64)` `.selected(row: Option<usize>)` `.on_select(on_select: handler(Option<usize>))` `.on_open(on_open: handler(usize))` `.height(height: f32)` `.fill()` `.striped()` `.compact()` `.unsorted()` `.read_only()` `.editable(edit: handler(Vec<CellEdit>))` `.empty_text(text: text)`

**Column**

- `Column::new(title: text)`
- `.width(width: f32)` `.right()` `.center()` `.sortable()` `.fixed_width()`

**Cell** `use gpui_glass::table::Cell;`

- `Cell::text(text: text)` `Cell::number(value: f64, text: text)` `Cell::value(value: f64)` `Cell::element(element)`
- `.sort_number(value: f64)` `.sort_text(text: text)` `.color(color: Rgba)` `.muted()`

**CellEdit** `use gpui_glass::table::CellEdit;`

Fields: `row: usize`, `column: usize`, `text: String`

**Tree**

- `Tree::new(id, items: impl Into<Vec<TreeItem>>)`
- `.selected(id: Option<text>)` `.on_select(on_select: handler(SharedString))` `.on_toggle(on_toggle: handler(SharedString, bool))` `.icon(icon: impl Fn(&TreeEntry) -> Option<Icon>)` `.detail(detail: impl Fn(&TreeEntry) -> Option<SharedString>)` `.trailing(trailing: handler(&TreeEntry) -> Option<AnyElement>)` `.height(height: f32)` `.fill()`

**TreeItem**, gpui-component's own

- `TreeItem::new(id: text, label: text)` `.child(TreeItem)` `.children(items of TreeItem)` `.expanded(bool)` `.disabled(bool)`

## Plots

**Plot**

- `Plot::new(id)`
- `.series(series: Series)` `.cursors(cursors: MeasurementCursors)` `.band(band: Band)` `.span(span: Span)` `.heatmap(name: text, field: &Heatmap)` `.line(name: text, points: items of [f64; 2])` `.x_label(label: text)` `.y_label(label: text)` `.log_x()` `.log_y()` `.x_range(lo: f64, hi: f64)` `.y_range(lo: f64, hi: f64)` `.x_format(format: impl Fn(f64) -> String)` `.y_format(format: impl Fn(f64) -> String)` `.x_format_to(format: impl Fn(f64, f64) -> String)` `.y_format_to(format: impl Fn(f64, f64) -> String)` `.annotation(annotation: Annotation)` `.marker_x(x: f64, label: text)` `.marker_y(y: f64, label: text)` `.height(height: f32)` `.fill()` `.legend(show: bool)` `.interactive(interactive: bool)` `.lock_x()` `.lock_y()` `.style(style: PlotStyle)` `.state(state: &Entity<PlotState>)` `.link_x(link: &Entity<AxisLink>)` `.on_zoom(f: handler(PlotZoom))`

**Series**

- `Series::new(name: text, points: items of [f64; 2])` `Series::xy(name: text, xs: &[f64], ys: &[f64])` `Series::samples(name: text, x0: f64, dx: f64, ys: &[f64])` `Series::shared(name: text, points: Rc<[[f64; 2]]>)` `Series::signal(name: text, signal: &Rc<Signal>)` `Series::histogram(name: text, values: &[f64], range: [f64; 2], bins: usize) -> Option<Self>`
- `.measure(x: [f64; 2]) -> Option<Measurement>` `.rms(show: bool)` `.style(style: TraceStyle)` `.color(color: Rgba)` `.steps()` `.points()` `.markers(shape: MarkerShape, radius: f32)` `.stems(baseline: f64)` `.bars(baseline: f64, width: f64)` `.dashed()` `.dotted()` `.width(width: f32)` `.name() -> &SharedString` `.len() -> usize` `.is_empty() -> bool`

**PlotState** `use gpui_glass::plot::PlotState;`

Fields: `x: AxisState`, `y: AxisState`, `navigation_locked: bool`, `hidden: Vec<SharedString>`, `traces: Vec<(SharedString, TraceStyle)>`, `annotations: Vec<Annotation>`, `style: Option<PlotStyle>`

- `PlotState::from_pref(text: &str) -> Option<PlotState>`
- `.zoom() -> PlotZoom` `.reset_view()` `.view_changed() -> bool` `.is_hidden(name: &str) -> bool` `.toggle_hidden(name: &SharedString)` `.trace_style(name: &str) -> Option<TraceStyle>` `.set_trace_style(name: &SharedString, style: TraceStyle)` `.clear_trace_style(name: &str)` `.to_pref() -> String`

**PlotZoom** `use gpui_glass::plot::PlotZoom;`

Fields: `x: Option<[f64; 2]>`, `y: Option<[f64; 2]>`

**Annotation** `use gpui_glass::plot::Annotation;`

`Line(MarkerLine)`, `Callout(Callout)`

- `Annotation::vertical(x: f64, label: text)` `Annotation::horizontal(y: f64, label: text)` `Annotation::callout(at: [f64; 2], text: text)`
- `.on_trace(name: text)` `.dashed()` `.dotted()` `.width(width: f32)` `.color(rgb: [u8; 3])`

**Band** `use gpui_glass::plot::Band;`

- `Band::new(values: items of [f64; 3])`
- `.color(color: Rgba)`

**Span** `use gpui_glass::plot::Span;`

- `Span::x(a: f64, b: f64, label: text)` `Span::y(a: f64, b: f64, label: text)`
- `.color(color: Rgba)`

**MarkerShape** `use gpui_glass::plot::MarkerShape;`

`Circle`, `Square`, `Diamond`, `Triangle`, `Cross`

**TraceStyle** `use gpui_glass::plot::TraceStyle;`

Fields: `color: Option<[u8; 3]>`, `width: f32`, `line: LineType`, `kind: SeriesKind`

- `.normalized()`

**MeasurementCursors**

- `MeasurementCursors::new(trace: &Series, x: [f64; 2])`
- `.on_change(f: handler([f64; 2]))`

**PolarPlot**

- `PolarPlot::new(id)`
- `.series(series: Series)` `.semicircle()` `.radial_range(center: f64, rim: f64)` `.grid(rings: usize, divisions: usize)` `.unit(unit: text)` `.selected(angle: f64)` `.on_pick(pick: handler(f64))` `.height(height: f32)` `.fill()` `.legend(show: bool)` `.interactive(on: bool)`

**Heatmap**

- `Heatmap::new(x: [f64; 2], y: [f64; 2], columns: usize, values: impl Into<Rc<[f64]>>) -> Option<Self>`
- `.color_scale(scale: ColorScale)` `.scale() -> &ColorScale`

**ColorScale**

- `ColorScale::new(limits: [f64; 2], gradient: Gradient) -> Option<Self>`
- `.unit(unit: text)` `.limits() -> [f64; 2]` `.color(value: f64) -> Rgba`

**Signal** `use gpui_glass::plot::Signal;`

- `Signal::new(samples: impl Into<Vec<f32>>, dx: f64)` `Signal::from_rate(samples: impl Into<Vec<f32>>, rate: f64)`
- `.starting_at(x0: f64)` `.len() -> usize` `.is_empty() -> bool` `.samples() -> &[f32]` `.dx() -> f64` `.x(index: usize) -> f64` `.span() -> Option<[f64; 2]>` `.range() -> Option<[f64; 2]>` `.index_at(x: f64) -> Option<usize>` `.peak(from: usize, to: usize) -> Option<Peak>`

**Waveform** `use gpui_glass::plot::Waveform;`

- `Waveform::new(id)`
- `.channel(name: text, signal: &Rc<Signal>)` `.cursor(x: f64)` `.lane_height(height: f32)` `.level_range(lo: f64, hi: f64)` `.fit_level()` `.rms(show: bool)` `.color(color: Rgba)` `.bands(low: f64, high: f64)` `.style(style: PlotStyle)`

## Clips and gradients

**Player**

- `Player::new(id, peaks: &Rc<Peaks>, duration_s: f64)`
- `.position(seconds: f64)` `.playing(playing: bool)` `.looping(looping: bool)` `.on_loop(f: handler(bool))` `.loaded(loaded: bool)` `.color(color: Rgba)` `.wave_height(height: f32)` `.no_marks()` `.on_seek(f: handler(f64))` `.on_toggle(f: handler())` `.on_stop(f: handler())` `.action(element)`

**PlayClock**

- `PlayClock::new(duration_s: f64)`
- `.duration_s() -> f64` `.looping() -> bool` `.set_looping(looping: bool, now: Instant)` `.position_s(now: Instant) -> f64` `.ended(now: Instant) -> bool` `.is_playing(now: Instant) -> bool` `.play(now: Instant)` `.pause(now: Instant)` `.toggle(now: Instant)` `.stop()` `.seek(seconds: f64, now: Instant)`

**Peaks**

- `Peaks::of(samples: &[f32])` `Peaks::from_shared(samples: Arc<[f32]>)`
- `.levels() -> &[f32]` `.is_empty() -> bool` `.level(from: f32, to: f32) -> f32`

**Gradient**

- `Gradient::preset(preset: GradientPreset)` `Gradient::from_stops(stops: Vec<Stop>) -> Option<Self>` `Gradient::from_pref(line: &str) -> Option<Self>`
- `.stops() -> &[Stop]` `.color_at(at: f64) -> [u8; 3]` `.rgba_at(at: f64) -> Rgba` `.table(size: usize) -> Vec<[u8; 3]>` `.can_add() -> bool` `.can_remove() -> bool` `.add(at: f64) -> Option<usize>` `.move_stop(index: usize, at: f64) -> usize` `.recolor(index: usize, color: [u8; 3])` `.remove(index: usize) -> bool` `.reverse()` `.to_pref() -> String`

**GradientPreset**

`Thermal`, `Deep`, `Viridis`, `Magma`, `Diverging`, `Gray`

- `GradientPreset::ALL` `GradientPreset::from_key(key: &str) -> Option<Self>`
- `.label() -> &str` `.key() -> &str`

## Editors

**NodeEditor**

- `NodeEditor::new(id, graph: &NodeGraph, change: handler(NodeGraph))`
- `.height(h: f32)`

**NodeGraph**

- `NodeGraph::new(nodes: Vec<Node>)`
- `.nodes() -> &[Node]` `.connections() -> &[Connection]` `.connect(from: Port, to: Port) -> bool` `.disconnect(to: Port) -> bool`

**Node**

Fields: `name: SharedString`, `position: [f32; 2]`, `inputs: Vec<SharedString>`, `outputs: Vec<SharedString>`

- `Node::new(name: text, position: [f32; 2])`
- `.input(kind: text)` `.output(kind: text)`

**CurveEditor**

- `CurveEditor::new(id, curve: &Curve, change: handler(Curve))`
- `.height(h: f32)`

**Curve**

Fields: `interpolation: Interpolation`

- `Curve::new(knots: Vec<Knot>, interpolation: Interpolation) -> Option<Self>`
- `.knots() -> &[Knot]` `.sample(x: f32) -> f32`

**Knot**

Fields: `x: f32`, `y: f32`, `handles: [f32; 2]`

- `Knot::new(x: f32, y: f32)`

**Interpolation**

`Linear`, `Spline`, `Bezier`

**TimelineEditor**

- `TimelineEditor::new(id, model: &Timeline, change: handler(Timeline))`

**Timeline**

- `Timeline::new(duration: f64, tracks: Vec<Track>) -> Option<Self>`
- `.snap(step: f64)` `.seek(time: f64)` `.playhead() -> f64` `.duration() -> f64` `.tracks() -> &[Track]`

**Track**

Fields: `name: SharedString`, `regions: Vec<Region>`, `keys: Vec<f64>`

- `Track::new(name: text)`
- `.region(name: text, start: f64, end: f64)` `.keys(times: items of f64)`

## Floating panels

**Panels**

- `Panels::new(layout: &Entity<PanelLayout<P>>)` `Panels::titled(layout: &Entity<PanelLayout<P>>, titles: impl Fn(P) -> SharedString + 'a)`
- `.morphs(morphs: Morphs)` `.visible(visible: &'a [P])` `.show<C, E>(window: &Window, cx: &mut C, body: impl FnMut(P, &mut C) -> E) -> Div`

**PaneContent** `use gpui_glass::panels::PaneContent;`

- `PaneContent::new(element)`
- `.eyebrow(text: text)` `.summary(text: text)` `.compact(compact: bool)` `.actions(element)` `.on_close(f: handler())`

**Pane**

- `FIXED: &'static [Self]`
- `width() -> f32`
- `key() -> Option<&str>`
- `default_groups() -> Vec<(Vec<Self>, Anchor)>`
- `from_key(key: &str) -> Option<Self>`
- `migrate(groups: &mut Vec<PanelGroup<Self>>)`

**Titled**

- `title() -> &str`

**PanelAnchor** (`Anchor` in gpui is another type)

`Left(usize)`, `Right(usize)`, `Bottom`, `Free`, `Corner(Corner, Flow, usize)`

- `.dock() -> Option<(Corner, Flow, usize)>`

**PanelLayout**

Fields: `groups: Vec<PanelGroup<P>>`, `order: Vec<GroupId>`, `bottom_edge: f32`

- `PanelLayout::with_groups(groups: Vec<(Vec<P>, Anchor)>)` `PanelLayout::from_pref(text: &str) -> Option<PanelLayout<P>>`
- `.set_dock([x, y, w, h]: [f32; 4])` `.clear_dock()` `.merge(from: GroupId, into: GroupId)` `.split_into(from: GroupId, into: GroupId)` `.unsplit(g: GroupId)` `.tear_out(g: GroupId, pane: P, top_left: [f32; 2]) -> Option<GroupId>` `.remove_pane(pane: P)` `.panes() -> impl Iterator<Item = P> + '_` `.pin(live: P, pinned: P)` `.open_beside(pane: P, near: P, cascade: usize)` `.unpin(pinned: P, live: P)` `.dragging() -> bool` `.revision() -> u64` `.with_insets(insets: Insets)` `.insets() -> Insets` `.set_insets(insets: Insets)` `.snap_distance() -> f32` `.set_snap_distance(points: f32)` `.group(id: GroupId) -> Option<&PanelGroup<P>>` `.group_of(pane: P) -> Option<GroupId>` `.focus(pane: P)` `.raise(g: GroupId)` `.toggle_minimized(g: GroupId)` `.toggle_locked(g: GroupId)` `.bounds(g: GroupId) -> Option<[f32; 4]>` `.to_pref() -> String`

**Insets** `use gpui_glass::layout::Insets;`

Fields, each `f32`: `top`, `right`, `bottom`, `left`

- `Insets::new(top: f32, right: f32, bottom: f32, left: f32)` `Insets::uniform(points: f32)`
- `.frame(viewport: [f32; 2]) -> [f32; 4]`

**GlassPanel**

- `GlassPanel::new(id, width: f32, title: text)`
- `.height(height: Option<f32>)` `.pin(pinned: bool, tip: text, f: handler())` `.drop_hint(hint: Option<DropKind>)` `.lower(lower: Option<LowerSection<P>>)` `.on_reset_size(f: handler(ResizeEdges))` `.on_tab_press(f: handler(P, [f32; 2]))` `.on_resize(f: handler(ResizeEdges, [f32; 2]))` `.eyebrow(text: text)` `.compact(compact: bool)` `.summary(text: Option<SharedString>)` `.tabs(tabs: Vec<(P, SharedString)>, active: Option<P>, on_tab: handler(P))` `.minimized(minimized: bool)` `.max_height(height: f32)` `.body(element)` `.fade_body(fade: bool)` `.actions(actions: Option<AnyElement>)` `.on_close(f: handler())` `.on_minimize(f: handler())` `.on_drag_start(f: handler([f32; 2]))` `.on_bounds(f: impl Fn([f32; 4], f32, &mut App))`

**glass** `use gpui_glass::glass;`

- `glass::glass(radius: f32, cx)`
- `glass::frosted_glass(radius: f32, cx)`

## View transitions

**ViewTransition**

- `ViewTransition::new(id, key: K)`
- `.morph<A, B>(from: items of A, to: items of B) -> Self` `.seconds(seconds: f32)` `.stretch(points: f32)` `.morph_with<A, B>(from: items of A, to: items of B, style: MorphStyle) -> Self` `.morph_style(style: MorphStyle)` `.progress(from: K, t: f32)` `.show_outlines(show: bool)` `.on_frame(f: handler(MorphFrame))` `.morphs(morphs: Morphs)` `.view(view: handler(K) -> E)`
- and gpui's style methods, such as `.absolute()` and `.w(..)`

**Morphs** `use gpui_glass::transition::Morphs;`

- `Morphs::new()`
- `.morph<A, B>(from: items of A, to: items of B) -> Self` `.morph_with<A, B>(from: items of A, to: items of B, style: MorphStyle) -> Self` `.style(style: MorphStyle)` `.seconds(seconds: f32)` `.stretch(points: f32)`

**MorphStyle**

Fields: `seconds: f32`, `drops: bool`, `ease: MorphEase`, `meet: f32`, `pinch: f32`, `settle: f32`, `stagger: f32`, `lag: f32`, `arc: f32`, `join: f32`, `release: f32`, `neck: f32`, `snap: f32`, `roundness: f32`, `volume: f32`, `bead: f32`, `wobble: f32`, `bounces: f32`, `damping: f32`, `fade: f32`, `shine: f32`, `light: f32`, `rim: f32`, `rim_reach: f32`, `glint: f32`, `backlight: f32`, `shade: f32`, `shadow: f32`, `shadow_far: f32`, `shadow_soft: f32`, `text: MorphText`, `squeeze: f32`, `refraction: f32`, `lens: f32`, `ripple: f32`, `ripple_length: f32`, `dispersion: f32`, `alone: MorphAlone`

- `MorphStyle::classic()` `MorphStyle::rain()` `MorphStyle::syrup()` `MorphStyle::snappy()`

**MorphEase** `use gpui_glass::transition::MorphEase;`

`Linear`, `Gentle`, `Quick`

**MorphAlone** `use gpui_glass::transition::MorphAlone;`

`Fade`, `Slide`, `Scale`, `Bud`

**MorphPart**

- `morph_part(name: ElementId) -> Part`
- `morph_shape(shape: MorphShape) -> AnyElement`

**MorphBox**

- `morph_box()`

**MorphShape**

Fields: `fill: Rgba`, `edge: Rgba`, `radius: f32`

**Droplets** `use gpui_glass::transition::Droplets;`

- `Droplets::new(id, drops: items of Droplet)`
- `.style(style: MorphStyle)`

**Droplet** `use gpui_glass::transition::Droplet;`

Fields: `bounds: Bounds<Pixels>`, `radius: f32`, `fill: Rgba`

## A scene, and a simulation's clock

**Viewport**

- `Viewport::new(id, camera: Camera)`
- `.on_change(f: handler(&Camera))` `.paint(f: impl FnOnce(&mut Draw, &mut App))` `.home(camera: Camera)` `.drag(button: MouseButton, gesture: Gesture or None)` `.flat()` `.trackpad()` `.scale_range(min: f32, max: f32)`
- and gpui's style methods, such as `.absolute()` and `.w(..)` and `.child(element)`

**Camera**

Fields: `yaw: f32`, `pitch: f32`, `scale: f32`, `target: [f32; 3]`, `up: Up`

- `Camera::new(scale: f32) -> Camera` `Camera::flat(scale: f32) -> Camera`
- `.with_up(up: Up) -> Camera` `.looking_at(target: [f32; 3]) -> Camera` `.turned(yaw: f32, pitch: f32) -> Camera` `.axes() -> [[f32; 3]; 3]` `.project(p: [f32; 3], center: [f32; 2]) -> [f32; 2]` `.fit(min: [f32; 3], max: [f32; 3], size: [f32; 2], margin: f32)`

**Up** `use gpui_glass::viewport::Up;`

`Y`, `Z`

**Gesture** `use gpui_glass::viewport::Gesture;`

`Orbit`, `Pan`, `Zoom`

**Draw** `use gpui_glass::viewport::Draw;`

- `.camera() -> &Camera` `.bounds() -> Bounds<Pixels>` `.window() -> &mut Window` `.at(p: [f32; 3]) -> Point<Pixels>` `.line(from: [f32; 3], to: [f32; 3], width: f32, color: Hsla)` `.polyline(points: items of [f32; 3], width: f32, color: Hsla)` `.dot(p: [f32; 3], radius: f32, color: Hsla)` `.grid(u: [f32; 3], v: [f32; 3], half: u32, color: Hsla)` `.ground(half: u32, spacing: f32)` `.axes(length: f32)`

**run**

- `run::drive(rate: f64, cx, on_steps: impl Fn(&mut V, u32, &mut Context<V>)) -> Entity<RunLoop>`
- `run::transport(run: &Entity<RunLoop>, cx) -> [ToolButton; 2]`

**RunLoop**

- `RunLoop::new(rate: f64) -> RunLoop`
- `.clock() -> &Clock` `.playing() -> bool` `.steps() -> u64` `.play(window, cx)` `.pause(cx)` `.toggle(window, cx)` `.set_playing(playing: bool, window, cx)` `.step(cx)` `.reset(cx)` `.set_speed(speed: f64, cx)` `.set_rate(rate: f64, cx)` `.set_max_steps(max: u32)`

## Toolbar

**Toolbar**

- `Toolbar::new(id)`
- `.edge(edge: ToolbarEdge)` `.inline()` `.modes(id, value: T, options: &[(T, &str)], on_change: handler(T))` `.tool(button: ToolButton)` `.tools(buttons: items of ToolButton)` `.divider()` `.readout(text: text)` `.child(element)` `.on_bounds(f: impl Fn([f32; 4], &mut App))`

**ToolbarEdge**

`Top`, `Bottom`

**ToolButton**

- `ToolButton::new(id, icon: Icon)`
- `.label(label: text)` `.shortcut(keys: text)` `.selected(selected: bool)` `.toggled(on: bool)` `.disabled(disabled: bool)` `.on_click(f: handler())`

**toolbar** `use gpui_glass::toolbar;`

- `toolbar::height(cx) -> f32`
- `toolbar::tool_for_key(keystroke: &Keystroke, tools: &[(T, &str)]) -> Option<T>`

## Command runner and undo

**CommandRunner**

- `CommandRunner::new(window, cx)`
- `.commands(commands: items of Command)` `.placeholder(text: text)` `.show_all(show_all: bool)` `.max_rows(rows: usize)` `.with_recent(ids: items of text)` `.set_commands(commands: items of Command, cx)` `.recent() -> &[SharedString]` `.is_open() -> bool` `.open(window, cx)` `.close(window, cx)` `.toggle(window, cx)`

**Command**

- `Command::new(id: text, name: text, run: handler())` `Command::action(name: text, action: impl Action)`
- `.id(id: text)` `.description(text: text)` `.keywords(words: items of text)` `.shortcut(keys: text)` `.icon(icon: Icon)` `.disabled(disabled: bool)`

**command_runner** `use gpui_glass::command_runner;`

- `command_runner::bind_key(cx, key: &str)`

**History**

- `History::new(start: text)`
- `.merge_window(window: Duration)` `.capacity(most: usize)` `.clear(start: text)` `.entries() -> &[Entry<S>]` `.at() -> usize` `.can_undo() -> bool` `.can_redo() -> bool` `.record(state: S, label: impl FnOnce(&S) -> String, now: Instant) -> bool` `.jump(index: usize) -> Option<&S>` `.undo() -> Option<&S>` `.redo() -> Option<&S>` `.settle(state: S)`

## Waiting, messages, states

**feedback**

- `feedback::spinner(id) -> Loader`
- `feedback::dots(id) -> Loader`
- `feedback::bars(id) -> Loader`
- `feedback::pulse(id) -> Loader`
- `feedback::loading_row(id, label: text, cx)`
- `feedback::skeleton(id) -> Skeleton`
- `feedback::skeleton_lines(id, lines: usize) -> SkeletonLines`
- `feedback::empty_state(title: text) -> EmptyState`
- `feedback::badge(text: text, tone: Tone, cx)`
- `feedback::live_badge(id, text: text, tone: Tone, cx)`

**Tone** `use gpui_glass::feedback::Tone;`

`Neutral`, `Accent`, `Good`, `Warn`, `Danger`

- `.colors(cx) -> (Rgba, Rgba)`

**Loader** `use gpui_glass::feedback::Loader;`

- `Loader::new(id, kind: LoaderKind)`
- `.size(size: f32)` `.color(color: Rgba)`

**EmptyState** `use gpui_glass::feedback::EmptyState;`

- `.detail(text: text)` `.icon(icon: Icon)` `.action(element)`

**ToastStack**

- `.push(toast: Toast, cx) -> ToastId` `.contains(id: ToastId) -> bool` `.set_progress(id: ToastId, v: f32, cx)` `.dismiss(id: ToastId, cx)`

**Toast**

- `Toast::new(text: text, tone: Tone)`
- `.timeout(duration: Option<Duration>)` `.action(label: text, f: handler())` `.progress(v: f32)`

**LogConsole**

- `LogConsole::new(capacity: usize)`
- `.push(level: LogLevel, text: text, cx)` `.clear(cx)` `.matching() -> usize` `.filter(query: String, minimum: LogLevel, cx)`

**LogLevel**

`Info`, `Warn`, `Error`

## The look

**theme**

- `theme::rgba8(r: u8, g: u8, b: u8, a: u8) -> Rgba`
- `theme::rgb8(r: u8, g: u8, b: u8) -> Rgba`
- `theme::white(alpha: f32) -> Rgba`
- `theme::black(alpha: f32) -> Rgba`
- `theme::tokens(cx) -> Tokens`
- `theme::update(cx, f: impl FnOnce(&mut Tokens))`
- `theme::pal(cx) -> Palette`
- `theme::accent(cx) -> Rgba`
- `theme::ring(cx) -> Rgba`
- `theme::on_accent(cx) -> Rgba`
- `theme::fade(c: Rgba, k: f32) -> Rgba`
- `theme::pt(v: f32, cx) -> Pixels`
- `theme::sizes(cx) -> Sizes`
- `theme::corner_radius(radius: Pixels, cx) -> Pixels`
- `theme::density(cx) -> Density`
- `theme::scaled(v: f32, cx) -> Pixels`

**Palette** `use gpui_glass::theme::Palette;`

Fields, each `Rgba`: `glass_rgb`, `ground`, `glass_stroke`, `chip`, `chip_hover`, `track`, `segment_on`, `quiet`, `hairline`, `bar_track`, `switch_off`, `float_chip`, `float_chip_stroke`, `shadow`, `ink`, `ink_2`, `icon`, `muted`, `faint`, `pure_white`, `blue`, `blue_fill`, `live`, `live_soft`, `warn`, `danger`, `danger_soft`, `danger_hover`, `danger_ink`, `graticule`, `zero_line`, `target_line`, `trigger_line`, `hold_line`, `plot_bg`, `tick`, `tick_major`

- `Palette::DARK`

**Density**

`Comfortable`, `Compact`

- `Density::ALL` `Density::from_key(key: &str) -> Option<Density>` `Density::of(metrics: &Metrics) -> Density`
- `.key() -> &str` `.label() -> &str` `.metrics() -> Metrics`

**ThemePreset**

`Midnight`, `DeepSea`, `Kelp`, `Ember`, `Graphite`

- `ThemePreset::ALL` `ThemePreset::matching(colors: &UiColors) -> Option<ThemePreset>`
- `.name() -> &str` `.colors() -> UiColors`

**Glyph**

`Plus`, `Eye`, `EyeOff`, `Lock`, `Unlock`, `Group`, `Trash`, `Crosshair`, `Square`, `Ellipse`, `Ruler`, `Record`, `Cube`, `Play`, `Pause`, `Stop`, `Step`, `Reset`, `Minus`, `Camera`, `Gear`, `Sliders`, `Pin`, `Pointer`, `Move`, `Rotate`, `Scale`, `Search`, `ZoomIn`, `Hand`, `Orbit`, `Frame`, `Pen`, `Type`, `Comment`, `Layers`, `DockTop`, `DockBottom`, `Help`

**The sizes** that `theme::sizes(cx)` has, each `Pixels`

`space_xxs`, `space_xs`, `space_s`, `space_m`, `space_l`, `space_xl`, `panel_pad`, `control_pad`, `button_pad`, `field_pad`, `tab_pad_y`, `row_h`, `control_h`, `segment_h`, `button_h`, `field_h`, `label_h`, `rail_h`, `handle_r`, `toolbar_h`, `swatch`, `r_control`, `r_group`

**Constants**, for `pt(theme::TEXT_BODY, cx)` and `.font_family(theme::FONT_MONO)`

`theme::R_PANEL`, `theme::R_CARD`, `theme::R_MENU`, `theme::TEXT_CAPTION`, `theme::TEXT_SMALL`, `theme::TEXT_BODY`, `theme::TEXT_TITLE`, `theme::FONT`, `theme::FONT_MONO`

## Settings and motion

**settings**

- `settings::init(cx, initial: InterfaceSettings)`
- `settings::get(cx) -> InterfaceSettings`
- `settings::change(cx, f: impl FnOnce(&mut InterfaceSettings))`
- `settings::observe(cx, f: impl FnMut(InterfaceSettings, &mut App)) -> Subscription`
- `settings::zoom_modifier() -> &str`
- `settings::scale_text(scale: f32) -> String`

**InterfaceSettings**

Fields: `colors: UiColors`, `glass_opacity: f32`, `blur_radius: f32`, `scale: f32`, `density: Density`

- `InterfaceSettings::from_pref(text: &str) -> Option<InterfaceSettings>` `InterfaceSettings::of(tokens: &Tokens) -> InterfaceSettings`
- `.normalized()` `.zoomed_in()` `.zoomed_out()` `.theme() -> Option<ThemePreset>` `.to_pref() -> String` `.apply(cx)`

**InterfaceSettingsPanel**

- `InterfaceSettingsPanel::new(id)`
- `.without_colors()`

**motion**

- `motion::duration() -> Duration`
- `motion::ease(t: f32) -> f32`
- `motion::ease_in_out(t: f32) -> f32`
- `motion::lerp(a: f32, b: f32, t: f32) -> f32`
- `motion::mix(a: Rgba, b: Rgba, t: f32) -> Rgba`
- `motion::eased(id, target: f32, window, cx) -> f32`
- `motion::eased_over(id, target: f32, seconds: f32, window, cx) -> f32`
- `motion::eased_flag(id, on: bool, window, cx) -> f32`
- `motion::phase(id, period: Duration, window, cx) -> f32`

**Variables**

- `Variables::new()` `Variables::from_pref(line: &str) -> Option<Self>`
- `.with_units(units: items of Unit)` `.iter() -> std::slice::Iter<'_, Variable>` `.len() -> usize` `.is_empty() -> bool` `.find(name: &str) -> Option<&Variable>` `.variable(id: VariableId) -> Option<&Variable>` `.value(id: VariableId) -> Result<&Quantity, String>` `.add(name: &str, expression: &str, note: &str) -> Result<VariableId, VariableError>` `.add_new() -> VariableId` `.remove(id: VariableId)` `.rename(id: VariableId, name: &str) -> Result<(), VariableError>` `.set_expression(id: VariableId, expression: &str) -> Result<(), VariableError>` `.set_number(id: VariableId, number: f64)` `.literal(id: VariableId) -> Option<Quantity>` `.set_note(id: VariableId, note: &str)` `.eval(text: &str) -> Result<Quantity, ExprError>` `.eval_in(text: &str, unit: Option<&Unit>) -> Result<f64, String>` `.follow_renames(text: &str) -> String` `.to_pref() -> String`

**VariablesPanel**

- `VariablesPanel::new(id)`
