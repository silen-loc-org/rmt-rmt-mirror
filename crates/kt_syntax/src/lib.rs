mod ast;
mod lexer;
mod parser;

use std::fmt;

pub use ast::{
    BinaryOp, Call, Class, CompareOp, Comparison, Condition, Expr, File, Function, Import,
    Parameter, Part, Statement, SuperCall, Visibility, When, WhenBranch,
};
pub use parser::parse;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: u32,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}
