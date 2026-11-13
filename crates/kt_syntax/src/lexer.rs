use crate::ParseError;
use crate::ast::Part;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Token {
    Fun,
    Return,
    If,
    Else,
    When,
    /// `->` in a `when` branch.
    Arrow,
    Val,
    Var,
    While,
    For,
    In,
    Is,
    Assign,
    DotDot,
    Break,
    Continue,
    Question,
    Null,
    Class,
    Dot,
    Elvis,
    BangBang,
    /// A prefix `!`, the negation of a `Boolean` condition.
    Bang,
    AndAnd,
    OrOr,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Ident(String),
    Str(Vec<Part>),
    Int(i32),
    /// A char literal such as `'a'` or `'\n'`.
    Char(char),
    LParen,
    RParen,
    LBrace,
    RBrace,
    Colon,
    Comma,
    Semicolon,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    /// `@` in front of an annotation.
    At,
    Eof,
}

#[derive(Debug, Clone)]
pub(crate) struct Spanned {
    pub token: Token,
    pub line: u32,
}

pub(crate) fn tokenize(source: &str) -> Result<Vec<Spanned>, ParseError> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let token = match c {
            '\n' => {
                line += 1;
                i += 1;
                continue;
            }
            c if c.is_whitespace() => {
                i += 1;
                continue;
            }
            '/' if chars.get(i + 1) == Some(&'/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '.' if chars.get(i + 1) != Some(&'.') => Token::Dot,
            '(' => Token::LParen,
            ')' => Token::RParen,
            '{' => Token::LBrace,
            '}' => Token::RBrace,
            ':' => Token::Colon,
            ',' => Token::Comma,
            ';' => Token::Semicolon,
            '=' if chars.get(i + 1) == Some(&'=') => {
                tokens.push(Spanned {
                    token: Token::EqEq,
                    line,
                });
                i += 2;
                continue;
            }
            '.' if chars.get(i + 1) == Some(&'.') => {
                tokens.push(Spanned {
                    token: Token::DotDot,
                    line,
                });
                i += 2;
                continue;
            }
            '=' => Token::Assign,
            '?' => {
                let elvis = chars.get(i + 1) == Some(&':');
                tokens.push(Spanned {
                    token: if elvis { Token::Elvis } else { Token::Question },
                    line,
                });
                i += if elvis { 2 } else { 1 };
                continue;
            }
            '!' if chars.get(i + 1) == Some(&'!') => {
                tokens.push(Spanned {
                    token: Token::BangBang,
                    line,
                });
                i += 2;
                continue;
            }
            '!' if chars.get(i + 1) == Some(&'=') => {
                tokens.push(Spanned {
                    token: Token::NotEq,
                    line,
                });
                i += 2;
                continue;
            }
            '!' => Token::Bang,
            '&' if chars.get(i + 1) == Some(&'&') => {
                tokens.push(Spanned {
                    token: Token::AndAnd,
                    line,
                });
                i += 2;
                continue;
            }
            '|' if chars.get(i + 1) == Some(&'|') => {
                tokens.push(Spanned {
                    token: Token::OrOr,
                    line,
                });
                i += 2;
                continue;
            }
            '<' | '>' => {
                let two = chars.get(i + 1) == Some(&'=');
                let token = match (c, two) {
                    ('<', false) => Token::Lt,
                    ('<', true) => Token::Le,
                    ('>', false) => Token::Gt,
                    _ => Token::Ge,
                };
                tokens.push(Spanned { token, line });
                i += if two { 2 } else { 1 };
                continue;
            }
            '-' if chars.get(i + 1) == Some(&'>') => {
                tokens.push(Spanned {
                    token: Token::Arrow,
                    line,
                });
                i += 2;
                continue;
            }
            '+' => Token::Plus,
            '-' => Token::Minus,
            '*' => Token::Star,
            '/' => Token::Slash,
            '%' => Token::Percent,
            '@' => Token::At,
            '"' => {
                let (parts, next) = read_string(&chars, i, line)?;
                tokens.push(Spanned {
                    token: Token::Str(parts),
                    line,
                });
                i = next;
                continue;
            }
            '\'' => {
                let (value, next) = read_char(&chars, i, line)?;
                tokens.push(Spanned {
                    token: Token::Char(value),
                    line,
                });
                i = next;
                continue;
            }
            c if c.is_ascii_digit() => {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let digits: String = chars[start..i].iter().collect();
                let value = digits.parse::<i32>().map_err(|_| ParseError {
                    line,
                    message: format!("integer literal `{digits}` is out of range"),
                })?;
                tokens.push(Spanned {
                    token: Token::Int(value),
                    line,
                });
                continue;
            }
            c if c.is_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let token = match word.as_str() {
                    "fun" => Token::Fun,
                    "return" => Token::Return,
                    "if" => Token::If,
                    "else" => Token::Else,
                    "when" => Token::When,
                    "val" => Token::Val,
                    "var" => Token::Var,
                    "while" => Token::While,
                    "for" => Token::For,
                    "in" => Token::In,
                    "is" => Token::Is,
                    "break" => Token::Break,
                    "continue" => Token::Continue,
                    "null" => Token::Null,
                    "class" => Token::Class,
                    _ => Token::Ident(word),
                };
                tokens.push(Spanned { token, line });
                continue;
            }
            other => {
                return Err(ParseError {
                    line,
                    message: format!("unexpected character `{other}`"),
                });
            }
        };
        tokens.push(Spanned { token, line });
        i += 1;
    }
    tokens.push(Spanned {
        token: Token::Eof,
        line,
    });
    Ok(tokens)
}

