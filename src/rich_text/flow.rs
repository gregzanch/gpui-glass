//! Lays out text with formulas in it. gpui's text element holds only
//! glyphs of its fonts, so a line that mixes them is broken and placed
//! here: words and formulas side by side on one baseline, the line made
//! taller where a formula needs it.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::*;

use super::{Piece, Runs};
use crate::math::{fit, Formula};
use crate::theme::{self, pal};

/// Room above and below a formula on a line of its own, as a share of the
/// text's size.
const DISPLAY_ROOM: f32 = 0.45;
/// The least room between a tall formula and the lines around it, in
/// points.
const LINE_ROOM: f32 = 1.0;

/// One thing on a line that is not broken in two.
#[derive(Clone, Debug)]
enum Atom {
    /// A word and the spaces after it, as a range of the text.
    Word(Range<usize>),
    Formula(Formula),
    /// A formula on a line of its own.
    Display(Formula),
    /// The end of a line as written.
    Newline,
}

/// The element: text and formulas, not yet laid out.
pub(super) struct Flow {
    runs: Runs,
    atoms: Vec<Atom>,
}

/// Where a word can break within itself: around the characters of scripts
/// written without spaces.
fn breaks_anywhere(c: char) -> bool {
    matches!(u32::from(c),
        0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

/// One line of text as words with the spaces after them. `offset` is where
/// it starts in the whole.
fn words(line: &str, offset: usize, atoms: &mut Vec<Atom>) {
    let mut start = 0;
    let mut before: Option<char> = None;
    for (at, c) in line.char_indices() {
        let new_word = before.is_some_and(|before| {
            (before.is_whitespace() && !c.is_whitespace())
                || (breaks_anywhere(c) && !before.is_whitespace())
                || (breaks_anywhere(before) && c.is_alphanumeric())
        });
        if new_word {
            atoms.push(Atom::Word(offset + start..offset + at));
            start = at;
        }
        before = Some(c);
    }
    if start < line.len() {
        atoms.push(Atom::Word(offset + start..offset + line.len()));
    }
}

impl Flow {
    pub fn new(pieces: &[Piece], cx: &App) -> Self {
        let mut flow = Flow {
            runs: Runs::default(),
            atoms: Vec::new(),
        };
        for piece in pieces {
            match piece {
                Piece::Text(span) => {
                    let range = flow.runs.push(span, cx);
                    let mut at = range.start;
                    for (i, line) in span.text.split('\n').enumerate() {
                        if i > 0 {
                            flow.atoms.push(Atom::Newline);
                            at += 1;
                        }
                        // the space before `$$..$$` ends a line, and the one
                        // after it would start one
                        let line = match flow.atoms.last() {
                            Some(Atom::Display(_)) => {
                                let trimmed = line.trim_start();
                                at += line.len() - trimmed.len();
                                trimmed
                            }
                            _ => line,
                        };
                        words(line, at, &mut flow.atoms);
                        at += line.len();
                    }
                }
                Piece::Math { source, display } => match Formula::kept(source, *display) {
                    Ok(formula) => {
                        flow.atoms.push(if *display {
                            Atom::Display(formula)
                        } else {
                            Atom::Formula(formula)
                        });
                    }
                    // as it was written, where it stands
                    Err(_) => {
                        let start = flow.runs.text.len();
                        flow.runs.text.push_str(source);
                        let range = start..flow.runs.text.len();
                        let danger = HighlightStyle {
                            color: Some(pal(cx).danger.into()),
                            ..HighlightStyle::default()
                        };
                        flow.runs.styles.push((range.clone(), danger));
                        flow.runs
                            .mono
                            .push((range.clone(), theme::FONT_MONO.into()));
                        flow.atoms.push(Atom::Word(range));
                    }
                },
            }
        }
        flow
    }
}

/// What the lines depend on, taken while the element's style is known.
struct Setting {
    text: String,
    runs: Vec<TextRun>,
    atoms: Vec<Atom>,
    style: TextStyle,
    font_size: Pixels,
    line_height: Pixels,
    /// The text's reach above and below the baseline.
    ascent: Pixels,
    descent: Pixels,
}

/// One thing placed on a line, `x` from its left end.
enum Placed {
    Text(Pixels, Box<ShapedLine>),
    Formula(Pixels, Formula, Pixels),
}

struct Line {
    placed: Vec<Placed>,
    width: Pixels,
    /// From the top of the line to the baseline.
    baseline: Pixels,
    height: Pixels,
    centered: bool,
}

#[derive(Default)]
struct Lines {
    /// The width they were broken at; `None` is as wide as they like.
    room: Option<Pixels>,
    lines: Vec<Line>,
    size: Size<Pixels>,
}

impl Setting {
    fn new(flow: &mut Flow, window: &mut Window) -> Self {
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = window.pixel_snap(
            style
                .line_height
                .to_pixels(font_size.into(), window.rem_size()),
        );
        let text = std::mem::take(&mut flow.runs.text);
        // one run per styled range and one per gap between two
        let mut runs = Vec::new();
        let mut at = 0;
        for (range, highlight) in &flow.runs.styles {
            if at < range.start {
                runs.push(style.to_run(range.start - at));
            }
            let mut run = style.clone().highlight(*highlight).to_run(range.len());
            if let Some((_, family)) = flow.runs.mono.iter().find(|(mono, _)| mono == range) {
                run.font.family = family.clone();
            }
            runs.push(run);
            at = range.end;
        }
        if at < text.len() {
            runs.push(style.to_run(text.len() - at));
        }
        let probe =
            window
                .text_system()
                .shape_line("x".into(), font_size, &[style.to_run(1)], None);
        Setting {
            text,
            runs,
            atoms: std::mem::take(&mut flow.atoms),
            style,
            font_size,
            line_height,
            ascent: probe.ascent,
            // below the baseline is down, though some text systems say it
            // as a negative number
            descent: probe.descent.abs(),
        }
    }

    fn shape(&self, range: Range<usize>, window: &Window) -> ShapedLine {
        let mut runs = Vec::new();
        let mut at = 0;
        for run in &self.runs {
            let (start, end) = (at.max(range.start), (at + run.len).min(range.end));
            if start < end {
                runs.push(TextRun {
                    len: end - start,
                    ..run.clone()
                });
            }
            at += run.len;
            if at >= range.end {
                break;
            }
        }
        let text = SharedString::from(self.text[range].to_owned());
        window
            .text_system()
            .shape_line(text, self.font_size, &runs, None)
    }

    /// The width of a word without the spaces after it, and with them.
    fn measure(&self, range: &Range<usize>, window: &Window) -> (Pixels, Pixels) {
        let shaped = self.shape(range.clone(), window);
        let bare = self.text[range.clone()].trim_end().len();
        (shaped.x_for_index(bare), shaped.width())
    }

    /// Whether a line may end after `atom`.
    fn ends_open(&self, atom: &Atom, next: &Atom) -> bool {
        match (atom, next) {
            (Atom::Word(range), next) => {
                let text = &self.text[range.clone()];
                text.ends_with(char::is_whitespace)
                    || match next {
                        // two words with no space between them come from two
                        // spans, or from a script without spaces
                        Atom::Word(next) => {
                            text.ends_with(breaks_anywhere)
                                || self.text[next.clone()].starts_with(breaks_anywhere)
                        }
                        _ => false,
                    }
            }
            // a formula keeps the comma after it
            (Atom::Formula(_), Atom::Word(next)) => {
                self.text[next.clone()].starts_with(char::is_whitespace)
            }
            _ => true,
        }
    }

    /// Break into lines no wider than `room`.
    fn lay(&self, room: Option<Pixels>, window: &Window) -> Lines {
        let wrap = room.filter(|_| self.style.white_space == WhiteSpace::Normal);
        let mut rows: Vec<Vec<Atom>> = vec![Vec::new()];
        // the width of the last row
        let mut used = px(0.0);
        let mut at = 0;
        while at < self.atoms.len() {
            match &self.atoms[at] {
                Atom::Newline => {
                    // a display formula has ended its line already
                    let after_display = at > 0 && matches!(self.atoms[at - 1], Atom::Display(_));
                    if !after_display {
                        rows.push(Vec::new());
                        used = px(0.0);
                    }
                    at += 1;
                    continue;
                }
                Atom::Display(_) => {
                    if self.blank(rows.last()) {
                        rows.pop();
                    }
                    rows.push(vec![self.atoms[at].clone()]);
                    rows.push(Vec::new());
                    used = px(0.0);
                    at += 1;
                    continue;
                }
                Atom::Word(_) | Atom::Formula(_) => {}
            }
            // everything up to the next place a line may end
            let mut end = at + 1;
            while end < self.atoms.len()
                && matches!(self.atoms[end], Atom::Word(_) | Atom::Formula(_))
                && !self.ends_open(&self.atoms[end - 1], &self.atoms[end])
            {
                end += 1;
            }
            let group = &self.atoms[at..end];
            let mut bare = px(0.0);
            let mut full = px(0.0);
            for atom in group {
                let (b, f) = match atom {
                    Atom::Word(range) => self.measure(range, window),
                    Atom::Formula(formula) => {
                        let width = formula.width(self.font_size);
                        (width, width)
                    }
                    Atom::Display(_) | Atom::Newline => continue,
                };
                bare = full + b;
                full += f;
            }
            if let Some(wrap) = wrap {
                if used > px(0.0) && used + bare > wrap {
                    rows.push(Vec::new());
                    used = px(0.0);
                }
                if used == px(0.0) && bare > wrap {
                    used = self.split(group, wrap, &mut rows, window);
                    at = end;
                    continue;
                }
            }
            if let Some(row) = rows.last_mut() {
                row.extend(group.iter().cloned());
            }
            used += full;
            at = end;
        }
        // a display formula at the end leaves no empty line under it
        if rows.len() > 1 && rows.last().is_some_and(Vec::is_empty) {
            let displayed = matches!(rows[rows.len() - 2].as_slice(), [Atom::Display(_)]);
            if displayed {
                rows.pop();
            }
        }
        if let Some(most) = self.style.line_clamp {
            rows.truncate(most.max(1));
        }
        let mut lines: Vec<Line> = rows
            .into_iter()
            .map(|row| self.line(&row, room, window))
            .collect();
        if wrap.is_none() {
            if let (Some(room), Some(TextOverflow::Truncate(mark))) =
                (room, &self.style.text_overflow)
            {
                for line in &mut lines {
                    self.truncate(line, room, mark, window);
                }
            }
        }
        let width = lines
            .iter()
            .map(|line| line.width)
            .fold(px(0.0), Pixels::max);
        let height = lines
            .iter()
            .fold(px(0.0), |height, line| height + line.height);
        Lines {
            room,
            lines,
            size: size(width.ceil(), height),
        }
    }

    /// Whether a row has nothing to see on it.
    fn blank(&self, row: Option<&Vec<Atom>>) -> bool {
        row.is_none_or(|row| {
            row.iter().all(|atom| match atom {
                Atom::Word(range) => self.text[range.clone()].trim().is_empty(),
                _ => false,
            })
        })
    }

    /// Put a group that is wider than a line on as many as it takes,
    /// breaking its words between characters. Returns the width used of
    /// the last.
    fn split(
        &self,
        group: &[Atom],
        wrap: Pixels,
        rows: &mut Vec<Vec<Atom>>,
        window: &Window,
    ) -> Pixels {
        // the group starts a line of its own
        let mut used = px(0.0);
        let put = |rows: &mut Vec<Vec<Atom>>, atom: Atom| {
            if let Some(row) = rows.last_mut() {
                row.push(atom);
            }
        };
        for atom in group {
            match atom {
                Atom::Word(range) => {
                    let mut start = range.start;
                    while start < range.end {
                        let shaped = self.shape(start..range.end, window);
                        let text = &self.text[start..range.end];
                        let fits = text
                            .char_indices()
                            .map(|(i, c)| i + c.len_utf8())
                            .take_while(|&i| used + shaped.x_for_index(i) <= wrap)
                            .last();
                        let length = match fits {
                            Some(length) => length,
                            // none in what is left of this line
                            None if used > px(0.0) => {
                                rows.push(Vec::new());
                                used = px(0.0);
                                continue;
                            }
                            // not one on a line of its own: put it there anyway
                            None => text.chars().next().map_or(text.len(), char::len_utf8),
                        };
                        put(rows, Atom::Word(start..start + length));
                        used += shaped.x_for_index(length);
                        start += length;
                    }
                }
                Atom::Formula(formula) => {
                    let width = formula.width(self.font_size);
                    if used > px(0.0) && used + width > wrap {
                        rows.push(Vec::new());
                        used = px(0.0);
                    }
                    put(rows, atom.clone());
                    used += width;
                }
                Atom::Display(_) | Atom::Newline => {}
            }
        }
        used
    }

    /// Place a row's atoms: neighboring words are shaped as one, so that
    /// they sit as they would in plain text.
    fn line(&self, row: &[Atom], room: Option<Pixels>, window: &Window) -> Line {
        let half_gap = (self.line_height - self.ascent - self.descent) / 2.0;
        let mut above = half_gap + self.ascent;
        let mut below = self.line_height - above;
        if let [Atom::Display(formula)] = row {
            let natural = formula.width(self.font_size).ceil();
            let font_size = self.font_size * room.map_or(1.0, |room| fit(natural, room));
            let gap = self.font_size * DISPLAY_ROOM;
            above = (formula.ascent(font_size) + gap).ceil();
            below = (formula.descent(font_size) + gap).ceil();
            return Line {
                width: formula.width(font_size),
                placed: vec![Placed::Formula(px(0.0), formula.clone(), font_size)],
                baseline: above,
                height: above + below,
                centered: true,
            };
        }
        let mut placed = Vec::new();
        let mut x = px(0.0);
        let mut pending: Option<Range<usize>> = None;
        let mut atoms = row.iter().peekable();
        while let Some(atom) = atoms.next() {
            match atom {
                Atom::Word(range) => {
                    let range = match pending.take() {
                        Some(before) if before.end == range.start => before.start..range.end,
                        Some(before) => {
                            let shaped = self.shape(before, window);
                            let width = shaped.width();
                            placed.push(Placed::Text(x, Box::new(shaped)));
                            x += width;
                            range.clone()
                        }
                        None => range.clone(),
                    };
                    if matches!(atoms.peek(), Some(Atom::Word(_))) {
                        pending = Some(range);
                        continue;
                    }
                    // the spaces a line ends in are not part of its width
                    let range = if atoms.peek().is_none() {
                        range.start..range.start + self.text[range].trim_end().len()
                    } else {
                        range
                    };
                    if range.is_empty() {
                        continue;
                    }
                    let shaped = self.shape(range, window);
                    let width = shaped.width();
                    placed.push(Placed::Text(x, Box::new(shaped)));
                    x += width;
                }
                Atom::Formula(formula) => {
                    // one that fits the line leaves its height alone
                    let up = formula.ascent(self.font_size);
                    let down = formula.descent(self.font_size);
                    if up > above {
                        above = up + px(LINE_ROOM);
                    }
                    if down > below {
                        below = down + px(LINE_ROOM);
                    }
                    placed.push(Placed::Formula(x, formula.clone(), self.font_size));
                    x += formula.width(self.font_size);
                }
                Atom::Display(_) | Atom::Newline => {}
            }
        }
        let baseline = window.pixel_snap(above);
        Line {
            placed,
            width: x,
            baseline,
            height: window.pixel_snap(above + below).max(self.line_height),
            centered: false,
        }
    }

    /// Cut a line that is wider than `room` and end it in `mark`.
    fn truncate(&self, line: &mut Line, room: Pixels, mark: &str, window: &Window) {
        if line.width <= room {
            return;
        }
        let run = self.style.to_run(mark.len());
        let mark = window.text_system().shape_line(
            SharedString::from(mark.to_owned()),
            self.font_size,
            &[run],
            None,
        );
        let room = (room - mark.width()).max(px(0.0));
        let mut end = px(0.0);
        let mut kept = Vec::new();
        for placed in std::mem::take(&mut line.placed) {
            match placed {
                Placed::Text(x, shaped) if x + shaped.width() <= room => {
                    end = x + shaped.width();
                    kept.push(Placed::Text(x, shaped));
                }
                Placed::Text(x, shaped) => {
                    let fits = shaped
                        .text
                        .char_indices()
                        .map(|(i, c)| i + c.len_utf8())
                        .take_while(|&i| x + shaped.x_for_index(i) <= room)
                        .last()
                        .unwrap_or(0);
                    if fits > 0 {
                        let (head, _) = shaped.split_at(fits);
                        end = x + head.width();
                        kept.push(Placed::Text(x, Box::new(head)));
                    }
                    break;
                }
                Placed::Formula(x, formula, font_size) => {
                    let right = x + formula.width(font_size);
                    if right > room {
                        break;
                    }
                    end = right;
                    kept.push(Placed::Formula(x, formula, font_size));
                }
            }
        }
        line.width = end + mark.width();
        kept.push(Placed::Text(end, Box::new(mark)));
        line.placed = kept;
    }
}

/// The layout of one frame, filled in while gpui measures.
#[derive(Clone)]
pub(super) struct Laid {
    setting: Rc<Setting>,
    lines: Rc<RefCell<Option<Lines>>>,
}

impl Laid {
    /// The lines for a box `room` wide, from the last time if that was the
    /// same.
    fn lay(&self, room: Option<Pixels>, window: &Window) -> Size<Pixels> {
        let mut lines = self.lines.borrow_mut();
        match lines.as_ref() {
            Some(lines) if lines.room == room => lines.size,
            _ => lines.insert(self.setting.lay(room, window)).size,
        }
    }
}

impl Element for Flow {
    type RequestLayoutState = Laid;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, Laid) {
        let laid = Laid {
            setting: Rc::new(Setting::new(self, window)),
            lines: Rc::default(),
        };
        let measured = laid.clone();
        let id = window.request_measured_layout(Style::default(), move |known, room, window, _| {
            let room = known.width.or(match room.width {
                AvailableSpace::Definite(room) => Some(room),
                // gpui's own text does not shrink to its longest word either
                AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
            });
            let laid = measured.lay(room, window);
            size(known.width.unwrap_or(laid.width), laid.height)
        });
        (id, laid)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        laid: &mut Laid,
        window: &mut Window,
        _: &mut App,
    ) {
        // gpui may have kept a size it measured before the last one
        let size = laid.lines.borrow().as_ref().map(|lines| lines.size);
        if size.is_none_or(|size| size.width > bounds.size.width + px(0.5)) {
            laid.lay(Some(bounds.size.width), window);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        laid: &mut Laid,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let setting = laid.setting.clone();
        let lines = laid.lines.borrow();
        let Some(lines) = lines.as_ref() else {
            return;
        };
        let mut top = bounds.top();
        for line in &lines.lines {
            let spare = (bounds.size.width - line.width).max(px(0.0));
            let indent = match setting.style.text_align {
                _ if line.centered => spare / 2.0,
                TextAlign::Left => px(0.0),
                TextAlign::Center => spare / 2.0,
                TextAlign::Right => spare,
            };
            let baseline = point(bounds.left() + indent, top + line.baseline);
            for placed in &line.placed {
                match placed {
                    Placed::Text(x, shaped) => {
                        // gpui centers the glyphs in the height it is given
                        let height = setting.line_height;
                        let gap = (height - shaped.ascent - shaped.descent) / 2.0;
                        let origin = baseline + point(*x, -gap - shaped.ascent);
                        let left = TextAlign::Left;
                        // glyphs that cannot be drawn are left out, as gpui's
                        // own text element would
                        let _ = shaped.paint_background(origin, height, left, None, window, cx);
                        let _ = shaped.paint(origin, height, left, None, window, cx);
                    }
                    Placed::Formula(x, formula, font_size) => {
                        let origin = baseline + point(*x, px(0.0));
                        let color = setting.style.color;
                        formula.paint(origin, *font_size, color, window, cx);
                    }
                }
            }
            top += line.height;
        }
    }
}
