//! Which commands a typed text suggests, and in what order. No gpui here:
//! texts in, ranked matches out.
//!
//! The text is split at its spaces and every word of it has to match
//! something of a command: its name, one of its keywords, or (from three
//! letters on) the start of a word of its description, in that order of
//! worth. In a name or a
//! keyword a typed word may be:
//!
//! - letters in order, where each new stretch starts a word and later
//!   letters stay in it: "cal" and "colay" find "Collapse all layers", and
//!   "clps" finds "collapse"
//! - a piece from the middle of a word: "lapse"
//!
//! Only when no command matches that way does a second pass forgive one
//! slip in a word of four letters or more: "collpase", "jion".

use std::ops::Range;

/// What of a command is searched.
pub(super) struct Searched<'a> {
    pub name: &'a str,
    pub keywords: Vec<&'a str>,
    pub description: &'a str,
    /// Added to the score: how recently the command ran, say.
    pub boost: f32,
}

/// A command that matches the text.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Match {
    /// Its place in the list that was searched.
    pub index: usize,
    pub score: f32,
    /// The bytes of its name that matched, in order and apart.
    pub marks: Vec<Range<usize>>,
}

/// What each part of a command counts for.
const KEYWORD: f32 = 0.75;
const DESCRIPTION: f32 = 0.35;
/// A word with a slip in it, against the same word spelled right.
const SLIP: f32 = 0.5;
/// The shortest typed word a slip is forgiven in.
const SLIP_LETTERS: usize = 4;
/// The shortest typed word that is looked for in a description.
const PROSE_LETTERS: usize = 3;
/// What the whole text at the start of the name adds.
const PREFIX: f32 = 0.4;
/// How much of the score a short name can gain over a long one.
const COVER: f32 = 0.15;

/// The commands that match `text`, best first; equal ones keep their
/// order. A text of nothing but spaces matches nothing.
pub(super) fn rank(text: &str, commands: &[Searched]) -> Vec<Match> {
    let typed: Vec<Vec<char>> = text.split_whitespace().map(fold).collect();
    if typed.is_empty() {
        return Vec::new();
    }
    let pass = |slips: bool| -> Vec<Match> {
        let mut found: Vec<Match> = commands
            .iter()
            .enumerate()
            .filter_map(|(index, command)| {
                let (score, marks) = score(&typed, command, slips)?;
                Some(Match {
                    index,
                    score: score + command.boost,
                    marks,
                })
            })
            .collect();
        // a stable sort: equal scores keep the app's order
        found.sort_by(|a, b| b.score.total_cmp(&a.score));
        found
    };
    let found = pass(false);
    if found.is_empty() {
        pass(true)
    } else {
        found
    }
}

