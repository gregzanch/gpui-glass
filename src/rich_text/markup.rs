//! Reads the markup of [`RichText::markup`].

use super::{Highlight, Piece, RichText, Span, SpanStyle};

/// A pair of marks around styled text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Bold,
    Italic,
    Strike,
    Highlight,
    Underline,
}

impl Mark {
    const COUNT: usize = 5;

    fn on(self, style: &SpanStyle) -> bool {
        match self {
            Mark::Bold => style.bold,
            Mark::Italic => style.italic,
            Mark::Strike => style.strike,
            Mark::Highlight => style.highlight != Highlight::Off,
            Mark::Underline => style.underline,
        }
    }

    fn apply(self, mut style: SpanStyle) -> SpanStyle {
        match self {
            Mark::Bold => style.bold = true,
            Mark::Italic => style.italic = true,
            Mark::Strike => style.strike = true,
            Mark::Highlight => style.highlight = Highlight::Marker,
            Mark::Underline => style.underline = true,
        }
        style
    }
}

/// The marks a run of `length` of `letter` can be, the longest first.
fn marks(letter: u8, length: usize) -> &'static [(usize, &'static [Mark])] {
    match (letter, length) {
        (b'*' | b'_', 3) => &[
            (3, &[Mark::Bold, Mark::Italic]),
            (2, &[Mark::Bold]),
            (1, &[Mark::Italic]),
        ],
        (b'*' | b'_', 2) => &[(2, &[Mark::Bold])],
        (b'*' | b'_', 1) => &[(1, &[Mark::Italic])],
        (b'~', 2) => &[(2, &[Mark::Strike])],
        (b'=', 2) => &[(2, &[Mark::Highlight])],
        (b'+', 2) => &[(2, &[Mark::Underline])],
        _ => &[],
    }
}

/// What a backslash makes plain.
const MARKS: &[u8] = b"\\*_~=+`$";

pub(super) fn read(source: &str) -> RichText {
    let mut reader = Reader {
        source,
        out: RichText::new(),
        plain: String::new(),
        style: SpanStyle::default(),
    };
    reader.read(0, source.len());
    reader.flush();
    reader.out
}

struct Reader<'a> {
    source: &'a str,
    out: RichText,
    /// Text not yet written out, in `style`.
    plain: String,
    style: SpanStyle,
}

/// How many times the byte at `at` repeats from there, before `end`.
fn run(bytes: &[u8], at: usize, end: usize) -> usize {
    bytes[at..end]
        .iter()
        .take_while(|b| **b == bytes[at])
        .count()
}

