//! What the back end of a module shares between its classes: the facade of each file, the bodies
//! of the functions declared `inline` (which a call expands), and the virtual lines of the inlined
//! code, which the source map of a file records.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Deref;

use kt_front::check::{CheckedFunction, ModuleCheck};
use kt_front::fir::{Expr, Local, LocalId, Statement};
use kt_front::symbols::FunctionSymbol;
use kt_front::types::Type;

/// A function declared `inline`: its body, with the lines that its virtual lines map from.
pub struct InlineBody<'a> {
    pub name: String,
    pub locals: Vec<Local>,
    pub parameters: Vec<LocalId>,
    pub body: Expr<'a>,
    pub return_type: Type,
    /// The first line of the body (its first statement) and its closing line.
    pub first_line: u32,
    pub end_line: u32,
}

/// One expansion of an inline function: the lines of its body, and the virtual lines they map to.
#[derive(Clone, Copy)]
pub struct InlineRange {
    pub first: u32,
    pub count: u32,
    pub virt: u32,
    pub call_line: u32,
}

/// The virtual lines of one file: its next free line, and its expansions in order.
struct FileLines {
    next: u32,
    ranges: Vec<InlineRange>,
}

pub struct Module<'a> {
    facades: Vec<String>,
    inline: HashMap<usize, InlineBody<'a>>,
    files: RefCell<Vec<FileLines>>,
}

impl<'a> Module<'a> {
    /// The facades of the files, the inline functions of the checked module, and the line count of
    /// each file, from which the virtual lines of its inlined code start.
    pub fn new(facades: Vec<String>, lines: &[u32], check: &ModuleCheck<'a>) -> Self {
        let mut inline = HashMap::new();
        for functions in &check.functions {
            for function in functions {
                if let Some(body) = inline_body(function)
                    && let Some(key) = key(&function.symbol)
                {
                    inline.insert(key, body);
                }
            }
        }
        Module {
            facades,
            inline,
            files: RefCell::new(
                lines
                    .iter()
                    .map(|count| FileLines {
                        next: count + 1,
                        ranges: Vec::new(),
                    })
                    .collect(),
            ),
        }
    }

    /// The body of an inline function, if the symbol is one.
    pub fn inline(&self, symbol: &FunctionSymbol<'_>) -> Option<&InlineBody<'a>> {
        self.inline.get(&key(symbol)?)
    }

    /// Records an expansion of `body` at `call_line` in `file`, and returns its first virtual line.
    pub fn expand(&self, file: usize, body: &InlineBody<'a>, call_line: u32) -> u32 {
        let count = body.end_line - body.first_line + 1;
        let mut files = self.files.borrow_mut();
        let lines = &mut files[file];
        let virt = lines.next;
        lines.next += count;
        lines.ranges.push(InlineRange {
            first: body.first_line,
            count,
            virt,
            call_line,
        });
        virt
    }

    /// The expansions recorded in a file, in order.
    pub fn ranges(&self, file: usize) -> Vec<InlineRange> {
        self.files.borrow()[file].ranges.clone()
    }
}

impl Deref for Module<'_> {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.facades
    }
}

/// The key of a function's declaration: the address of its declaration in the module's syntax.
fn key(symbol: &FunctionSymbol<'_>) -> Option<usize> {
    symbol
        .declaration
        .map(|declaration| declaration as *const _ as usize)
}

fn inline_body<'a>(function: &CheckedFunction<'a>) -> Option<InlineBody<'a>> {
    if !function.symbol.flags.inline {
        return None;
    }
    let Expr::Block {
        statements,
        end_line,
        ..
    } = function.body.body.as_ref()?
    else {
        return None;
    };
    let first_line = statements
        .iter()
        .find_map(|statement| match statement {
            Statement::Expr(expr) => Some(expr.line()),
            Statement::Local {
                value: Some(value), ..
            } => Some(value.line()),
            _ => None,
        })
        .unwrap_or(*end_line);
    Some(InlineBody {
        name: function.symbol.name.clone(),
        locals: function.body.locals.clone(),
        parameters: function.body.parameters.clone(),
        body: function.body.body.clone()?,
        return_type: function.symbol.return_type.clone(),
        first_line,
        end_line: *end_line,
    })
}