/// A text's letters in lower case, one for each `char` of it, so a place
/// in the result is the same place in the text.
fn fold(text: &str) -> Vec<char> {
    text.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

/// The words of a text, as ranges of its `char`s: stretches of letters and
/// digits, split where a capital follows a small letter.
fn words(text: &str) -> Vec<Range<usize>> {
    let mut words = Vec::new();
    let mut start = None;
    let mut small = false;
    for (i, c) in text.chars().enumerate() {
        if !c.is_alphanumeric() {
            words.extend(start.take().map(|s| s..i));
        } else if start.is_none() {
            start = Some(i);
        } else if small && c.is_uppercase() {
            words.extend(start.replace(i).map(|s| s..i));
        }
        small = c.is_lowercase();
    }
    words.extend(start.map(|s| s..text.chars().count()));
    words
}

/// How well the typed words match a command, and the bytes of its name
/// they matched. `None` when one of them matches nothing.
fn score(typed: &[Vec<char>], command: &Searched, slips: bool) -> Option<(f32, Vec<Range<usize>>)> {
    let name = Text::new(command.name);
    let keywords: Vec<Text> = command.keywords.iter().map(|k| Text::new(k)).collect();
    let description = Text::new(command.description);
    let mut total = 0.0;
    let mut letters: Vec<usize> = Vec::new();
    for word in typed {
        let in_name = name.find(word, slips);
        let elsewhere = keywords
            .iter()
            .filter_map(|k| Some(k.find(word, slips)?.0 * KEYWORD))
            .chain(description.starts_word(word).then_some(DESCRIPTION))
            .fold(None, |best: Option<f32>, s| {
                Some(best.map_or(s, |b| b.max(s)))
            });
        total += match (in_name, elsewhere) {
            (Some((score, at)), other) if other.is_none_or(|o| score >= o) => {
                letters.extend(at);
                score
            }
            (_, Some(score)) => score,
            _ => return None,
        };
    }
    let mut total = total / typed.len() as f32;
    let whole = typed.join(&' ');
    if name.letters.starts_with(&whole) {
        total += PREFIX;
    }
    let cover = whole.len() as f32 / name.letters.len().max(1) as f32;
    total += COVER * cover.min(1.0);
    Some((total, byte_ranges(command.name, letters)))
}

/// A text ready to be searched.
struct Text {
    letters: Vec<char>,
    words: Vec<Range<usize>>,
}

impl Text {
    fn new(text: &str) -> Text {
        Text {
            letters: fold(text),
            words: words(text),
        }
    }

    /// The best way `typed` matches: its score, 0 to 1, and the letters it
    /// used.
    fn find(&self, typed: &[char], slips: bool) -> Option<(f32, Vec<usize>)> {
        self.in_order(typed)
            .or_else(|| self.inside(typed))
            .or_else(|| slips.then(|| self.with_a_slip(typed)).flatten())
    }

    /// Whether a word of the text starts with `typed`, for prose: one or
    /// two letters start a word of nearly any sentence, so it takes three.
    fn starts_word(&self, typed: &[char]) -> bool {
        typed.len() >= PROSE_LETTERS
            && self
                .words
                .iter()
                .any(|word| self.letters[word.start..].starts_with(typed))
    }

    /// `typed` as letters in order, each at the start of a word or later in
    /// the word of the letter before it. Of the ways to do that, the one
    /// with the most word starts and unbroken stretches.
    fn in_order(&self, typed: &[char]) -> Option<(f32, Vec<usize>)> {
        // an unbroken stretch is worth the most, so "co" is "Copy object"'s
        // first two letters and not its initials
        const NEXT: f32 = 1.0;
        const START: f32 = 0.95;
        const LATER: f32 = 0.35;
        /// Per word passed over between two that match.
        const SKIPPED: f32 = 0.05;

        if typed.is_empty() || typed.len() > self.letters.len() {
            return None;
        }
        // the word each letter is in, if any
        let mut word_of = vec![None; self.letters.len()];
        for (w, word) in self.words.iter().enumerate() {
            word_of[word.clone()].fill(Some(w));
        }
        let starts = |at: usize| word_of[at].is_some_and(|w| self.words[w].start == at);

        // for each typed letter, the best score with it at each letter of
        // the text, and where the typed letter before it was
        type Cell = Option<(f32, usize)>;
        let mut table: Vec<Vec<Cell>> = Vec::with_capacity(typed.len());
        for (t, &letter) in typed.iter().enumerate() {
            let mut row: Vec<Cell> = vec![None; self.letters.len()];
            for (at, &c) in self.letters.iter().enumerate() {
                let Some(word) = word_of[at].filter(|_| c == letter) else {
                    continue;
                };
                if t == 0 {
                    // the first word counts a little more than a later one
                    row[at] = starts(at).then(|| (NEXT - SKIPPED * word.min(4) as f32, at));
                    continue;
                }
                for before in 0..at {
                    let Some((score, _)) = table[t - 1][before] else {
                        continue;
                    };
                    let from = word_of[before].unwrap_or(word);
                    let step = if before + 1 == at {
                        NEXT
                    } else if starts(at) {
                        START - SKIPPED * (word - from).saturating_sub(1).min(4) as f32
                    } else if from == word {
                        LATER
                    } else {
                        continue;
                    };
                    if row[at].is_none_or(|(best, _)| score + step > best) {
                        row[at] = Some((score + step, before));
                    }
                }
            }
            table.push(row);
        }
        let (mut at, score) = table[typed.len() - 1]
            .iter()
            .enumerate()
            .filter_map(|(at, cell)| Some((at, cell.as_ref()?.0)))
            // of equal ones the first
            .reduce(|best, next| if next.1 > best.1 { next } else { best })?;
        let mut used = vec![at; typed.len()];
        for t in (0..typed.len()).rev() {
            used[t] = at;
            at = table[t][at]?.1;
        }
        Some((score / typed.len() as f32, used))
    }

    /// `typed` as an unbroken piece of the text, of two letters or more.
    fn inside(&self, typed: &[char]) -> Option<(f32, Vec<usize>)> {
        const INSIDE: f32 = 0.4;
        if typed.len() < 2 {
            return None;
        }
        let at = self
            .letters
            .windows(typed.len())
            .position(|piece| piece == typed)?;
        Some((INSIDE, (at..at + typed.len()).collect()))
    }

    /// `typed` as the start of a word but for one letter wrong, missing,
    /// extra or swapped with the next.
    fn with_a_slip(&self, typed: &[char]) -> Option<(f32, Vec<usize>)> {
        if typed.len() < SLIP_LETTERS {
            return None;
        }
        self.words.iter().find_map(|word| {
            // the same length first: it is what the user meant most often
            [typed.len(), typed.len() + 1, typed.len() - 1]
                .into_iter()
                .filter(|&n| n <= word.len())
                .find(|&n| one_slip(typed, &self.letters[word.start..word.start + n]))
                .map(|n| (SLIP, (word.start..word.start + n).collect()))
        })
    }
}

/// Whether `a` becomes `b` by changing, adding or dropping one letter or by
/// swapping two neighbors.
fn one_slip(a: &[char], b: &[char]) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let same = short.iter().zip(long).take_while(|(x, y)| x == y).count();
    match long.len() - short.len() {
        0 if same == short.len() => true,
        0 => {
            let (x, y) = (&short[same..], &long[same..]);
            x[1..] == y[1..] || (x.len() >= 2 && x[0] == y[1] && x[1] == y[0] && x[2..] == y[2..])
        }
        1 => short[same..] == long[same + 1..],
        _ => false,
    }
}

