//! Reading an expression into a tree.

use std::ops::Range;

use super::functions::FUNCTIONS;
use super::quantity::scan_unit;
use super::{ErrorKind, ExprError, Quantity, MOST_BYTES};
use crate::units::{split_number, Unit};

/// How deep parentheses, calls, signs and powers may nest.
const MOST_DEPTH: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Op {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Power,
}

#[derive(Clone, Debug)]
pub(super) enum Node {
    Number {
        value: Quantity,
    },
    Name {
        name: String,
        at: Range<usize>,
    },
    Negative {
        of: Box<Node>,
    },
    Binary {
        op: Op,
        left: Box<Node>,
        right: Box<Node>,
        at: Range<usize>,
    },
    /// `at` ends just after the closing parenthesis.
    Call {
        name: String,
        args: Vec<Node>,
        at: Range<usize>,
    },
}

impl Node {
    /// Call `f` with every node, a parent before what it holds.
    pub(super) fn visit<'a>(&'a self, f: &mut dyn FnMut(&'a Node)) {
        f(self);
        match self {
            Node::Number { .. } | Node::Name { .. } => {}
            Node::Negative { of } => of.visit(f),
            Node::Binary { left, right, .. } => {
                left.visit(f);
                right.visit(f);
            }
            Node::Call { args, .. } => args.iter().for_each(|arg| arg.visit(f)),
        }
    }
}

pub(super) fn parse(text: &str, units: &[Unit]) -> Result<Node, ExprError> {
    if text.len() > MOST_BYTES {
        return Err(ExprError::new(
            ErrorKind::Syntax("the expression is too long".into()),
            0..text.len(),
        ));
    }
    let mut reader = Reader {
        text,
        at: 0,
        units,
        depth: 0,
    };
    reader.skip_spaces();
    reader.take('=');
    let node = reader.sum()?;
    reader.skip_spaces();
    match reader.peek() {
        None => Ok(node),
        Some(')') => Err(reader.syntax("there is a ) without its (")),
        Some(c) => Err(reader.syntax(&format!("expected an operator before \"{c}\""))),
    }
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    units: &'a [Unit],
    depth: usize,
}

