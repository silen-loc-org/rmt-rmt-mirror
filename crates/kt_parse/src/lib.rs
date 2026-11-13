//! The full Kotlin parser: every construct of the language that rmt's projects use, as a syntax
//! tree. It is the front of the new pipeline (step 15g); `kt_syntax` remains the parser of the
//! subset pipeline until the new one carries the fixtures.

pub mod ast;
mod lexer;
mod parser;

pub use ast::File;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: u32,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

/// Parses a Kotlin source file.
pub fn parse(source: &str) -> Result<File, ParseError> {
    let tokens = lexer::tokenize(source)?;
    let mut parser = parser::Parser::new(tokens);
    parser.file()
}

#[cfg(test)]
mod tests;
