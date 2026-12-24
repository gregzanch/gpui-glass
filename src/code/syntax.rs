//! Reads code with syntect and the grammars of `bat`.
//!
//! A grammar names what it finds with TextMate scopes, the most general
//! part first (`keyword.control.rust`). Those are sorted into the crate's
//! few [`Token`]s here, so that colors follow the crate's theme and not a
//! theme file.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};
use syntect::util::LinesWithEndings;

use super::Token;

/// Unpacking the grammars takes some milliseconds: once, when the first
/// code is read.
static GRAMMARS: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

/// What a grammar puts around the name of a value.
static KEY: LazyLock<Scope> = LazyLock::new(|| Scope::new("meta.mapping.key").unwrap_or_default());

/// A longer line is left plain. It is data or minified, and the grammars'
/// expressions can take very long over one.
const MAX_LINE: usize = 4096;

/// Names people use that are neither a grammar's name nor an extension
/// it lists.
const ALIASES: [(&str, &str); 14] = [
    ("c#", "cs"),
    ("csharp", "cs"),
    ("cplusplus", "cpp"),
    ("docker", "dockerfile"),
    ("golang", "go"),
    ("jsonc", "json"),
    // the grammar for TypeScript's reads JavaScript's too
    ("jsx", "tsx"),
    ("make", "makefile"),
    ("node", "js"),
    ("objc", "m"),
    ("python3", "py"),
    ("rustlang", "rs"),
    ("shell", "sh"),
    ("zsh", "sh"),
];

fn grammar(language: &str) -> Option<&'static SyntaxReference> {
    let language = language.trim().to_lowercase();
    let alias = ALIASES
        .iter()
        .find_map(|(name, known)| (*name == language).then_some(*known));
    if language.is_empty() {
        return None;
    }
    GRAMMARS
        .find_syntax_by_token(&language)
        .or_else(|| GRAMMARS.find_syntax_by_token(alias?))
        .filter(|grammar| grammar.name != "Plain Text")
}

pub(super) fn is_known(language: &str) -> bool {
    grammar(language).is_some()
}

pub(super) fn languages() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = GRAMMARS
        .syntaxes()
        .iter()
        .filter(|grammar| !grammar.hidden && grammar.name != "Plain Text")
        .map(|grammar| grammar.name.as_str())
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    names
}

pub(super) fn highlight(code: &str, language: &str) -> Vec<(Range<usize>, Token)> {
    let Some(grammar) = grammar(language) else {
        return Vec::new();
    };
    let mut state = ParseState::new(grammar);
    let mut scopes = ScopeStack::new();
    // a scope's name is spelled out from a table; each is looked at once
    let mut known: HashMap<Scope, Meaning> = HashMap::new();
    let mut tokens: Vec<(Range<usize>, Token)> = Vec::new();
    let mut add = |range: Range<usize>, scopes: &ScopeStack| {
        if range.is_empty() {
            return;
        }
        // the innermost scope that means something: an escape inside a
        // string is an escape
        let meaning = scopes
            .scopes
            .iter()
            .rev()
            .map(|scope| *known.entry(*scope).or_insert_with(|| meaning(*scope)))
            .find(|meaning| *meaning != Outer);
        let token = match meaning {
            // the names in a map are strings in some languages
            Some(Is(Token::String)) if scopes.scopes.iter().any(|s| KEY.is_prefix_of(*s)) => {
                Token::Property
            }
            // `in`, `and`, `not`: operators to a grammar, words to a reader
            Some(Is(Token::Operator)) if code[range.clone()].contains(char::is_alphabetic) => {
                Token::Keyword
            }
            Some(Is(token)) => token,
            Some(Storage) => type_or_keyword(&code[range.clone()]),
            Some(Plain | Outer) | None => return,
        };
        match tokens.last_mut() {
            Some((last, kind)) if last.end == range.start && *kind == token => {
                last.end = range.end;
            }
            _ => tokens.push((range, token)),
        }
    };
    let mut start = 0;
    for line in LinesWithEndings::from(code) {
        if line.len() <= MAX_LINE {
            // a line the grammar fails on stays plain, and the next goes on
            // from where the one before it left off
            if let Ok(steps) = state.parse_line(line, &GRAMMARS) {
                let mut at = 0;
                for (to, step) in steps {
                    add(start + at..start + to, &scopes);
                    // only fails on a grammar that pops what it never pushed
                    let _ = scopes.apply(&step);
                    at = to;
                }
                add(start + at..start + line.len(), &scopes);
            }
        }
        start += line.len();
    }
    // line ends have no color, and trailing ones no meaning
    tokens.retain(|(range, _)| !code[range.clone()].trim().is_empty());
    tokens
}

/// What a scope says about the text in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meaning {
    Is(Token),
    /// A type, or a word that declares something: the grammars call `u32`
    /// and `let` alike a storage type.
    Storage,
    /// Plain text, whatever it is inside of: code within a string.
    Plain,
    /// Nothing by itself; the scope around it decides.
    Outer,
}
use Meaning::{Is, Outer, Plain, Storage};

