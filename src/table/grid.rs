//! Selection is in view order. Resolve to source rows before handing a batch
//! to the app, so a sort triggered by the first write cannot redirect the rest.
use super::*;
use crate::widgets::ChangeHandler;
use gpui_kit::component::input::{Input, InputEvent, InputState};

/// One change to the backing data, with zero-based indices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellEdit {
    /// Row in application order, even when sorted.
    pub row: usize,
    /// Column in declaration order.
    pub column: usize,
    /// User input before validation.
    pub text: String,
}
type Index = [usize; 2];
type Handler = ChangeHandler<Vec<CellEdit>>;
pub(super) struct Grid {
    pub focus: FocusHandle,
    anchor: Index,
    lead: Index,
    editing: Option<Index>,
    input: Entity<InputState>,
    handler: Handler,
    _events: Subscription,
}
impl Grid {
    pub fn new(handler: Handler, w: &mut Window, cx: &mut Context<TableModel>) -> Self {
        let input = cx.new(|cx| InputState::new(w, cx));
        let events = cx.subscribe_in(&input, w, |state, input, event: &InputEvent, w, cx| {
            let Some(grid) = state.delegate_mut().grid.as_mut() else {
                return;
            };
            if !matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                return;
            }
            let Some([row, column]) = grid.editing.take() else {
                return;
            };
            let text = input.read(cx).value().to_string();
            if matches!(event, InputEvent::PressEnter { .. }) {
                grid.focus.focus(w, cx);
            }
            (grid.handler)(vec![CellEdit { row, column, text }], w, cx);
            cx.notify();
        });
        Self {
            focus: cx.focus_handle().tab_stop(true),
            anchor: [0; 2],
            lead: [0; 2],
            editing: None,
            input,
            handler,
            _events: events,
        }
    }
    pub fn sync(&mut self, handler: Handler, dims: Index) {
        self.handler = handler;
        for (i, len) in dims.into_iter().enumerate() {
            self.anchor[i] = self.anchor[i].min(len.saturating_sub(1));
            self.lead[i] = self.lead[i].min(len.saturating_sub(1));
            if self.editing.is_some_and(|cell| cell[i] >= len) {
                self.editing = None;
            }
        }
    }
    fn bounds(&self) -> [Index; 2] {
        let [a, b] = self.anchor;
        let [c, d] = self.lead;
        [[a.min(c), b.min(d)], [a.max(c), b.max(d)]]
    }
    pub fn cell(
        &self,
        at: Index,
        source: usize,
        content: Div,
        window: &mut Window,
        cx: &mut Context<TableModel>,
    ) -> AnyElement {
        if self.editing == Some([source, at[1]]) {
            return Input::new(&self.input).xsmall().into_any_element();
        }
        let [[r, c], [y, x]] = self.bounds();
        let selected = (r..=y).contains(&at[0]) && (c..=x).contains(&at[1]);
        let accent = theme::accent(cx);
        let selection = crate::motion::eased_flag(
            ElementId::named_usize(format!("grid-{}", at[1]), at[0]),
            selected,
            window,
            cx,
        );
        div()
            .size_full()
            .flex()
            .items_center()
            .cursor_pointer()
            .when(selection > 0., |d| d.bg(fade(accent, 0.22 * selection)))
            .when(at == self.lead, |d| d.border_1().border_color(accent))
            .child(content)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |state, e: &MouseDownEvent, w, cx| {
                    let rows = state.delegate_mut();
                    let Some(grid) = rows.grid.as_mut() else {
                        return;
                    };
                    if !e.modifiers.shift {
                        grid.anchor = at;
                    }
                    grid.lead = at;
                    if e.click_count >= 2 {
                        begin(rows, w, cx);
                    } else {
                        grid.focus.focus(w, cx);
                    }
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |state, e: &MouseMoveEvent, w, cx| {
                let Some(grid) = state.delegate_mut().grid.as_mut() else {
                    return;
                };
                if e.dragging() && grid.focus.is_focused(w) && grid.lead != at {
                    grid.lead = at;
                    cx.notify();
                }
            }))
            .into_any_element()
    }
}
fn begin(rows: &mut Rows, w: &mut Window, cx: &mut Context<TableModel>) {
    let Some(grid) = &rows.grid else { return };
    let [r, c] = grid.lead;
    let source = rows.source(r);
    if source >= rows.rows || c >= rows.columns.len() {
        return;
    }
    let value = rows.cell_text(r, c, cx);
    if let Some(grid) = &mut rows.grid {
        grid.editing = Some([source, c]);
        grid.input.update(cx, |input, cx| {
            input.set_value(value, w, cx);
            input.focus(w, cx);
            input.select_all(w, cx);
        });
    }
}
fn paste(rows: &Rows, [r, c]: Index, text: &str) -> Vec<CellEdit> {
    let mut edits = Vec::new();
    for (i, line) in text.lines().take(rows.rows.saturating_sub(r)).enumerate() {
        let row = rows.source(r + i);
        for (j, value) in line
            .split('\t')
            .take(rows.columns.len().saturating_sub(c))
            .enumerate()
        {
            edits.push(CellEdit {
                row,
                column: c + j,
                text: value.into(),
            });
        }
    }
    edits
}
pub(super) fn key(
    state: &mut TableModel,
    e: &KeyDownEvent,
    w: &mut Window,
    cx: &mut Context<TableModel>,
) {
    let rows = state.delegate_mut();
    let Some(grid) = rows.grid.as_mut() else {
        return;
    };
    let key = e.keystroke.key.as_str();
    let mods = e.keystroke.modifiers;
    if grid.editing.is_some() {
        if key != "escape" {
            return;
        }
        grid.editing = None;
        grid.focus.focus(w, cx);
    } else if rows.rows == 0 || rows.columns.is_empty() {
        return;
    } else if mods.platform || mods.control {
        let [start @ [r, c], [y, x]] = grid.bounds();
        let handler = grid.handler.clone();
        match key {
            "a" => {
                grid.anchor = [0, 0];
                grid.lead = [rows.rows - 1, rows.columns.len() - 1];
            }
            "c" => {
                let mut text = String::new();
                for i in r..=y {
                    if i > r {
                        text.push('\n');
                    }
                    for j in c..=x {
                        if j > c {
                            text.push('\t');
                        }
                        text.push_str(&rows.cell_text(i, j, cx).replace(['\n', '\r', '\t'], " "));
                    }
                }
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            "v" => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let edits = paste(rows, start, &text);
                    if !edits.is_empty() {
                        handler(edits, w, cx);
                    }
                }
            }
            _ => return,
        }
    } else if key == "enter" || key == "f2" {
        begin(rows, w, cx);
    } else {
        let [r, c] = grid.lead;
        grid.lead = match key {
            "left" => [r, c.saturating_sub(1)],
            "right" => [r, (c + 1).min(rows.columns.len() - 1)],
            "up" => [r.saturating_sub(1), c],
            "down" => [(r + 1).min(rows.rows - 1), c],
            _ => return,
        };
        if !mods.shift {
            grid.anchor = grid.lead;
        }
        let [y, x] = grid.lead;
        if r != y {
            state.scroll_to_row(y, cx);
        }
        if c != x {
            state.scroll_to_col(x, cx);
        }
    }
    cx.stop_propagation();
    w.prevent_default();
    cx.notify();
}