pub(super) fn starts_name(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

pub(super) fn in_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn take(&mut self, c: char) -> bool {
        let there = self.peek() == Some(c);
        if there {
            self.at += c.len_utf8();
        }
        there
    }

    fn skip_spaces(&mut self) {
        while let Some(c) = self.peek().filter(|c| c.is_whitespace()) {
            self.at += c.len_utf8();
        }
    }

    /// An error about the character read next, or about the end.
    fn syntax(&self, message: &str) -> ExprError {
        let end = self.at + self.peek().map_or(0, char::len_utf8);
        ExprError::new(ErrorKind::Syntax(message.into()), self.at..end)
    }

    /// Run `read` one level deeper.
    fn nested<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, ExprError>,
    ) -> Result<T, ExprError> {
        if self.depth >= MOST_DEPTH {
            return Err(self.syntax("the expression nests too deep"));
        }
        self.depth += 1;
        let result = read(self);
        self.depth -= 1;
        result
    }

    /// The operator next, if it is one of `ops`.
    fn operator(&mut self, ops: &[(char, Op)]) -> Option<Op> {
        self.skip_spaces();
        let c = self.peek()?;
        let op = ops.iter().find(|(sign, _)| *sign == c)?.1;
        self.at += c.len_utf8();
        Some(op)
    }

    /// Operators of one strength, grouped from the left.
    fn chain(
        &mut self,
        ops: &[(char, Op)],
        part: fn(&mut Self) -> Result<Node, ExprError>,
    ) -> Result<Node, ExprError> {
        self.skip_spaces();
        let start = self.at;
        let mut left = part(self)?;
        while let Some(op) = self.operator(ops) {
            let right = part(self)?;
            left = Node::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                at: start..self.at,
            };
        }
        Ok(left)
    }

    fn sum(&mut self) -> Result<Node, ExprError> {
        self.chain(
            &[
                ('+', Op::Add),
                ('-', Op::Subtract),
                ('\u{2212}', Op::Subtract),
            ],
            Self::product,
        )
    }

    fn product(&mut self) -> Result<Node, ExprError> {
        self.chain(
            &[
                ('*', Op::Multiply),
                ('\u{d7}', Op::Multiply),
                ('\u{b7}', Op::Multiply),
                ('/', Op::Divide),
                ('\u{f7}', Op::Divide),
                ('%', Op::Modulo),
            ],
            Self::signed,
        )
    }

    fn signed(&mut self) -> Result<Node, ExprError> {
        self.skip_spaces();
        if self.take('-') || self.take('\u{2212}') {
            let of = Box::new(self.nested(Self::signed)?);
            return Ok(Node::Negative { of });
        }
        if self.take('+') {
            return self.nested(Self::signed);
        }
        self.power()
    }

    fn power(&mut self) -> Result<Node, ExprError> {
        let start = self.at;
        let base = self.operand()?;
        if self.operator(&[('^', Op::Power)]).is_none() {
            return Ok(base);
        }
        // to the right, and with a sign of its own: 2^-3^2 is 2^(-(3^2))
        let exponent = self.nested(Self::signed)?;
        Ok(Node::Binary {
            op: Op::Power,
            left: Box::new(base),
            right: Box::new(exponent),
            at: start..self.at,
        })
    }

    fn operand(&mut self) -> Result<Node, ExprError> {
        self.skip_spaces();
        match self.peek() {
            None => Err(self.syntax("the expression is not finished")),
            Some('(') => {
                self.at += 1;
                let inner = self.nested(Self::sum)?;
                self.close()?;
                Ok(inner)
            }
            Some(c) if c.is_ascii_digit() || c == '.' => self.number(),
            Some(c) if starts_name(c) => self.name(),
            Some(c) => Err(self.syntax(&format!("expected a value before \"{c}\""))),
        }
    }

    fn close(&mut self) -> Result<(), ExprError> {
        self.skip_spaces();
        if self.take(')') {
            Ok(())
        } else if self.peek().is_none() {
            Err(self.syntax("a ) is missing"))
        } else {
            Err(self.syntax("expected an operator or )"))
        }
    }

    fn number(&mut self) -> Result<Node, ExprError> {
        let (number, after) =
            split_number(self.rest()).ok_or_else(|| self.syntax("expected a number"))?;
        self.at = self.text.len() - after.len();
        let end = self.at;
        self.skip_spaces();
        // a % is a percentage unless a value follows it to divide by
        if self.peek() == Some('%') {
            let next = self.rest()[1..].trim_start().chars().next();
            if !next.is_some_and(|c| in_name(c) || c == '.' || c == '(') {
                self.at += 1;
                return Ok(Node::Number {
                    value: Quantity::percent(number),
                });
            }
        }
        let word = |c: char| c.is_alphabetic() || matches!(c, '_' | '\u{b0}' | '\u{ba}');
        if !self.peek().is_some_and(word) {
            self.at = end;
            return Ok(Node::Number {
                value: Quantity::number(number),
            });
        }
        let Some((unit, length)) = scan_unit(self.rest(), self.units) else {
            let length = self
                .rest()
                .find(|c: char| !(word(c) || in_name(c)))
                .unwrap_or(self.rest().len());
            let at = self.at..self.at + length;
            return Err(ExprError::new(
                ErrorKind::UnknownUnit(self.text[at.clone()].to_string()),
                at,
            ));
        };
        self.at += length;
        Ok(Node::Number {
            value: Quantity::measured(number, &unit),
        })
    }

    fn name(&mut self) -> Result<Node, ExprError> {
        let start = self.at;
        let length = self
            .rest()
            .find(|c: char| !in_name(c))
            .unwrap_or(self.rest().len());
        self.at += length;
        let name = self.text[start..self.at].to_string();
        let end = self.at;
        self.skip_spaces();
        let function = FUNCTIONS.iter().any(|f| f.name == name);
        if self.peek() != Some('(') {
            self.at = end;
            if function {
                return Err(ExprError::new(
                    ErrorKind::Syntax(format!("{name} is a function: write {name}(..)")),
                    start..end,
                ));
            }
            return Ok(Node::Name {
                name,
                at: start..end,
            });
        }
        if !function {
            return Err(ExprError::new(
                ErrorKind::UnknownName(format!("{name}()")),
                start..end,
            ));
        }
        self.at += 1;
        let mut args = Vec::new();
        self.skip_spaces();
        if self.peek() != Some(')') {
            loop {
                args.push(self.nested(Self::sum)?);
                self.skip_spaces();
                if !self.take(',') {
                    break;
                }
            }
        }
        self.close()?;
        Ok(Node::Call {
            name,
            args,
            at: start..self.at,
        })
    }
}