/// The meaning of a scope by its first words; the first line that fits
/// counts, so the particular come before the general.
const MEANINGS: [(&str, Meaning); 61] = [
    // delimiters belong to what they delimit
    ("punctuation.definition.comment", Outer),
    ("punctuation.definition.string", Outer),
    ("punctuation.definition.heading", Outer),
    ("punctuation.definition.inserted", Outer),
    ("punctuation.definition.deleted", Outer),
    ("punctuation.definition.annotation", Outer),
    ("punctuation.definition.attribute", Outer),
    ("punctuation.definition.variable", Outer),
    ("punctuation.definition.backslash", Outer),
    ("punctuation.separator.decimal", Is(Token::Number)),
    ("punctuation", Is(Token::Punctuation)),
    ("comment", Is(Token::Comment)),
    ("constant.character.escape", Is(Token::Escape)),
    ("constant.other.placeholder", Is(Token::Escape)),
    ("string.regexp", Is(Token::Escape)),
    ("string.unquoted", Outer),
    ("meta.mapping.key", Is(Token::Property)),
    ("string", Is(Token::String)),
    ("constant.numeric", Is(Token::Number)),
    ("constant", Is(Token::Constant)),
    ("support.constant", Is(Token::Constant)),
    ("entity.name.constant", Is(Token::Constant)),
    ("keyword.operator", Is(Token::Operator)),
    ("keyword.other.unit", Is(Token::Number)),
    ("keyword", Is(Token::Keyword)),
    ("storage.type.numeric", Is(Token::Number)),
    ("storage.type.string", Is(Token::String)),
    ("storage.type", Storage),
    ("storage", Is(Token::Keyword)),
    ("entity.name.function.decorator", Is(Token::Attribute)),
    ("entity.name.function", Is(Token::Function)),
    ("support.function", Is(Token::Function)),
    ("support.macro", Is(Token::Function)),
    ("variable.function", Is(Token::Function)),
    ("variable.annotation", Is(Token::Attribute)),
    // the keys of these two are filed as tags
    ("entity.name.tag.toml", Is(Token::Property)),
    ("entity.name.tag.yaml", Is(Token::Property)),
    ("entity.name.tag", Is(Token::Tag)),
    ("entity.name.label", Is(Token::Attribute)),
    ("entity.name.section", Is(Token::Heading)),
    ("markup.heading", Is(Token::Heading)),
    ("entity.name", Is(Token::Type)),
    ("entity.other.attribute-name", Is(Token::Attribute)),
    ("entity.other.inherited-class", Is(Token::Type)),
    ("support.type.property-name", Is(Token::Property)),
    ("support.type", Is(Token::Type)),
    ("support.class", Is(Token::Type)),
    ("variable.language", Is(Token::Keyword)),
    ("variable.other.member", Is(Token::Property)),
    ("variable.other.property", Is(Token::Property)),
    ("variable.other.constant", Is(Token::Constant)),
    ("variable", Plain),
    ("meta.interpolation", Plain),
    ("meta.template.expression", Plain),
    ("meta.annotation", Is(Token::Attribute)),
    ("meta.attribute", Is(Token::Attribute)),
    ("meta.preprocessor", Is(Token::Attribute)),
    ("markup.inserted", Is(Token::Inserted)),
    ("markup.deleted", Is(Token::Deleted)),
    ("markup.raw", Is(Token::String)),
    ("markup.underline.link", Is(Token::String)),
];

/// Words that declare something: keywords, though grammars file them with
/// the types.
const DECLARES: [&str; 41] = [
    "as",
    "async",
    "auto",
    "class",
    "const",
    "def",
    "defmodule",
    "do",
    "enum",
    "extends",
    "extern",
    "fn",
    "fun",
    "func",
    "function",
    "global",
    "impl",
    "implements",
    "import",
    "interface",
    "lambda",
    "let",
    "local",
    "mod",
    "module",
    "mut",
    "namespace",
    "newtype",
    "object",
    "package",
    "record",
    "static",
    "struct",
    "sub",
    "template",
    "trait",
    "type",
    "typedef",
    "typename",
    "union",
    "var",
];

fn type_or_keyword(word: &str) -> Token {
    let word = word.trim();
    if DECLARES.binary_search(&word).is_ok() || word.ends_with('!') {
        Token::Keyword
    } else if word.contains(|c: char| c.is_alphanumeric()) {
        Token::Type
    } else {
        // `=>`, `->` and the like
        Token::Operator
    }
}

