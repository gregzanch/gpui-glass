struct Swatch {
    id: u64,
    name: String,
    color: [u8; 3],
}

/// Cards that wrap onto the next line when the row is full, in an area that
/// scrolls. Give it the height it may take: here all of its parent.
fn cards(swatches: &[Swatch], chosen: Option<u64>, cx: &mut Context<Main>) -> AnyElement {
    if swatches.is_empty() {
        return feedback::empty_state("No colors")
            .detail("Try another word")
            .into_any_element();
    }
    let s = theme::sizes(cx);
    let all: Vec<_> = swatches
        .iter()
        .map(|swatch| card(swatch, chosen == Some(swatch.id), cx))
        .collect();
    div()
        .id("cards") // what scrolls needs an id
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_wrap()
        .content_start()
        .gap(s.space_m)
        .children(all)
        .into_any_element()
}

fn card(swatch: &Swatch, on: bool, cx: &mut Context<Main>) -> AnyElement {
    let (p, s) = (pal(cx), theme::sizes(cx));
    let id = swatch.id;
    let [r, g, b] = swatch.color;
    div()
        .id(("swatch", id))
        .w(theme::scaled(96.0, cx))
        .p(s.space_s)
        .flex()
        .flex_col()
        .gap(s.space_xs)
        .rounded(s.r_group)
        .border_1()
        .border_color(if on { accent(cx) } else { p.hairline })
        .bg(p.chip)
        .hover(|d| d.bg(p.chip_hover))
        .cursor_pointer()
        .on_click(cx.listener(move |main, _, _, cx| {
            main.chosen = Some(id);
            cx.notify();
        }))
        .child(
            div()
                .h(theme::scaled(40.0, cx))
                .rounded(s.r_control)
                .bg(theme::rgb8(r, g, b)),
        )
        .child(
            div()
                .text_size(pt(theme::TEXT_SMALL, cx))
                .text_color(p.ink)
                .truncate()
                .child(swatch.name.clone()),
        )
        .key_stop(cx)
        .mark(Mark::button(swatch.name.clone()).selected(on))
        .into_any_element()
}