/// Reads a string literal that starts at `start` (the opening quote). Returns its parts and the
/// index after the closing quote. Adjacent text is merged.
fn read_string(chars: &[char], start: usize, line: u32) -> Result<(Vec<Part>, usize), ParseError> {
    let mut parts: Vec<Part> = Vec::new();
    let mut text = String::new();
    let mut i = start + 1;
    loop {
        match chars.get(i).copied() {
            None | Some('\n') => {
                return Err(ParseError {
                    line,
                    message: "unterminated string literal".to_owned(),
                });
            }
            Some('"') => {
                if !text.is_empty() || parts.is_empty() {
                    parts.push(Part::Text(text));
                }
                return Ok((parts, i + 1));
            }
            Some('$') => {
                let name_start = i + 1;
                match chars.get(name_start).copied() {
                    Some(c) if c.is_alphabetic() || c == '_' => {
                        let mut end = name_start;
                        while end < chars.len()
                            && (chars[end].is_alphanumeric() || chars[end] == '_')
                        {
                            end += 1;
                        }
                        if !text.is_empty() {
                            parts.push(Part::Text(std::mem::take(&mut text)));
                        }
                        parts.push(Part::Name(chars[name_start..end].iter().collect()));
                        i = end;
                    }
                    Some('{') => {
                        let name_start = name_start + 1;
                        let mut end = name_start;
                        while end < chars.len()
                            && (chars[end].is_alphanumeric() || chars[end] == '_')
                        {
                            end += 1;
                        }
                        if end == name_start || chars.get(end) != Some(&'}') {
                            return Err(ParseError {
                                line,
                                message: "`${...}` string templates are not supported yet"
                                    .to_owned(),
                            });
                        }
                        if !text.is_empty() {
                            parts.push(Part::Text(std::mem::take(&mut text)));
                        }
                        parts.push(Part::Name(chars[name_start..end].iter().collect()));
                        i = end + 1;
                    }
                    _ => {
                        text.push('$');
                        i += 1;
                    }
                }
            }
            Some('\\') => {
                let escaped = chars.get(i + 1).copied();
                if escaped == Some('u') {
                    let value = read_unicode_escape(chars, i, line)?;
                    text.push(value);
                    i += 6;
                    continue;
                }
                let value = match escaped {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some('r') => '\r',
                    Some('"') => '"',
                    Some('\\') => '\\',
                    Some('$') => '$',
                    other => {
                        return Err(ParseError {
                            line,
                            message: format!(
                                "unsupported escape sequence `\\{}`",
                                other.unwrap_or(' ')
                            ),
                        });
                    }
                };
                text.push(value);
                i += 2;
            }
            Some(c) => {
                text.push(c);
                i += 1;
            }
        }
    }
}

