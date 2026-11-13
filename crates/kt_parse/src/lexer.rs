//! Turns Kotlin source text into tokens.
//!
//! Kotlin: compiler/psi/parser/src/org/jetbrains/kotlin/lexer/Kotlin.flex (the token set). Each
//! token records whether a newline comes before it, which the parser needs: Kotlin ends a statement
//! or an expression at a newline in many places.

use crate::ParseError;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    /// An identifier, including soft keywords such as `get`, `by` or `data`.
    Ident(String),
    /// An identifier in backticks, which is never a keyword.
    Quoted(String),
    /// A hard keyword: `class`, `fun`, `val`, ... and the joined `!in`, `!is`, `as?`.
    Word(&'static str),
    /// An operator or punctuation, such as `?.`, `::`, `{`.
    Op(&'static str),
    Integer(String),
    Real(String),
    /// A `Char` literal: one UTF-16 code unit.
    Char(u16),
    Str {
        parts: Vec<LexPart>,
        raw: bool,
    },
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LexPart {
    Text(String),
    /// `$name`.
    Name(String, u32),
    /// `${ ... }`: the tokens between the braces, ending with `Eof`.
    Expr(Vec<Token>, u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
    /// A line break between the previous token and this one.
    pub newline_before: bool,
    /// Whitespace or a comment between the previous token and this one.
    pub space_before: bool,
}

const HARD_KEYWORDS: &[&str] = &[
    "as",
    "break",
    "class",
    "continue",
    "do",
    "else",
    "false",
    "for",
    "fun",
    "if",
    "in",
    "interface",
    "is",
    "null",
    "object",
    "package",
    "return",
    "super",
    "this",
    "throw",
    "true",
    "try",
    "typealias",
    "typeof",
    "val",
    "var",
    "when",
    "while",
];

/// Operators, longest first, so that the first match is the longest.
const OPERATORS: &[&str] = &[
    "===", "!==", "..<", "?.", "?:", "!!", "==", "!=", "<=", ">=", "&&", "||", "++", "--", "+=",
    "-=", "*=", "/=", "%=", "->", "::", "..", "+", "-", "*", "/", "%", "=", "<", ">", "!", "?",
    ":", ";", ",", ".", "@", "(", ")", "[", "]", "{", "}", "#",
];

pub fn tokenize(source: &str) -> Result<Vec<Token>, ParseError> {
    let chars: Vec<char> = source.chars().collect();
    let mut lexer = Lexer {
        chars: &chars,
        pos: 0,
        line: 1,
    };
    if lexer.peek(0) == Some('#') && lexer.peek(1) == Some('!') {
        while lexer.peek(0).is_some_and(|c| c != '\n') {
            lexer.pos += 1;
        }
    }
    let mut tokens = Vec::new();
    loop {
        let token = lexer.next_token()?;
        let end = token.tok == Tok::Eof;
        tokens.push(token);
        if end {
            return Ok(tokens);
        }
    }
}

struct Lexer<'a> {
    chars: &'a [char],
    pos: usize,
    line: u32,
}

impl Lexer<'_> {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.pos + ahead).copied()
    }

    fn error(&self, message: impl Into<String>) -> ParseError {
        ParseError {
            line: self.line,
            message: message.into(),
        }
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }

    /// Skips whitespace and comments. Returns whether a newline and whether anything was skipped.
    fn skip_trivia(&mut self) -> Result<(bool, bool), ParseError> {
        let mut newline = false;
        let mut space = false;
        loop {
            match self.peek(0) {
                Some('\n') => {
                    newline = true;
                    space = true;
                    self.bump();
                }
                Some(c) if c.is_whitespace() => {
                    space = true;
                    self.bump();
                }
                Some('/') if self.peek(1) == Some('/') => {
                    space = true;
                    while self.peek(0).is_some_and(|c| c != '\n') {
                        self.bump();
                    }
                }
                Some('/') if self.peek(1) == Some('*') => {
                    space = true;
                    let start = self.line;
                    self.bump();
                    self.bump();
                    let mut depth = 1;
                    while depth > 0 {
                        match (self.peek(0), self.peek(1)) {
                            (Some('/'), Some('*')) => {
                                depth += 1;
                                self.bump();
                                self.bump();
                            }
                            (Some('*'), Some('/')) => {
                                depth -= 1;
                                self.bump();
                                self.bump();
                            }
                            (Some(_), _) => {
                                self.bump();
                            }
                            (None, _) => {
                                return Err(ParseError {
                                    line: start,
                                    message: "unterminated comment".to_owned(),
                                });
                            }
                        }
                    }
                    if self.line > start {
                        newline = true;
                    }
                }
                _ => return Ok((newline, space)),
            }
        }
    }

    fn next_token(&mut self) -> Result<Token, ParseError> {
        let (newline_before, space_before) = self.skip_trivia()?;
        let line = self.line;
        let tok = self.next_tok()?;
        Ok(Token {
            tok,
            line,
            newline_before,
            space_before,
        })
    }

    fn next_tok(&mut self) -> Result<Tok, ParseError> {
        let Some(c) = self.peek(0) else {
            return Ok(Tok::Eof);
        };
        if c == '`' {
            self.bump();
            let mut name = String::new();
            loop {
                match self.bump() {
                    Some('`') => return Ok(Tok::Quoted(name)),
                    Some('\n') | None => return Err(self.error("unterminated quoted name")),
                    Some(c) => name.push(c),
                }
            }
        }
        if is_identifier_start(c) {
            let start = self.pos;
            while self.peek(0).is_some_and(is_identifier_part) {
                self.bump();
            }
            let word: String = self.chars[start..self.pos].iter().collect();
            if word == "as" && self.peek(0) == Some('?') {
                self.bump();
                return Ok(Tok::Word("as?"));
            }
            return Ok(
                match HARD_KEYWORDS.iter().find(|keyword| **keyword == word) {
                    Some(keyword) => Tok::Word(keyword),
                    None => Tok::Ident(word),
                },
            );
        }
        if c.is_ascii_digit() {
            return self.number();
        }
        if c == '\'' {
            return self.char_literal();
        }
        if c == '"' {
            if self.peek(1) == Some('"') && self.peek(2) == Some('"') {
                return self.raw_string();
            }
            return self.string();
        }
        if c == '!' {
            for word in ["in", "is"] {
                let mut chars = word.chars();
                let first = chars.next();
                let second = chars.next();
                if self.peek(1) == first
                    && self.peek(2) == second
                    && !self.peek(3).is_some_and(is_identifier_part)
                {
                    self.pos += 3;
                    return Ok(Tok::Word(if word == "in" { "!in" } else { "!is" }));
                }
            }
        }
        for operator in OPERATORS {
            if operator
                .chars()
                .enumerate()
                .all(|(index, expected)| self.peek(index) == Some(expected))
            {
                self.pos += operator.chars().count();
                return Ok(Tok::Op(operator));
            }
        }
        Err(self.error(format!("unexpected character `{c}`")))
    }

    fn number(&mut self) -> Result<Tok, ParseError> {
        let start = self.pos;
        let digit_or_underscore = |c: char, radix: u32| c == '_' || c.is_digit(radix);
        if self.peek(0) == Some('0') && matches!(self.peek(1), Some('x' | 'X' | 'b' | 'B')) {
            let radix = if matches!(self.peek(1), Some('x' | 'X')) {
                16
            } else {
                2
            };
            self.pos += 2;
            while self.peek(0).is_some_and(|c| digit_or_underscore(c, radix)) {
                self.pos += 1;
            }
            self.integer_suffix();
            return Ok(Tok::Integer(self.chars[start..self.pos].iter().collect()));
        }
        while self.peek(0).is_some_and(|c| digit_or_underscore(c, 10)) {
            self.pos += 1;
        }
        let mut real = false;
        if self.peek(0) == Some('.') && self.peek(1).is_some_and(|c| c.is_ascii_digit()) {
            real = true;
            self.pos += 1;
            while self.peek(0).is_some_and(|c| digit_or_underscore(c, 10)) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(0), Some('e' | 'E')) {
            let sign = usize::from(matches!(self.peek(1), Some('+' | '-')));
            if self.peek(1 + sign).is_some_and(|c| c.is_ascii_digit()) {
                real = true;
                self.pos += 1 + sign;
                while self.peek(0).is_some_and(|c| digit_or_underscore(c, 10)) {
                    self.pos += 1;
                }
            }
        }
        if matches!(self.peek(0), Some('f' | 'F')) {
            self.pos += 1;
            return Ok(Tok::Real(self.chars[start..self.pos].iter().collect()));
        }
        if real {
            return Ok(Tok::Real(self.chars[start..self.pos].iter().collect()));
        }
        self.integer_suffix();
        Ok(Tok::Integer(self.chars[start..self.pos].iter().collect()))
    }

    fn integer_suffix(&mut self) {
        if matches!(self.peek(0), Some('u' | 'U')) {
            self.pos += 1;
        }
        if self.peek(0) == Some('L') {
            self.pos += 1;
        }
    }

    /// An escape after `\\`, as a UTF-16 code unit (`\\uXXXX` may be half of a surrogate pair).
    fn escape(&mut self) -> Result<u16, ParseError> {
        let simple = |c: char| u16::try_from(u32::from(c)).expect("an ASCII escape");
        match self.bump() {
            Some('t') => Ok(simple('\t')),
            Some('b') => Ok(8),
            Some('n') => Ok(simple('\n')),
            Some('r') => Ok(simple('\r')),
            Some(c @ ('\'' | '"' | '\\' | '$')) => Ok(simple(c)),
            Some('u') => {
                let mut value = 0u16;
                for _ in 0..4 {
                    let digit = self
                        .bump()
                        .and_then(|c| c.to_digit(16))
                        .ok_or_else(|| self.error("malformed unicode escape"))?;
                    value = value * 16 + u16::try_from(digit).expect("a hex digit");
                }
                Ok(value)
            }
            _ => Err(self.error("malformed escape")),
        }
    }

    /// Appends UTF-16 code units to `text`; a lone surrogate is an error, since the text is kept as
    /// a Rust string.
    fn push_units(&self, text: &mut String, units: &[u16]) -> Result<(), ParseError> {
        for decoded in char::decode_utf16(units.iter().copied()) {
            text.push(decoded.map_err(|_| self.error("a lone surrogate in a string"))?);
        }
        Ok(())
    }

    fn char_literal(&mut self) -> Result<Tok, ParseError> {
        self.bump();
        let value = match self.bump() {
            Some('\\') => self.escape()?,
            Some('\'') | Some('\n') | None => return Err(self.error("malformed character literal")),
            Some(c) => {
                let mut units = [0u16; 2];
                let encoded = c.encode_utf16(&mut units);
                if encoded.len() != 1 {
                    return Err(self.error("a character literal outside the basic plane"));
                }
                encoded[0]
            }
        };
        if self.bump() != Some('\'') {
            return Err(self.error("malformed character literal"));
        }
        Ok(Tok::Char(value))
    }

    fn string(&mut self) -> Result<Tok, ParseError> {
        self.bump();
        let mut parts = Vec::new();
        let mut text = String::new();
        loop {
            match self.peek(0) {
                None | Some('\n') => return Err(self.error("unterminated string")),
                Some('"') => {
                    self.bump();
                    break;
                }
                Some('\\') => {
                    self.bump();
                    let mut units = vec![self.escape()?];
                    // A surrogate pair written as two escapes is one character.
                    if (0xD800..0xDC00).contains(&units[0])
                        && self.peek(0) == Some('\\')
                        && self.peek(1) == Some('u')
                    {
                        self.bump();
                        units.push(self.escape()?);
                    }
                    self.push_units(&mut text, &units)?;
                }
                Some('$') if self.template_starts() => {
                    if !text.is_empty() {
                        parts.push(LexPart::Text(std::mem::take(&mut text)));
                    }
                    parts.push(self.template()?);
                }
                Some(c) => {
                    self.bump();
                    text.push(c);
                }
            }
        }
        if !text.is_empty() {
            parts.push(LexPart::Text(text));
        }
        Ok(Tok::Str { parts, raw: false })
    }

    fn raw_string(&mut self) -> Result<Tok, ParseError> {
        let start = self.line;
        self.pos += 3;
        let mut parts = Vec::new();
        let mut text = String::new();
        loop {
            match self.peek(0) {
                None => {
                    return Err(ParseError {
                        line: start,
                        message: "unterminated string".to_owned(),
                    });
                }
                Some('"')
                    if self.peek(1) == Some('"')
                        && self.peek(2) == Some('"')
                        && self.peek(3) != Some('"') =>
                {
                    self.pos += 3;
                    break;
                }
                Some('$') if self.template_starts() => {
                    if !text.is_empty() {
                        parts.push(LexPart::Text(std::mem::take(&mut text)));
                    }
                    parts.push(self.template()?);
                }
                Some(c) => {
                    self.bump();
                    text.push(c);
                }
            }
        }
        if !text.is_empty() {
            parts.push(LexPart::Text(text));
        }
        Ok(Tok::Str { parts, raw: true })
    }

    /// Whether the `$` at the current position starts a template: `${` or `$name`.
    fn template_starts(&self) -> bool {
        match self.peek(1) {
            Some('{') => true,
            Some('`') => true,
            Some(c) => is_identifier_start(c),
            None => false,
        }
    }

    fn template(&mut self) -> Result<LexPart, ParseError> {
        let line = self.line;
        self.bump();
        if self.peek(0) == Some('{') {
            self.bump();
            let mut tokens = Vec::new();
            let mut depth = 0usize;
            loop {
                let token = self.next_token()?;
                match token.tok {
                    Tok::Eof => return Err(self.error("unterminated template")),
                    Tok::Op("{") => depth += 1,
                    Tok::Op("}") if depth == 0 => {
                        tokens.push(Token {
                            tok: Tok::Eof,
                            line: token.line,
                            newline_before: false,
                            space_before: false,
                        });
                        return Ok(LexPart::Expr(tokens, line));
                    }
                    Tok::Op("}") => depth -= 1,
                    _ => {}
                }
                tokens.push(token);
            }
        }
        if self.peek(0) == Some('`') {
            let Tok::Quoted(name) = self.next_tok()? else {
                unreachable!("a backtick starts a quoted name")
            };
            return Ok(LexPart::Name(name, line));
        }
        let start = self.pos;
        while self.peek(0).is_some_and(is_identifier_part) {
            self.bump();
        }
        Ok(LexPart::Name(
            self.chars[start..self.pos].iter().collect(),
            line,
        ))
    }
}

fn is_identifier_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_identifier_part(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}
