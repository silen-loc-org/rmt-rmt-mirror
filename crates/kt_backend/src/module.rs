//! What the back end of a module shares between its classes: the facade of each file, the bodies
//! of the functions declared `inline` (which a call expands), the methods of library inline
//! functions (read from their class files), and the virtual lines of the inlined code, which the
//! source map of a file records.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Deref;
use std::rc::Rc;

use kt_front::Classpath;
use kt_front::check::{CheckedFunction, ModuleCheck};
use kt_front::fir::{Expr, Local, LocalId, Statement};
use kt_front::symbols::{ClassKind, FunctionSymbol, Modality};
use kt_front::types::Type;

use crate::library::{self, LibraryMethod};

/// The class-file flag of an interface.
const ACC_INTERFACE: i32 = 0x0200;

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

/// One expansion of an inline function, for one line run of its code: the lines of the file
/// `file` (its source map id) that it covers, and the virtual lines they map to.
#[derive(Clone, Copy)]
pub struct InlineRange {
    pub file: u32,
    pub first: u32,
    pub count: u32,
    pub virt: u32,
    pub call_line: u32,
}

/// A run of consecutive lines of a source file that an expansion maps to consecutive virtual lines.
#[derive(Clone, Copy)]
pub struct LineRun {
    pub source: u32,
    pub first: u32,
    pub count: u32,
    pub virt: u32,
}

/// The virtual lines of one file: its next free line, its expansions in order, and the other
/// source files its inlined code comes from, with their source map ids (from 2).
struct FileLines {
    next: u32,
    ranges: Vec<InlineRange>,
    sources: Vec<(String, String)>,
}

pub struct Module<'a> {
    facades: Vec<String>,
    inline: HashMap<usize, InlineBody<'a>>,
    files: RefCell<Vec<FileLines>>,
    classpath: &'a Classpath,
    libraries: RefCell<HashMap<(String, String, String), Rc<LibraryMethod>>>,
    /// The internal names of the interfaces declared in the module.
    interfaces: std::collections::HashSet<String>,
    /// Whether each library class named as a supertype is an interface, from its class file.
    library_interfaces: RefCell<HashMap<String, bool>>,
    /// The default methods (with a body) of each interface of the module: name and descriptor.
    interface_defaults: HashMap<String, Vec<(String, String)>>,
    /// The internal names of the anonymous objects of the module.
    anonymous: std::collections::HashSet<String>,
}

impl<'a> Module<'a> {
    /// The facades of the files, the inline functions of the checked module, and the line count of
    /// each file, from which the virtual lines of its inlined code start.
    pub fn new(
        facades: Vec<String>,
        lines: &[u32],
        check: &ModuleCheck<'a>,
        classpath: &'a Classpath,
    ) -> Self {
        let interfaces = check
            .classes
            .iter()
            .flatten()
            .filter(|class| class.symbol.kind == ClassKind::Interface)
            .map(|class| class.symbol.id.internal_name())
            .collect();
        let anonymous = check
            .classes
            .iter()
            .flatten()
            .filter(|class| class.symbol.visibility == kt_front::symbols::Visibility::Local)
            .map(|class| class.symbol.id.internal_name())
            .collect();
        let interface_defaults = check
            .classes
            .iter()
            .flatten()
            .filter(|class| class.symbol.kind == ClassKind::Interface)
            .map(|class| {
                let defaults = class
                    .functions
                    .iter()
                    .filter(|function| function.symbol.modality != Modality::Abstract)
                    .filter_map(|function| {
                        crate::code::function_descriptor(&function.symbol)
                            .ok()
                            .map(|descriptor| (function.symbol.name.clone(), descriptor))
                    })
                    .collect();
                (class.symbol.id.internal_name(), defaults)
            })
            .collect();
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
                        sources: Vec::new(),
                    })
                    .collect(),
            ),
            classpath,
            libraries: RefCell::new(HashMap::new()),
            interfaces,
            library_interfaces: RefCell::new(HashMap::new()),
            interface_defaults,
            anonymous,
        }
    }

    /// Whether a class is an anonymous object of the module.
    pub fn is_anonymous(&self, internal: &str) -> bool {
        self.anonymous.contains(internal)
    }

    /// The default methods of an interface of the module: name and descriptor.
    pub fn interface_defaults(&self, internal: &str) -> Vec<(String, String)> {
        self.interface_defaults
            .get(internal)
            .cloned()
            .unwrap_or_default()
    }

    /// Whether a class is an interface: a class of the module, or a library class whose class file
    /// has the interface flag.
    pub fn is_interface(&self, internal: &str) -> bool {
        if self.interfaces.contains(internal) {
            return true;
        }
        if let Some(known) = self.library_interfaces.borrow().get(internal) {
            return *known;
        }
        let interface = match self.classpath.class_file(&crate::code::jvm_name(internal)) {
            Ok(Some(bytes)) => kt_asm::reader::read_class(&bytes).access & ACC_INTERFACE != 0,
            _ => false,
        };
        self.library_interfaces
            .borrow_mut()
            .insert(internal.to_owned(), interface);
        interface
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
            file: 1,
            first: body.first_line,
            count,
            virt,
            call_line,
        });
        virt
    }

    /// The first virtual line that a file's next expansion can use.
    pub fn next_line(&self, file: usize) -> u32 {
        self.files.borrow()[file].next
    }

    /// The source map id of a library source file that the file's inlined code comes from, which is
    /// registered on first use.
    pub fn source_id(&self, file: usize, name: &str, facade: &str) -> u32 {
        let mut files = self.files.borrow_mut();
        let sources = &mut files[file].sources;
        let index = match sources.iter().position(|(n, f)| n == name && f == facade) {
            Some(index) => index,
            None => {
                sources.push((name.to_owned(), facade.to_owned()));
                sources.len() - 1
            }
        };
        index as u32 + 2
    }

    /// Records the line runs of one library expansion in `file`, and moves the next virtual line past
    /// them.
    pub fn commit_runs(&self, file: usize, call_line: u32, runs: &[LineRun]) {
        let mut files = self.files.borrow_mut();
        let lines = &mut files[file];
        for run in runs {
            lines.ranges.push(InlineRange {
                file: run.source,
                first: run.first,
                count: run.count,
                virt: run.virt,
                call_line,
            });
            lines.next = lines.next.max(run.virt + run.count);
        }
    }

    /// The source files that a file's inlined code comes from besides itself, with their facades.
    pub fn sources(&self, file: usize) -> Vec<(String, String)> {
        self.files.borrow()[file].sources.clone()
    }

    /// The method of a library inline function, read from its class file, which is cached.
    pub fn library_method(
        &self,
        part: &str,
        name: &str,
        descriptor: &str,
    ) -> Result<Rc<LibraryMethod>, String> {
        let key = (part.to_owned(), name.to_owned(), descriptor.to_owned());
        if let Some(method) = self.libraries.borrow().get(&key) {
            return Ok(Rc::clone(method));
        }
        let bytes = self
            .classpath
            .class_file(part)?
            .ok_or_else(|| format!("the class {part} of an inline function is not found"))?;
        let method = Rc::new(library::load(&bytes, part, name, descriptor)?);
        self.libraries.borrow_mut().insert(key, Rc::clone(&method));
        Ok(method)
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
