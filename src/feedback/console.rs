use crate::{
    bind::Bind,
    controls::checkbox_row,
    theme::{self, pal, pt},
    widgets::{text_row, Segmented},
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::collections::VecDeque;
use std::ops::Range;

/// Severity of a log entry, from least to most urgent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    /// Routine events.
    #[default]
    Info,
    /// Recoverable problem.
    Warn,
    /// Failed operation.
    Error,
}

/// Bounded, virtualized log. Keep one `Entity<LogConsole>` and append
/// events on the UI thread. Only matching rows in view build elements.
pub struct LogConsole {
    entries: VecDeque<(LogLevel, SharedString)>,
    first: usize,
    matches: VecDeque<usize>,
    capacity: usize,
    minimum: LogLevel,
    query: String,
    needle: String,
    follow: bool,
    scroll: UniformListScrollHandle,
}
impl LogConsole {
    /// Keep the last `capacity` events (at least one).
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            first: 0,
            matches: VecDeque::new(),
            capacity: capacity.max(1),
            minimum: LogLevel::Info,
            query: String::new(),
            needle: String::new(),
            follow: true,
            scroll: UniformListScrollHandle::new(),
        }
    }
    fn accepts(&self, level: LogLevel, text: &str) -> bool {
        level >= self.minimum
            && (self.needle.is_empty() || text.to_lowercase().contains(&self.needle))
    }
    fn reveal(&self) {
        if self.follow && !self.matches.is_empty() {
            self.scroll
                .scroll_to_item(self.matches.len() - 1, ScrollStrategy::Bottom);
        }
    }
    /// Append one event. Newlines display as spaces.
    pub fn push(&mut self, level: LogLevel, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let mut text = text.into();
        if text.contains(['\n', '\r']) {
            text = text.replace(['\n', '\r'], " ").into();
        }
        if self.entries.len() == self.capacity {
            self.entries.pop_front();
            if self.matches.front() == Some(&self.first) {
                self.matches.pop_front();
            }
            self.first += 1;
        }
        if self.accepts(level, &text) {
            self.matches.push_back(self.first + self.entries.len());
        }
        self.entries.push_back((level, text));
        self.reveal();
        cx.notify();
    }
    /// Remove stored events without changing the filters.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.entries.clear();
        self.matches.clear();
        self.first = 0;
        cx.notify();
    }
    /// Number of entries passing both filters.
    pub fn matching(&self) -> usize {
        self.matches.len()
    }
    /// Match a case-insensitive substring and a minimum severity.
    pub fn filter(&mut self, query: String, minimum: LogLevel, cx: &mut Context<Self>) {
        self.needle = query.to_lowercase();
        self.query = query;
        self.minimum = minimum;
        self.matches = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, (level, text))| self.accepts(*level, text))
            .map(|(i, _)| i + self.first)
            .collect();
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.reveal();
        cx.notify();
    }
    fn rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Div> {
        let p = pal(cx);
        range
            .filter_map(|i| {
                let (level, text) = self.entries.get(*self.matches.get(i)? - self.first)?;
                let (name, color) = match level {
                    LogLevel::Info => ("INFO", p.blue),
                    LogLevel::Warn => ("WARN", p.warn),
                    LogLevel::Error => ("ERROR", p.danger_ink),
                };
                Some(
                    div()
                        .flex()
                        .items_center()
                        .w_full()
                        .h(pt(23., cx))
                        .text_size(pt(11., cx))
                        .font_family(theme::FONT_MONO)
                        .child(
                            div()
                                .w(pt(50., cx))
                                .flex_none()
                                .text_color(color)
                                .child(name),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(p.ink_2)
                                .child(text.clone()),
                        ),
                )
            })
            .collect()
    }
}
impl Render for LogConsole {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reveal =
            crate::motion::switched("log-filter", (&self.needle, self.minimum as u8), w, cx);
        let filter = text_row(
            "log-search",
            "",
            &self.query,
            cx.bind_with(|s, q, _, cx| s.filter(q, s.minimum, cx)),
        )
        .placeholder("Search log");
        let levels = Segmented::new(
            "severity",
            self.minimum,
            &[
                (LogLevel::Info, "All"),
                (LogLevel::Warn, "Warn+"),
                (LogLevel::Error, "Errors"),
            ],
        )
        .on_change(cx.bind_with(|s, level, _, cx| s.filter(s.query.clone(), level, cx)));
        let follow = checkbox_row(
            "follow",
            "Follow",
            self.follow,
            cx.bind(|s, on| {
                s.follow = on;
                s.reveal();
            }),
            cx,
        );
        div()
            .id("log-console")
            .size_full()
            .flex()
            .flex_col()
            .gap(pt(6., cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(pt(8., cx))
                    .child(div().flex_1().min_w_0().child(filter))
                    .child(follow),
            )
            .child(levels)
            .when_else(
                self.matches.is_empty(),
                |d| d.child(crate::widgets::caption("No matching entries", cx)),
                |d| {
                    d.child(
                        uniform_list("entries", self.matches.len(), cx.processor(Self::rows))
                            .opacity(0.65 + 0.35 * reveal)
                            .track_scroll(&self.scroll)
                            .flex_1()
                            .min_h_0()
                            .w_full(),
                    )
                },
            )
    }
}