/// The character of a char literal that starts at `start`, the quote. Returns it with the index
/// after the closing quote.
fn read_char(chars: &[char], start: usize, line: u32) -> Result<(char, usize), ParseError> {
    let malformed = || ParseError {
        line,
        message: "malformed character literal".to_owned(),
    };
    let (value, next) = match chars.get(start + 1).copied() {
        Some('\\') => match chars.get(start + 2).copied() {
            Some('u') => (read_unicode_escape(chars, start + 1, line)?, start + 8),
            Some('n') => ('\n', start + 4),
            Some('t') => ('\t', start + 4),
            Some('r') => ('\r', start + 4),
            Some('\'') => ('\'', start + 4),
            Some('"') => ('"', start + 4),
            Some('\\') => ('\\', start + 4),
            Some('$') => ('$', start + 4),
            _ => return Err(malformed()),
        },
        Some(c) if c != '\'' && c != '\n' => (c, start + 3),
        _ => return Err(malformed()),
    };
    if chars.get(next - 1) == Some(&'\'') {
        Ok((value, next))
    } else {
        Err(malformed())
    }
}

/// The character of a `\uXXXX` escape that starts at `start`, the backslash.
fn read_unicode_escape(chars: &[char], start: usize, line: u32) -> Result<char, ParseError> {
    let digits: String = chars
        .get(start + 2..start + 6)
        .unwrap_or(&[])
        .iter()
        .collect();
    u32::from_str_radix(&digits, 16)
        .ok()
        .and_then(char::from_u32)
        .filter(|_| digits.len() == 4)
        .ok_or_else(|| ParseError {
            line,
            message: "malformed unicode escape".to_owned(),
        })
}

#[cfg(test)]
mod tests {
    use super::{Token, tokenize};
    use crate::ast::Part;

    #[test]
    fn tokenizes_a_call_with_a_string() {
        let tokens = tokenize("fun main() {\n    println(\"hi\")\n}\n").unwrap();
        let kinds: Vec<Token> = tokens.into_iter().map(|t| t.token).collect();
        assert_eq!(kinds[0], Token::Fun);
        assert_eq!(kinds[1], Token::Ident("main".to_owned()));
        assert_eq!(kinds[5], Token::Ident("println".to_owned()));
        assert_eq!(kinds[7], Token::Str(vec![Part::Text("hi".to_owned())]));
    }

    #[test]
    fn splits_templates_into_parts() {
        let tokens = tokenize("\"Hello, $name!\"").unwrap();
        assert_eq!(
            tokens[0].token,
            Token::Str(vec![
                Part::Text("Hello, ".to_owned()),
                Part::Name("name".to_owned()),
                Part::Text("!".to_owned()),
            ])
        );
    }

    #[test]
    fn lone_dollar_is_text() {
        let tokens = tokenize("\"cost $ 5\"").unwrap();
        assert_eq!(
            tokens[0].token,
            Token::Str(vec![Part::Text("cost $ 5".to_owned())])
        );
    }

    #[test]
    fn rejects_braced_templates() {
        let error = tokenize("\"${x + 1}\"").unwrap_err();
        assert_eq!(error.line, 1);
    }

    #[test]
    fn splits_braced_name_templates() {
        let tokens = tokenize("\"hi ${name}!\"").unwrap();
        assert_eq!(
            tokens[0].token,
            Token::Str(vec![
                Part::Text("hi ".to_owned()),
                Part::Name("name".to_owned()),
                Part::Text("!".to_owned()),
            ])
        );
    }

    #[test]
    fn tokenizes_integers_and_operators() {
        let tokens = tokenize("return n + 41").unwrap();
        let kinds: Vec<Token> = tokens.into_iter().map(|t| t.token).collect();
        assert_eq!(kinds[0], Token::Return);
        assert_eq!(kinds[2], Token::Plus);
        assert_eq!(kinds[3], Token::Int(41));
    }

    #[test]
    fn tokenizes_char_literals_and_unicode_escapes() {
        let tokens = tokenize("'a' '\\n' '\\'' '\\u0041'").unwrap();
        let kinds: Vec<Token> = tokens.into_iter().map(|t| t.token).collect();
        assert_eq!(kinds[0], Token::Char('a'));
        assert_eq!(kinds[1], Token::Char('\n'));
        assert_eq!(kinds[2], Token::Char('\''));
        assert_eq!(kinds[3], Token::Char('A'));
    }

    #[test]
    fn rejects_malformed_char_literals() {
        assert!(tokenize("'ab'").is_err());
        assert!(tokenize("''").is_err());
    }
}