/// The bytes of `text` that the `char`s at `places` take, neighbors joined.
fn byte_ranges(text: &str, mut places: Vec<usize>) -> Vec<Range<usize>> {
    places.sort_unstable();
    places.dedup();
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut places = places.into_iter().peekable();
    for (i, (byte, c)) in text.char_indices().enumerate() {
        if places.next_if_eq(&i).is_none() {
            continue;
        }
        let end = byte + c.len_utf8();
        match ranges.last_mut() {
            Some(last) if last.end == byte => last.end = end,
            _ => ranges.push(byte..end),
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 8] = [
        "Collapse all layers",
        "Expand all layers",
        "Join bodies",
        "Subtract bodies",
        "Toggle grid",
        "Zoom to selection",
        "Export as STEP",
        "Recalculate normals",
    ];

    fn plain(name: &str) -> Searched<'_> {
        Searched {
            name,
            keywords: Vec::new(),
            description: "",
            boost: 0.0,
        }
    }

    fn found(text: &str) -> Vec<&'static str> {
        let commands: Vec<Searched> = NAMES.iter().map(|n| plain(n)).collect();
        rank(text, &commands)
            .into_iter()
            .map(|m| NAMES[m.index])
            .collect()
    }

    /// The part of `name` that `text` marks.
    fn marked(text: &str, name: &str) -> Vec<String> {
        rank(text, &[plain(name)])
            .remove(0)
            .marks
            .into_iter()
            .map(|r| name[r].to_string())
            .collect()
    }

    #[test]
    fn the_start_of_a_name_or_of_its_words_finds_it() {
        assert_eq!(found("coll"), ["Collapse all layers"]);
        assert_eq!(found("COLL"), ["Collapse all layers"]);
        assert_eq!(found("bod"), ["Join bodies", "Subtract bodies"]);
        // of two that match alike, the shorter name first
        assert_eq!(found("lay"), ["Expand all layers", "Collapse all layers"]);
    }

    #[test]
    fn initials_and_words_run_together_find_a_name() {
        assert_eq!(found("cal")[0], "Collapse all layers");
        assert_eq!(found("joinbod"), ["Join bodies"]);
        assert_eq!(found("zts"), ["Zoom to selection"]);
        assert_eq!(found("clps"), ["Collapse all layers"]);
    }

    #[test]
    fn every_typed_word_has_to_match_in_any_order() {
        assert_eq!(found("layers coll"), ["Collapse all layers"]);
        assert_eq!(found("join layers"), Vec::<&str>::new());
        assert_eq!(found("  grid  "), ["Toggle grid"]);
        assert_eq!(found("   "), Vec::<&str>::new());
        assert_eq!(found(""), Vec::<&str>::new());
    }

    #[test]
    fn letters_strewn_over_words_are_no_match() {
        assert_eq!(found("tgi"), ["Toggle grid"]);
        // both letters of "rrs" are in "Recalculate normals" in order, but
        // the second r is in the middle of a word not begun
        assert_eq!(found("rrs"), Vec::<&str>::new());
    }

    #[test]
    fn a_piece_from_the_middle_comes_after_a_start() {
        let commands = [plain("Reset layout"), plain("Set origin")];
        let order: Vec<usize> = rank("set", &commands).iter().map(|m| m.index).collect();
        assert_eq!(order, [1, 0]);
        // one letter from the middle of a word says nothing
        assert!(rank("e", &[plain("Reset")]).is_empty());
    }

    #[test]
    fn one_slip_is_forgiven_when_nothing_matches_as_typed() {
        for typed in ["colapse", "collpase", "colllapse", "cokkapse", "collapze"] {
            let hit = found(typed);
            if typed == "cokkapse" {
                assert!(hit.is_empty(), "two slips are too many");
            } else {
                assert_eq!(hit, ["Collapse all layers"], "{typed}");
            }
        }
        assert_eq!(found("jion bodies"), ["Join bodies"]);
        assert_eq!(found("gird"), ["Toggle grid"]);
        // three letters are too few to guess from
        assert_eq!(found("gir"), Vec::<&str>::new());
        // what matches as typed keeps the near misses out
        let commands = [plain("Join bodies"), plain("Coin press")];
        assert_eq!(rank("join", &commands).len(), 1);
    }

    #[test]
    fn keywords_and_descriptions_find_a_command_after_its_name() {
        let commands = [
            Searched {
                description: "Merge the layers into one.",
                ..plain("Flatten image")
            },
            Searched {
                keywords: vec!["merge", "union"],
                ..plain("Join bodies")
            },
            plain("Merge down"),
        ];
        let hits = rank("merge", &commands);
        let order: Vec<usize> = hits.iter().map(|m| m.index).collect();
        assert_eq!(order, [2, 1, 0]);
        assert!(hits[1].marks.is_empty(), "a keyword is not in the name");
        // a description is prose: only the start of a word in it counts
        assert!(rank("ayers", &commands).is_empty());
        // and two letters are in nearly all of them
        assert!(rank("th", &commands).is_empty());
        assert_eq!(rank("lay", &commands).len(), 1);
    }

    #[test]
    fn a_boost_settles_what_is_close() {
        let boosted = Searched {
            boost: 0.1,
            ..plain("Expand all layers")
        };
        let hits = rank("layers", &[plain("Collapse all layers"), boosted]);
        assert_eq!(hits[0].index, 1);
    }

    #[test]
    fn the_shorter_name_wins_and_equal_ones_keep_their_order() {
        let commands = [plain("Save as template"), plain("Save"), plain("Save all")];
        let order: Vec<usize> = rank("save", &commands).iter().map(|m| m.index).collect();
        assert_eq!(order, [1, 2, 0]);
        let twins = [plain("Open file"), plain("Open file")];
        let order: Vec<usize> = rank("open", &twins).iter().map(|m| m.index).collect();
        assert_eq!(order, [0, 1]);
    }

    #[test]
    fn the_marks_are_the_letters_that_matched() {
        assert_eq!(marked("coll", "Collapse all layers"), ["Coll"]);
        assert_eq!(marked("cal", "Collapse all layers"), ["C", "al"]);
        assert_eq!(marked("lay coll", "Collapse all layers"), ["Coll", "lay"]);
        assert_eq!(marked("lapse", "Collapse all layers"), ["lapse"]);
        assert_eq!(marked("co", "Copy object"), ["Co"]);
        // bytes, not letters: "É" is two
        assert_eq!(marked("éta", "Régler l'État"), ["Éta"]);
    }

    #[test]
    fn words_split_at_marks_and_capitals() {
        let split = |text: &str| -> Vec<String> {
            let letters: Vec<char> = text.chars().collect();
            words(text)
                .into_iter()
                .map(|r| letters[r].iter().collect())
                .collect()
        };
        assert_eq!(split("Zoom to-fit (all)"), ["Zoom", "to", "fit", "all"]);
        assert_eq!(split("RunLoop STEP 3D"), ["Run", "Loop", "STEP", "3D"]);
        assert_eq!(split("--"), Vec::<String>::new());
    }
}