fn meaning(scope: Scope) -> Meaning {
    let name = scope.build_string();
    MEANINGS
        .iter()
        .find(|(start, _)| {
            name.strip_prefix(start)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
        .map_or(Outer, |(_, meaning)| *meaning)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn has(language: &str, code: &str, expected: &[(&str, Token)]) {
        let tokens = highlight(code, language);
        for (text, token) in expected {
            assert!(
                tokens
                    .iter()
                    .any(|(range, kind)| kind == token && &code[range.clone()] == *text),
                "{language}: no {token:?} {text:?} in {:?}",
                tokens
                    .iter()
                    .map(|(range, kind)| (&code[range.clone()], kind))
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn common_languages_are_known_by_the_names_people_use() {
        for name in [
            "rust",
            "rs",
            "Rust",
            "python",
            "py",
            "python3",
            "c",
            "h",
            "cpp",
            "C++",
            "c#",
            "csharp",
            "cs",
            "java",
            "kotlin",
            "kt",
            "swift",
            "go",
            "golang",
            "zig",
            "javascript",
            "js",
            "jsx",
            "typescript",
            "ts",
            "tsx",
            "html",
            "css",
            "scss",
            "json",
            "jsonc",
            "toml",
            "yaml",
            "yml",
            "xml",
            "sql",
            "bash",
            "sh",
            "shell",
            "zsh",
            "fish",
            "dockerfile",
            "docker",
            "make",
            "makefile",
            "cmake",
            "lua",
            "ruby",
            "rb",
            "php",
            "perl",
            "r",
            "julia",
            "matlab",
            "haskell",
            "hs",
            "ocaml",
            "scala",
            "elixir",
            "erlang",
            "clojure",
            "latex",
            "tex",
            "markdown",
            "md",
            "diff",
            "patch",
            "glsl",
            "nix",
            "graphql",
            "proto",
            "ini",
            " Rust ",
        ] {
            assert!(is_known(name), "{name:?} is not known");
        }
        for name in ["", " ", "text", "plain text", "txt", "no-such-language"] {
            assert!(!is_known(name), "{name:?} is known");
            assert!(highlight("let x = 1;", name).is_empty());
        }
        let names = languages();
        assert!(names.len() > 150, "{}", names.len());
        assert!(names.contains(&"Rust") && names.contains(&"Python"));
    }

    #[test]
    fn tokens_are_what_a_reader_would_call_them() {
        has(
            "rust",
            "// note\nfn main() -> u32 { let s = \"a\\n\"; 42 }\n",
            &[
                ("// note\n", Token::Comment),
                ("fn", Token::Keyword),
                ("main", Token::Function),
                ("u32", Token::Type),
                ("let", Token::Keyword),
                ("\\n", Token::Escape),
                ("42", Token::Number),
            ],
        );
        has(
            "python",
            "@cache\ndef f(x):\n    return x + 1.5 if not x else None  # why\n",
            &[
                ("def", Token::Keyword),
                ("f", Token::Function),
                ("return", Token::Keyword),
                ("not", Token::Keyword),
                ("1.5", Token::Number),
                ("None", Token::Constant),
                ("# why\n", Token::Comment),
            ],
        );
        has(
            "typescript",
            "const n: number = 3; class A {} `is ${n.id}`\n",
            &[
                ("`is ", Token::String),
                ("const", Token::Keyword),
                ("3", Token::Number),
                ("class", Token::Keyword),
                ("A", Token::Type),
            ],
        );
        has(
            "c++",
            "#include <vector>\nint main() { return 0; }\n",
            &[
                ("int", Token::Type),
                ("main", Token::Function),
                ("return", Token::Keyword),
                ("0", Token::Number),
            ],
        );
        has(
            "json",
            "{\"a\": [1, true]}",
            &[
                ("\"a\"", Token::Property),
                ("1", Token::Number),
                ("true", Token::Constant),
            ],
        );
        has(
            "html",
            "<p class=\"x\">hi</p>",
            &[("p", Token::Tag), ("class", Token::Attribute)],
        );
        has(
            "diff",
            "-old\n+new\n",
            &[("-old\n", Token::Deleted), ("+new\n", Token::Inserted)],
        );
    }

    #[test]
    fn tokens_are_in_order_and_on_character_boundaries() {
        let code = "// größe → 温度\nlet s = \"é\"; /* 🦀 */ s\n".repeat(20);
        let tokens = highlight(&code, "rust");
        let mut end = 0;
        for (range, _) in &tokens {
            assert!(range.start >= end && range.start < range.end, "{range:?}");
            assert!(code.get(range.clone()).is_some(), "{range:?}");
            end = range.end;
        }
        assert!(end <= code.len());
    }

    #[test]
    fn a_line_that_goes_on_forever_is_left_plain() {
        let long = format!("let a = [{}];\nlet b = 1;\n", "1,".repeat(MAX_LINE));
        let tokens = highlight(&long, "rust");
        let second = long.find("let b").unwrap();
        assert!(tokens.iter().all(|(range, _)| range.start >= second));
        assert!(tokens.contains(&(second..second + 3, Token::Keyword)));
    }

    #[test]
    fn words_that_declare_are_sorted_to_be_found() {
        assert!(DECLARES.is_sorted());
        assert_eq!(type_or_keyword("let"), Token::Keyword);
        assert_eq!(type_or_keyword("u32"), Token::Type);
        assert_eq!(type_or_keyword("=>"), Token::Operator);
    }

    #[test]
    fn a_meaning_is_not_hidden_by_one_before_it() {
        for (i, (start, _)) in MEANINGS.iter().enumerate() {
            for (before, _) in &MEANINGS[..i] {
                let hidden = start
                    .strip_prefix(before)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
                assert!(!hidden, "{start} comes after {before}");
            }
        }
    }
}