impl Reader<'_> {
    fn flush(&mut self) {
        if !self.plain.is_empty() {
            let text = std::mem::take(&mut self.plain);
            self.out.pieces.push(Piece::Text(Span {
                text: text.into(),
                style: self.style,
            }));
        }
    }

    /// Read `from..to`. The marks that are on already are plain text in
    /// it, so this nests no deeper than there are kinds of mark.
    fn read(&mut self, from: usize, to: usize) {
        let bytes = self.source.as_bytes();
        // the marks known to have no end in what is left, by letter and
        // length: without this, many open marks would each look for one
        let mut unclosed: Vec<(u8, usize)> = Vec::with_capacity(Mark::COUNT);
        let mut at = from;
        while at < to {
            let letter = bytes[at];
            match letter {
                b'\\' if at + 1 < to && MARKS.contains(&bytes[at + 1]) => {
                    self.plain.push(bytes[at + 1] as char);
                    at += 2;
                }
                b'`' => at = self.code(at, to),
                b'$' if cfg!(feature = "math") => at = self.math(at, to),
                b'*' | b'_' | b'~' | b'=' | b'+' => {
                    let length = run(bytes, at, to);
                    match self.styled(at, length, to, &mut unclosed) {
                        Some(next) => at = next,
                        None => {
                            self.plain.push_str(&self.source[at..at + length]);
                            at += length;
                        }
                    }
                }
                _ => {
                    // on to the next byte that could mean something; all of
                    // those are ASCII, so this never splits a character
                    let rest = &bytes[at + 1..to];
                    let next = rest
                        .iter()
                        .position(|b| MARKS.contains(b))
                        .map_or(to, |n| at + 1 + n);
                    self.plain.push_str(&self.source[at..next]);
                    at = next;
                }
            }
        }
    }

    /// Text between a run of marks at `at` and its end: where to go on, or
    /// `None` if the run marks nothing.
    fn styled(
        &mut self,
        at: usize,
        length: usize,
        to: usize,
        unclosed: &mut Vec<(u8, usize)>,
    ) -> Option<usize> {
        let bytes = self.source.as_bytes();
        let letter = bytes[at];
        // a mark opens right before a word, and `_` not inside one
        let next = self.source[at + length..to].chars().next()?;
        if next.is_whitespace() || (letter == b'_' && self.word_before(at)) {
            return None;
        }
        // of the marks a run can be, the one that ends last is outermost:
        // `***a** b*` is italic around bold
        let mut best: Option<(usize, usize, &[Mark])> = None;
        for &(taken, kinds) in marks(letter, length) {
            if kinds.iter().any(|mark| mark.on(&self.style)) || unclosed.contains(&(letter, taken))
            {
                continue;
            }
            match self.end_of(letter, taken, at + taken, to) {
                Some(end) if best.is_none_or(|(_, last, _)| end > last) => {
                    best = Some((taken, end, kinds));
                }
                Some(_) => {}
                None => unclosed.push((letter, taken)),
            }
            if taken == 3 && best.is_some() {
                break;
            }
        }
        let (taken, end, kinds) = best?;
        self.flush();
        let outside = self.style;
        self.style = kinds.iter().fold(outside, |style, mark| mark.apply(style));
        self.read(at + taken, end);
        self.flush();
        self.style = outside;
        Some(end + taken)
    }

    fn word_before(&self, at: usize) -> bool {
        self.source[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
    }

    /// Where the text that starts at `from` under a mark of `length`
    /// letters ends: the start of the closing mark.
    fn end_of(&self, letter: u8, length: usize, from: usize, to: usize) -> Option<usize> {
        let bytes = self.source.as_bytes();
        let mut at = from;
        while at < to {
            let b = bytes[at];
            if b == b'\\' {
                at += 2;
            } else if b == b'`' {
                at = self.code_end(at, to).map_or(at + 1, |end| end + 1);
            } else if b == b'$' && cfg!(feature = "math") {
                let dollars = run(bytes, at, to).min(2);
                at = self
                    .math_end(at, dollars, to)
                    .map_or(at + dollars, |end| end + dollars);
            } else if b == letter {
                let found = run(bytes, at, to);
                let after_word = at > from
                    && !self.source[..at]
                        .chars()
                        .next_back()
                        .is_some_and(char::is_whitespace);
                let before_word = self.source[at + found..to]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphanumeric);
                // three close a mark of one or two that has the other in it
                let closes = found == length || (found == 3 && length < 3);
                if closes && after_word && !(letter == b'_' && before_word) {
                    return Some(at + found - length);
                }
                at += found;
            } else {
                at += 1;
            }
        }
        None
    }

    /// The backtick that closes the one at `at`.
    fn code_end(&self, at: usize, to: usize) -> Option<usize> {
        let inside = &self.source.as_bytes()[at + 1..to];
        let length = inside.iter().position(|b| *b == b'`')?;
        (length > 0).then_some(at + 1 + length)
    }

    fn code(&mut self, at: usize, to: usize) -> usize {
        let Some(end) = self.code_end(at, to) else {
            self.plain.push('`');
            return at + 1;
        };
        self.flush();
        self.out.pieces.push(Piece::Text(Span {
            text: self.source[at + 1..end].to_owned().into(),
            style: SpanStyle {
                code: true,
                ..self.style
            },
        }));
        end + 1
    }

    /// The dollar signs that close the `dollars` at `at`, by the rules
    /// Pandoc uses: no space just inside either, and no digit after a
    /// single one.
    fn math_end(&self, at: usize, dollars: usize, to: usize) -> Option<usize> {
        let bytes = self.source.as_bytes();
        let from = at + dollars;
        if dollars == 1 && bytes.get(from).is_none_or(u8::is_ascii_whitespace) {
            return None;
        }
        let mut end = from;
        while end < to {
            match bytes[end] {
                // `\$` is a dollar sign of the formula's own
                b'\\' => end += 2,
                b'$' if dollars == 2 => {
                    if bytes[end..to].starts_with(b"$$") {
                        return (end > from).then_some(end);
                    }
                    end += 1;
                }
                b'$' => {
                    let inside = end > from && !bytes[end - 1].is_ascii_whitespace();
                    let digit = bytes.get(end + 1).is_some_and(u8::is_ascii_digit);
                    return (inside && !digit).then_some(end);
                }
                _ => end += 1,
            }
        }
        None
    }

    #[cfg(feature = "math")]
    fn math(&mut self, at: usize, to: usize) -> usize {
        let dollars = run(self.source.as_bytes(), at, to).min(2);
        let Some(end) = self.math_end(at, dollars, to) else {
            self.plain.push_str(&self.source[at..at + dollars]);
            return at + dollars;
        };
        self.flush();
        self.out.pieces.push(Piece::Math {
            source: self.source[at + dollars..end].trim().to_owned().into(),
            display: dollars == 2,
        });
        end + dollars
    }

    /// Without the `math` feature a dollar sign is only that.
    #[cfg(not(feature = "math"))]
    fn math(&mut self, at: usize, _: usize) -> usize {
        self.plain.push('$');
        at + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pieces written out: `b(..)` for bold and so on.
    fn shown(source: &str) -> String {
        read(source)
            .pieces
            .iter()
            .map(|piece| match piece {
                Piece::Text(span) => {
                    let s = span.style;
                    let marks: String = [
                        (s.bold, 'b'),
                        (s.italic, 'i'),
                        (s.strike, 's'),
                        (s.highlight == Highlight::Marker, 'h'),
                        (s.underline, 'u'),
                        (s.code, 'c'),
                    ]
                    .into_iter()
                    .filter_map(|(on, letter)| on.then_some(letter))
                    .collect();
                    if marks.is_empty() {
                        span.text.to_string()
                    } else {
                        format!("{marks}({})", span.text)
                    }
                }
                #[cfg(feature = "math")]
                Piece::Math { source, display } => {
                    format!("{}({source})", if *display { "D" } else { "m" })
                }
            })
            .collect()
    }

    #[test]
    fn each_mark_gives_its_style() {
        assert_eq!(shown("a **b** c"), "a b(b) c");
        assert_eq!(shown("a __b__ c"), "a b(b) c");
        assert_eq!(shown("a *b* c"), "a i(b) c");
        assert_eq!(shown("a _b_ c"), "a i(b) c");
        assert_eq!(shown("a ***b*** c"), "a bi(b) c");
        assert_eq!(shown("a ~~b~~ c"), "a s(b) c");
        assert_eq!(shown("a ==b== c"), "a h(b) c");
        assert_eq!(shown("a ++b++ c"), "a u(b) c");
        assert_eq!(shown("a `b` c"), "a c(b) c");
        assert_eq!(shown("**two words**"), "b(two words)");
        assert_eq!(shown("größer **Straße** ü"), "größer b(Straße) ü");
    }

    #[test]
    fn marks_nest() {
        assert_eq!(shown("**a *b* c**"), "b(a )bi(b)b( c)");
        assert_eq!(shown("*a **b** c*"), "i(a )bi(b)i( c)");
        assert_eq!(shown("*a **b***"), "i(a )bi(b)");
        assert_eq!(shown("**a *b***"), "b(a )bi(b)");
        assert_eq!(shown("***a** b*"), "bi(a)i( b)");
        assert_eq!(shown("***a* b**"), "bi(a)b( b)");
        assert_eq!(shown("==a ~~b~~ **c**=="), "h(a )sh(b)h( )bh(c)");
        assert_eq!(shown("**see `x*y`**"), "b(see )bc(x*y)");
        // a mark that is on already is text
        assert_eq!(shown("**a __b__ c**"), "b(a __b__ c)");
    }

    #[test]
    fn what_is_not_markup_is_text() {
        for plain in [
            "",
            "2 * 3 * 4",
            "a == b == c",
            "C++ and C++ again",
            "snake_case_name and __init",
            "**never closed",
            "*",
            "****",
            "a ** b",
            "` lone",
            "``",
            "~one~ tilde",
            "=====",
            "trailing \\",
            "a \\n b",
        ] {
            assert_eq!(shown(plain), plain);
        }
    }

    #[test]
    fn a_backslash_makes_a_mark_plain() {
        assert_eq!(shown(r"\*a\* \`b\` \$c\$ \\"), r"*a* `b` $c$ \");
        assert_eq!(shown(r"**a\** b**"), r"b(a** b)");
    }

    #[test]
    fn nothing_in_code_is_markup() {
        assert_eq!(shown("`a **b** $c$`"), "c(a **b** $c$)");
        assert_eq!(shown("*a `*` b*"), "i(a )ic(*)i( b)");
    }

    #[cfg(feature = "math")]
    #[test]
    fn dollar_signs_hold_math() {
        assert_eq!(shown("so $x^2$, then"), "so m(x^2), then");
        assert_eq!(shown("$$\\sum x$$"), "D(\\sum x)");
        assert_eq!(shown("$$ x $$"), "D(x)");
        assert_eq!(shown("**if $a*b*c$ holds**"), "b(if )m(a*b*c)b( holds)");
        assert_eq!(shown(r"$\$5$"), r"m(\$5)");
        // money is not math
        for plain in ["$5 or $10", "$5,$10", "costs $5", "$ x $", "$$", "$$$$"] {
            assert_eq!(shown(plain), plain);
        }
    }

    #[cfg(not(feature = "math"))]
    #[test]
    fn dollar_signs_are_text_without_the_feature() {
        assert_eq!(shown("so $x^2$, **then**"), "so $x^2$, b(then)");
    }

    #[test]
    fn many_open_marks_are_read_in_one_pass() {
        // each of these would look through all the rest for its end
        for mark in ["*a ", "**a ", "~~a ", "`a", "$a ", "_a "] {
            let source = mark.repeat(20_000);
            let start = std::time::Instant::now();
            assert!(!read(&source).is_empty());
            let took = start.elapsed();
            assert!(took.as_secs() < 5, "{mark:?} took {took:?}");
        }
    }
}
