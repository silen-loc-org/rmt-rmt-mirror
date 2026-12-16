//! Calls of inline functions of the libraries, as kotlinc's bytecode inliner expands them: the body
//! of the function is copied from its class file into the caller. The copy keeps the instructions
//! and the debug tables of the library method, with its locals moved into fresh slots of the caller
//! (named with `$iv`), its parameter checks left out, and its lambda parameters replaced by the
//! lambda literals of the call. Its lines are the library's own, mapped through the library class's
//! `SourceDebugExtension` to the lines of the library's source file, which get virtual lines of the
//! caller's source map.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use kt_asm::opcodes as op;
use kt_asm::reader;
use kt_asm::symbols::Constant;
use kt_asm::tree::{CodeNode, Insn, LocalVariableNode};
use kt_front::fir::{Argument, CallableTarget, Expr, Lambda, LocalId, Statement};
use kt_front::symbols::{FunctionSymbol, Owner};
use kt_front::types::Type;

use crate::code::{self, Code, block_statements, checkcast_parameter, expression};
use crate::lambda;
use crate::module::{LineRun, Module};

/// The source of a class `this` stored erased as an extension receiver of a type parameter.
const ERASED_THIS: &str = "<erased this>";
const OBJECT: &str = "Ljava/lang/Object;";
const INTRINSICS: &str = "kotlin/jvm/internal/Intrinsics";

/// A library method: its code, and the source map of its class.
pub struct LibraryMethod {
    pub code: CodeNode,
    pub smap: Smap,
    /// Whether the method is `@InlineOnly`, which kotlinc expands without lines or a source map.
    pub inline_only: bool,
}

/// The `Kotlin` stratum of a `SourceDebugExtension`: the files it names, and the ranges that map the
/// class's own line numbers (its output) to the lines of those files (its input).
pub struct Smap {
    files: Vec<SmapFile>,
    ranges: Vec<SmapRange>,
}

struct SmapFile {
    id: u32,
    name: String,
    facade: String,
}

struct SmapRange {
    input: u32,
    file: u32,
    count: u32,
    output: u32,
}

impl Smap {
    /// Whether the class has no source map (no `SourceDebugExtension`).
    fn is_absent(&self) -> bool {
        self.ranges.is_empty()
    }

    fn parse(text: &str) -> Result<Smap, String> {
        let mut files = Vec::new();
        let mut ranges = Vec::new();
        let mut kotlin = false;
        let mut section = "";
        let mut pending: Option<(u32, String)> = None;
        for line in text.lines() {
            if let Some(stratum) = line.strip_prefix("*S ") {
                kotlin = stratum == "Kotlin";
                section = "";
            } else if line == "*F" {
                section = "files";
            } else if line == "*L" {
                section = "lines";
            } else if line == "*E" {
                break;
            } else if !kotlin {
                continue;
            } else if section == "files" {
                if let Some(rest) = line.strip_prefix("+ ") {
                    let (id, name) = rest
                        .split_once(' ')
                        .ok_or_else(|| format!("a file of a source map: {line}"))?;
                    let id = id
                        .parse()
                        .map_err(|_| format!("a file id of a source map: {line}"))?;
                    pending = Some((id, name.to_owned()));
                } else if let Some((id, name)) = pending.take() {
                    files.push(SmapFile {
                        id,
                        name,
                        facade: line.to_owned(),
                    });
                }
            } else if section == "lines" {
                ranges.push(parse_range(line)?);
            }
        }
        Ok(Smap { files, ranges })
    }

    /// The file id and the source line of an output line of the class.
    fn map(&self, output: u32) -> Option<(u32, u32)> {
        self.ranges
            .iter()
            .find(|range| output >= range.output && output < range.output + range.count)
            .map(|range| (range.file, range.input + (output - range.output)))
    }

    /// The name and the facade of a file of the source map.
    fn file(&self, id: u32) -> Result<(&str, &str), String> {
        self.files
            .iter()
            .find(|file| file.id == id)
            .map(|file| (file.name.as_str(), file.facade.as_str()))
            .ok_or_else(|| format!("the file {id} of a source map is not named"))
    }
}

/// One line of the ranges of a `Kotlin` stratum, `input#file,count:output`, where the count is 1 when
/// it is left out. Only the increment 1 of the output is read.
fn parse_range(line: &str) -> Result<SmapRange, String> {
    let malformed = || format!("a range of a source map: {line}");
    let number = |text: &str| text.parse::<u32>().map_err(|_| malformed());
    let (lhs, output) = line.split_once(':').ok_or_else(malformed)?;
    let (input, file_count) = lhs.split_once('#').ok_or_else(malformed)?;
    let (file, count) = file_count.split_once(',').unwrap_or((file_count, "1"));
    let (output, increment) = output.split_once(',').unwrap_or((output, "1"));
    if increment != "1" {
        return Err(malformed());
    }
    Ok(SmapRange {
        input: number(input)?,
        file: number(file)?,
        count: number(count)?,
        output: number(output)?,
    })
}

/// The method `name` with `descriptor` of a class file, with its code and the class's source map.
pub fn load(
    class_bytes: &[u8],
    part: &str,
    name: &str,
    descriptor: &str,
) -> Result<LibraryMethod, String> {
    let class = reader::read_class(class_bytes).map_err(|reason| format!("{part}: {reason}"))?;
    let method = class
        .methods
        .into_iter()
        .find(|method| method.name == name && method.descriptor == descriptor)
        .ok_or_else(|| format!("{part}.{name}{descriptor} is not found"))?;
    let code = method
        .code
        .ok_or_else(|| format!("{part}.{name} has no code"))?;
    let mut smap = Smap::parse(class.source_debug.as_deref().unwrap_or_default())?;
    // A class without a source map maps the method's own lines to its source file, one range from
    // line 0 to the method's last line (`toTypedArray` of `ArraysJVM.kt`: `37,2:74`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/inlineCodegenUtils.kt:getMethodNode
    // Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/codegen/inline/SMAP.kt:identityMapping
    if class.source_debug.is_none()
        && let Some(source_file) = class.source_file.as_deref().filter(|name| !name.is_empty())
        && let Some(last) = code.lines.iter().map(|(_, line)| *line).max()
    {
        smap = Smap {
            files: vec![SmapFile {
                id: 1,
                name: source_file.to_owned(),
                facade: part.to_owned(),
            }],
            ranges: vec![SmapRange {
                input: 0,
                file: 1,
                count: last + 1,
                output: 0,
            }],
        };
    }
    let inline_only = method
        .visible_annotations
        .iter()
        .chain(&method.invisible_annotations)
        .any(|annotation| annotation.descriptor == "Lkotlin/internal/InlineOnly;");
    Ok(LibraryMethod {
        code,
        smap,
        inline_only,
    })
}

/// A copy, for an inline body, of a library anonymous class that takes the lambda of the call
/// (`ComparisonsKt__ComparisonsKt$compareByDescending$1(selector)`). kotlinc copies the class into the
/// caller, named `Owner$method$$inlined$callee$N` and enclosed by the method, and the copy keeps no
/// lambda: the lambda is inlined into the methods that called it.
pub struct InlinedClass<'a> {
    /// The name of the copy, which is set when it is recorded.
    pub name: String,
    /// The library class that is copied.
    pub library: String,
    /// The lambda literal of the call, inlined into the copy's methods. `None` when the call passes a
    /// function value (a parameter of the caller): the copy keeps the value in its field and calls it.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:extractParametersMappingAndPatchConstructor
    pub lambda: Option<Rc<Lambda<'a>>>,
    /// The index of the lambda (or of the function value) among the constructor's parameters.
    pub lambda_index: usize,
    /// The class and method of the caller that the copy is enclosed by, with the method's descriptor.
    pub owner: String,
    pub method: String,
    /// The method the copy's name is built from, when it differs from `method` (a copy inside an inlined lambda's body).
    pub name_method: String,
    /// The JVM enclosing method of the copy when it differs from `method` (a copy made by a property
    /// initializer is enclosed by the constructor).
    pub enclosing: Option<String>,
    pub descriptor: String,
    /// The library function whose body makes the copy (`sortedByDescending`).
    pub callee: String,
    /// The caller's file, whose line is the source of the lambda's body.
    pub file: usize,
    /// The base of the lambda's marker in the caller, and its number among the markers of the base.
    pub marker: String,
    pub number: u32,
    pub names: HashMap<LocalId, String>,
    /// The type parameters of the library function that makes the copy, with the types of the call
    /// (`T` = `String`): kotlinc writes them into the copy's generic signatures.
    pub type_arguments: Vec<(String, Type)>,
    /// The values the lambda captures, which the copy's constructor takes after the library's
    /// parameters and stores in fields (`$prefix$inlined`).
    pub captures: Vec<CapturedValue>,
    /// The `this` of the caller's class, which the lambda captures (`LThermostat;`): the copy keeps it in
    /// `this$0`, after the captured values, and its body reads the caller's `this` through it.
    pub this_capture: Option<String>,
    /// The lambda's value parameter is the element of a `Map.keys` receiver: a platform value class over a primitive,
    /// whose property reads are checked first (`box-impl; checkNotNull`; see `Code::platform_value_locals`).
    pub platform_value: bool,
}

/// A local that the lambda of an inlined copy captures: the copy's field, its descriptor, and the local.
pub struct CapturedValue {
    pub id: LocalId,
    pub field: String,
    pub descriptor: String,
    /// The declared type of a shared `var`, whose cell's `element` the copy reads with a `checkcast`.
    pub shared_type: Option<Type>,
}

/// Whether an internal class name is an anonymous class of a library (`Outer$1`, `Outer$f$2`).
fn is_anonymous(internal: &str) -> bool {
    internal
        .rsplit_once('$')
        .is_some_and(|(_, number)| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether a call's receiver is the `keys` of a Java map (`HashMap`, `LinkedHashMap`): the element of such a receiver
/// is a platform type, so a value class that a comparator's selector takes from it is checked before its property is read
/// (derived from kotlinc output, fixture `valsel15u43c1`: `counts.keys.sortedBy { it.raw }` writes `box-impl;
/// checkNotNull` in the copy's `compare`, where `keys` of a `Set<UserId>` local writes nothing).
/// A call whose result keeps the element type of its receiver (`List<T>` of `Iterable<T>.sortedBy`) keeps the platform
/// element: `counts.keys.sortedBy { it.raw }.map { it.raw }` checks the `it` of `map` as the `keys` element does
/// (derived from kotlinc output, sweep `s15u39e10a2b`: `box-impl; checkNotNull` before `Long.valueOf` in `main`).
/// Whether the receiver of an inline call is the `entries` of a Java map (`counts.entries.map { it.key.raw }` of a
/// `HashMap` or `LinkedHashMap`): its elements are `MutableEntry<K!, V!>` platform values, whose `key` is checked
/// (`Code::platform_entry_locals`). A Kotlin map's `entries` (`Map`, `MutableMap`) is not one: its `key` is not platform
/// (derived from kotlinc output, probes `target/probe-15u39e10a2b2aaa/pk1`: `a`, `b` no check, `c` `LinkedHashMap` checked).
fn platform_entries_receiver(receiver: Option<&Expr<'_>>) -> bool {
    matches!(receiver, Some(Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch: Some(map),
        ..
    }) if symbol.name == "entries"
        && matches!(map.ty(), Type::Class { id, .. } if id.package.starts_with("java.util")))
}

fn platform_keys_receiver(receiver: Option<&Expr<'_>>) -> bool {
    match receiver {
        Some(Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            dispatch: Some(map),
            ..
        }) => {
            symbol.name == "keys"
                && matches!(map.ty(), Type::Class { id, .. } if id.package.starts_with("java.util"))
        }
        Some(Expr::Call {
            function,
            dispatch,
            extension,
            ..
        }) if matches!(
            function.name.as_str(),
            "sortedBy"
                | "sortedByDescending"
                | "sortedWith"
                | "sorted"
                | "sortedDescending"
                | "filter"
                | "take"
                | "drop"
                | "reversed"
                | "distinct"
                | "toList"
        ) =>
        {
            platform_keys_receiver(extension.as_deref().or(dispatch.as_deref()))
        }
        _ => false,
    }
}

/// The first library slot number of the captured locals read by a copy's constructor call, which no
/// slot of a library body reaches.
const CAPTURE_ALIAS_BASE: u32 = 0x4000_0000;

/// The function argument of a copy's constructor call: the lambda literal of the call (with its lambda), or else the
/// function-typed parameter when the call passes a function value (`countBy(items, key)` with `key` a parameter), which
/// the copy keeps in a field and calls. Derived from kotlinc output (`countBy$$inlined$groupingBy$1` has a `$keySelector`
/// field of `Function1`, and its `keyOf` calls `$keySelector.invoke`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:extractParametersMappingAndPatchConstructor
fn copied_function<'a>(
    args: &[u32],
    lambda_slots: &HashMap<u32, Rc<Lambda<'a>>>,
    descriptor: &str,
) -> Option<(usize, Option<Rc<Lambda<'a>>>)> {
    if let Some(index) = args.iter().position(|slot| lambda_slots.contains_key(slot)) {
        return Some((index, lambda_slots.get(&args[index]).cloned()));
    }
    method_parameters(descriptor)
        .iter()
        .position(|parameter| parameter.starts_with("Lkotlin/jvm/functions/Function"))
        .map(|index| (index, None))
}

/// Replaces `new C(lambda)` for a library anonymous class `C` by `new Copy()`, recording the copy with
/// the lambda, as kotlinc does for an inline body. The argument is dropped with the lambda's load.
#[allow(clippy::too_many_arguments)]
fn copy_captured_lambdas<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    insns: Vec<Insn>,
    lambda_slots: &HashMap<u32, Rc<Lambda<'a>>>,
    type_args: &[Type],
    aliases: &std::cell::RefCell<HashMap<u32, u16>>,
    platform_receiver: bool,
) -> Result<Vec<Insn>, String> {
    let type_arguments: Vec<(String, Type)> = function
        .type_params
        .iter()
        .enumerate()
        .filter_map(|(position, id)| {
            Some((
                facades.type_param_name(*id)?,
                type_args.get(position)?.clone(),
            ))
        })
        .collect();
    let mut out = Vec::with_capacity(insns.len());
    let mut index = 0;
    while index < insns.len() {
        if let (Insn::Type(op::NEW, class), Some(Insn::Op(op::DUP))) =
            (&insns[index], insns.get(index + 1))
            && is_anonymous(class)
        {
            // The arguments of the constructor: plain loads, one of them the lambda.
            let mut end = index + 2;
            let mut args: Vec<u32> = Vec::new();
            while let Some(Insn::Var(op::ALOAD, slot)) = insns.get(end) {
                args.push(*slot as u32);
                end += 1;
            }
            if let Some(Insn::Method(op::INVOKESPECIAL, owner, name, descriptor, _)) =
                insns.get(end)
                && owner == class
                && name == "<init>"
                && let Some((lambda_index, lambda)) =
                    copied_function(&args, lambda_slots, descriptor)
                && method_parameters(descriptor).len() == args.len()
            {
                // A function value (no lambda literal) stays a parameter of the copy, kept in a field.
                let kept_lambda = lambda.is_none();
                let mut kept: String = method_parameters(descriptor)
                    .iter()
                    .enumerate()
                    .filter(|(position, _)| kept_lambda || *position != lambda_index)
                    .map(|(_, parameter)| parameter.as_str())
                    .collect();
                // The locals the lambda captures are read from their slots here and passed after the
                // library's parameters (`extractParametersMappingAndPatchConstructor`).
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:extractParametersMappingAndPatchConstructor
                let mut captures: Vec<CapturedValue> = Vec::new();
                let mut this_capture: Option<String> = None;
                let literal_captures: &[kt_front::fir::Capture] = lambda
                    .as_ref()
                    .map_or(&[], |lambda| lambda.captures.as_slice());
                for capture in literal_captures {
                    if let kt_front::fir::Capture::This = capture {
                        this_capture =
                            Some(format!("L{};", code.this_class.clone().unwrap_or_default()));
                        continue;
                    }
                    let kt_front::fir::Capture::Local {
                        id,
                        name,
                        ty,
                        shared,
                    } = capture
                    else {
                        continue;
                    };
                    let (_, value_descriptor) = code.slots.get(id).cloned().ok_or_else(|| {
                        format!(
                            "{class}: a captured local of a lambda in a copy is not lowered yet (row 15u21a2)"
                        )
                    })?;
                    // A shared `var` is passed as its `Ref` cell (`Ref$ObjectRef`), which the copy's field holds and
                    // whose `element` the copy reads (derived from kotlinc output, `groupingBy`'s copy with `prefix`).
                    let descriptor = if *shared {
                        code::captured_descriptor(ty, true)?
                    } else {
                        value_descriptor
                    };
                    captures.push(CapturedValue {
                        id: *id,
                        field: format!("${name}$inlined"),
                        descriptor,
                        shared_type: shared.then(|| ty.clone()),
                    });
                }
                kept.extend(captures.iter().map(|capture| capture.descriptor.as_str()));
                if let Some(descriptor) = &this_capture {
                    kept.push_str(descriptor);
                }
                // The lambda takes the next marker of its base, as the expansion would.
                let marker = code.marker_base();
                let _ = code.next_lambda_index(facades);
                let (_, number) = code.next_marker();
                let copy = facades.add_inlined(InlinedClass {
                    platform_value: platform_receiver,
                    this_capture: this_capture.clone(),
                    captures: captures
                        .iter()
                        .map(|capture| CapturedValue {
                            id: capture.id,
                            field: capture.field.clone(),
                            descriptor: capture.descriptor.clone(),
                            shared_type: capture.shared_type.clone(),
                        })
                        .collect(),
                    name: String::new(),
                    library: class.clone(),
                    lambda,
                    lambda_index,
                    owner: code.owner.clone(),
                    // A copy made by a property initializer is named after the initializer's prefix and
                    // enclosed by its method (`Thermostat$special$$inlined$observable$1` in `<init>`).
                    method: code
                        .initializer_copy
                        .as_ref()
                        .map_or_else(|| code.function_name.clone(), |(prefix, _)| prefix.clone()),
                    // A copy inside an inlined lambda's body is named after that lambda (`MainKt$main$lambda$1$$inlined$sortedBy$1`),
                    // and still enclosed by the method (`EnclosingMethod: MainKt.main`). Derived from kotlinc output, probe `inlam15u35g2bc`.
                    name_method: code.initializer_copy.as_ref().map_or_else(
                        || {
                            code.lambda_scope.last().map_or_else(
                                || code.function_name.clone(),
                                |(base, _)| base.clone(),
                            )
                        },
                        |(prefix, _)| prefix.clone(),
                    ),
                    enclosing: code
                        .initializer_copy
                        .as_ref()
                        .map(|(_, enclosing)| enclosing.clone())
                        .or_else(|| code.enclosing_method.clone()),
                    // A copy in a static initializer is enclosed by `<clinit>`, whose descriptor is `()V`
                    // (derived from kotlinc output: `Config$special$$inlined$vetoable$1`, probe `c1`).
                    descriptor: match code.initializer_copy.as_ref() {
                        Some((_, enclosing)) if enclosing == "<clinit>" => "()V".to_owned(),
                        _ => code.function_descriptor.clone(),
                    },
                    callee: function.name.clone(),
                    file: code.file,
                    names: code.names.clone(),
                    marker,
                    number,
                    type_arguments: type_arguments.clone(),
                });
                out.push(Insn::Type(op::NEW, copy.clone()));
                out.push(Insn::Op(op::DUP));
                for (position, slot) in args.iter().enumerate() {
                    if kept_lambda || position != lambda_index {
                        out.push(Insn::Var(op::ALOAD, *slot as i32));
                    }
                }
                // A captured local is read from its slot of the caller through an alias: a number of the
                // library's body that no body local has, so it is not confused with the lambda's slots.
                for capture in &captures {
                    let slot = code.slots[&capture.id].0;
                    let alias = CAPTURE_ALIAS_BASE
                        + aliases
                            .borrow()
                            .keys()
                            .filter(|key| **key >= CAPTURE_ALIAS_BASE)
                            .count() as u32;
                    aliases.borrow_mut().insert(alias, slot);
                    out.push(Insn::Var(
                        code::load_opcode(&capture.descriptor),
                        alias as i32,
                    ));
                }
                // The caller's `this` is read through an alias of its slot 0 (derived from kotlinc output:
                // `observable`'s copy in a property initializer gets `aload_0` of the constructor).
                if this_capture.is_some() {
                    let alias = CAPTURE_ALIAS_BASE
                        + aliases
                            .borrow()
                            .keys()
                            .filter(|key| **key >= CAPTURE_ALIAS_BASE)
                            .count() as u32;
                    aliases.borrow_mut().insert(alias, 0);
                    out.push(Insn::Var(op::ALOAD, alias as i32));
                }
                out.push(Insn::Method(
                    op::INVOKESPECIAL,
                    copy,
                    "<init>".to_owned(),
                    format!("({kept})V"),
                    false,
                ));
                index = end + 1;
                continue;
            }
        }
        out.push(insns[index].clone());
        index += 1;
    }
    Ok(out)
}

/// The class file of a copy recorded by `copy_captured_lambdas`: the library class without its lambda
/// field and constructor argument, whose method calls the lambda with its body inlined. Its source map
/// keeps the library's file and adds the caller's, whose lines of the body are virtual lines after the
/// library's.
pub fn inlined_class<'a>(
    facades: &Module<'a>,
    class: &InlinedClass<'a>,
) -> Result<kt_asm::tree::ClassNode, String> {
    let library_class = facades.library_class(&class.library)?;
    if !library_class
        .methods
        .iter()
        .any(|method| method.name != "<init>")
    {
        return Err(format!("{} has no method to copy", class.library));
    }
    let source = library_class.source_debug.clone().unwrap_or_default();
    let (head, _) = source
        .split_once("*L\n")
        .ok_or_else(|| format!("{} has no source map", class.library))?;
    let range = source
        .lines()
        .find_map(|line| line.strip_prefix("1#1,"))
        .and_then(|rest| rest.split(':').next())
        .and_then(|count| count.parse::<u32>().ok())
        .ok_or_else(|| format!("{} has no range of its file", class.library))?;
    let caller = facades.file_name(class.file);
    let caller_facade = class.owner.clone();
    // The lambda's body lines map to the virtual lines after the library's: from the body's first
    // line, over its lines (`5,2:74` for a body on lines 5 and 6, derived from kotlinc output).
    // A function value has no body in the caller: its copy keeps the library's source map and lines.
    let (body_first, body_last) = match class
        .lambda
        .as_deref()
        .map(|lambda| (&*lambda.body, lambda))
    {
        Some((
            kt_front::fir::Expr::Block {
                statements,
                end_line,
                ..
            },
            lambda,
        )) => match statements.first() {
            Some(kt_front::fir::Statement::Expr(first)) if *end_line >= first.line() => {
                // The range ends at the closing brace when the lambda returns `Unit` (its implicit `return` is on
                // the brace line, whatever the last statement's type: `history.add(..)` in an `observable` is
                // a `Boolean` coerced to `Unit`), and at the last statement otherwise (a `vetoable` returns the
                // last statement's value). Derived from kotlinc output: `46,2:74` for `observable` with a
                // non-`Unit` last statement and `}` on line 47 (sweep `e01`, probes `probe15u41k5` O1 to O12);
                // `45:74` for `vetoable` with `}` on line 46 (O9), `50,2:74` for two statements and `}` on 52 (O10).
                let returns_unit = matches!(
                    &lambda.return_type,
                    kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Unit"
                );
                let last = match statements.last() {
                    Some(kt_front::fir::Statement::Expr(last)) if !returns_unit => last.line(),
                    _ => *end_line,
                };
                (first.line(), last)
            }
            _ => (lambda.line, lambda.line),
        },
        Some((_, lambda)) => (lambda.line, lambda.line),
        None => (0, 0),
    };
    let body_count = body_last - body_first + 1;
    let body_range = if body_count == 1 {
        format!("{body_first}#2")
    } else {
        format!("{body_first}#2,{body_count}")
    };
    // The copy of a function value is the library's class as it is: its source map is the library's.
    let debug = if class.lambda.is_some() {
        format!(
            "{head}+ 2 {caller}\n{caller_facade}\n*L\n1#1,{range}:1\n{body_range}:{}\n*E\n",
            range + 1
        )
    } else {
        source.clone()
    };

    let constructor_library = library_class
        .methods
        .iter()
        .find(|method| method.name == "<init>")
        .ok_or_else(|| format!("{} has no constructor", class.library))?;
    let parameters = method_parameters(&constructor_library.descriptor);
    let lambda_descriptor = parameters
        .get(class.lambda_index)
        .ok_or_else(|| format!("{}: the lambda is not a parameter", class.library))?
        .clone();
    let lambda_field = library_class
        .fields
        .iter()
        .find(|field| field.descriptor == lambda_descriptor)
        .ok_or_else(|| format!("{}: the lambda has no field", class.library))?
        .name
        .clone();
    // The copy's fields have the descriptors of the captured values, without the library's generic
    // signatures.
    // A function value stays in its field, a lambda literal's field is dropped (its body is inlined).
    let kept_lambda = class.lambda.is_none();
    let mut fields: Vec<kt_asm::tree::FieldNode> = library_class
        .fields
        .iter()
        .filter(|field| kept_lambda || field.name != lambda_field)
        .map(|field| kt_asm::tree::FieldNode {
            signature: None,
            ..field.clone()
        })
        .collect();
    let mut kept: Vec<(usize, String)> = parameters
        .iter()
        .enumerate()
        .filter(|(position, _)| kept_lambda || *position != class.lambda_index)
        .map(|(position, descriptor)| (position, descriptor.clone()))
        .collect();
    // The superclass's constructor call that the library's constructor makes with some of its parameters
    // (`ObservableProperty(initialValue)`): the copy makes the same call with the same values, and those
    // parameters are not stored in fields (derived from kotlinc output: `observable`'s copy).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:extractParametersMappingAndPatchConstructor
    let super_call = super_constructor_call(constructor_library, &parameters)?;
    let super_positions: Vec<usize> = super_call
        .as_ref()
        .map(|(_, _, positions)| positions.clone())
        .unwrap_or_default();
    let stored = kept
        .iter()
        .filter(|(position, _)| !super_positions.contains(position))
        .count();
    if stored != fields.len() {
        return Err(format!(
            "{}: the captured values have no fields",
            class.library
        ));
    }
    // The copy's constructor stores the values it keeps, as kotlinc writes them, without lines.
    let mut init = Code::default();
    let start = init.new_label();
    init.mark(start);
    init.this_local(&class.name, start);
    let mut kept_slots = Vec::new();
    let mut slot_of = 1u32;
    let mut slots_of_parameters = Vec::new();
    for descriptor in &parameters {
        slots_of_parameters.push(slot_of);
        slot_of += Kind::width(descriptor);
    }
    for (position, descriptor) in &kept {
        let name = constructor_library
            .code
            .as_ref()
            .and_then(|code| {
                code.locals
                    .iter()
                    .find(|local| {
                        local.index as u32 == slots_of_parameters[*position] && local.start == 0
                    })
                    .map(|local| local.name.clone())
            })
            .unwrap_or_else(|| format!("p{position}"));
        kept_slots.push(init.anonymous_parameter(&name, descriptor, start));
    }
    // The captured values of the lambda follow the library's parameters, unlisted in the table, and
    // are stored in their fields (derived from kotlinc output: `groupingBy`'s copy with `prefix`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:extractParametersMappingAndPatchConstructor
    for capture in &class.captures {
        kept_slots.push(init.unlisted_parameter(&capture.descriptor));
        fields.push(kt_asm::tree::FieldNode {
            access: op::ACC_FINAL | op::ACC_SYNTHETIC,
            name: capture.field.clone(),
            descriptor: capture.descriptor.clone(),
            signature: None,
            constant: None,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
        kept.push((usize::MAX, capture.descriptor.clone()));
    }
    // The caller's `this` that the lambda captures is the last parameter, stored in `this$0` (derived from
    // kotlinc output: `observable`'s copy in a class with a `this`-reading lambda, `(Object, Thermostat)`).
    if let Some(descriptor) = &class.this_capture {
        kept_slots.push(init.unlisted_parameter(descriptor));
        fields.push(kt_asm::tree::FieldNode {
            access: op::ACC_FINAL | op::ACC_SYNTHETIC,
            name: "this$0".to_owned(),
            descriptor: descriptor.clone(),
            signature: None,
            constant: None,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
        kept.push((usize::MAX, descriptor.clone()));
    }
    // The fields are stored first, then the superclass's constructor call with its arguments, as kotlinc
    // writes the copy's constructor (`this$0` is stored before `ObservableProperty.<init>`).
    let mut field = 0;
    for (k, (position, descriptor)) in kept.iter().enumerate() {
        if super_positions.contains(position) {
            continue;
        }
        init.insn(Insn::Var(op::ALOAD, 0));
        init.insn(Insn::Var(
            code::load_opcode(descriptor),
            i32::from(kept_slots[k]),
        ));
        init.insn(Insn::Field(
            op::PUTFIELD,
            class.name.clone(),
            fields[field].name.clone(),
            descriptor.clone(),
        ));
        field += 1;
    }
    // The line of the library constructor's `super()` call starts the call in the copy (derived from
    // kotlinc output: `groupingBy`'s object, line 1732 at the `aload_0` of the call).
    let super_line = super_call_line(constructor_library);
    if let Some((owner, descriptor, positions)) = &super_call {
        if let Some(line) = super_line {
            raw_line(&mut init, line);
        }
        init.insn(Insn::Var(op::ALOAD, 0));
        for position in positions {
            let k = kept
                .iter()
                .position(|(kept_position, _)| kept_position == position)
                .ok_or_else(|| format!("{}: a super argument is not kept", class.library))?;
            init.insn(Insn::Var(
                code::load_opcode(&kept[k].1),
                i32::from(kept_slots[k]),
            ));
        }
        init.insn(Insn::Method(
            op::INVOKESPECIAL,
            owner.clone(),
            "<init>".to_owned(),
            descriptor.clone(),
            false,
        ));
    }
    if super_call.is_none() {
        if let Some(line) = super_line {
            raw_line(&mut init, line);
        }
        init.insn(Insn::Var(op::ALOAD, 0));
        init.insn(Insn::Method(
            op::INVOKESPECIAL,
            "java/lang/Object".to_owned(),
            "<init>".to_owned(),
            "()V".to_owned(),
            false,
        ));
    }
    init.op(op::RETURN);
    let end = init.new_label();
    init.mark(end);
    let kept_descriptor: String = kept
        .iter()
        .map(|(_, descriptor)| descriptor.as_str())
        .collect();
    let constructor = crate::data::method(
        constructor_library.access,
        "<init>",
        format!("({kept_descriptor})V"),
        init,
        end,
        Vec::new(),
        Vec::new(),
    );

    // Every method of the library class is copied, in the library's order (`sourceIterator` and `keyOf`
    // of `groupingBy`'s object): the methods that do not call the lambda are copied as they are.
    let mut copies = Vec::new();
    // The type parameters that a class or a method declares keep their names: only the call's type
    // parameters that the class does not declare are replaced (`sortedByDescending`'s object declares `T`).
    let class_declared = declared_type_parameters(library_class.signature.as_deref());
    let class_arguments = unbound_arguments(&class.type_arguments, &class_declared);
    let class_signature = library_class
        .signature
        .as_deref()
        .map(|signature| substitute_signature(facades, signature, &class_arguments))
        .transpose()?;
    for method in library_class
        .methods
        .iter()
        .filter(|method| method.name != "<init>")
    {
        let library_code = method
            .code
            .as_ref()
            .ok_or_else(|| format!("{}.{} has no code", class.library, method.name))?;
        let first_line = library_code
            .lines
            .first()
            .map(|(_, line)| *line)
            .ok_or_else(|| format!("{}.{} has no lines", class.library, method.name))?;
        let mut code = Code::default();
        code.owner = class.owner.clone();
        code.function_name = class.method.clone();
        code.function_descriptor = class.descriptor.clone();
        code.file = class.file;
        code.names = class.names.clone();
        // The captured values of the lambda are read from the copy's fields (`this.$prefix$inlined`).
        for capture in &class.captures {
            code.captured_fields.insert(
                capture.id,
                (capture.field.clone(), capture.descriptor.clone()),
            );
            if let Some(ty) = &capture.shared_type {
                code.captured_types.insert(capture.id, ty.clone());
            }
        }
        code.marker_scope = vec![class.marker.clone()];
        // The caller's `this` is read through the copy's `this$0` (`aload_0; getfield this$0`).
        if let Some(descriptor) = &class.this_capture {
            code.outer_field = Some((
                descriptor[1..descriptor.len() - 1].to_owned(),
                "this$0".to_owned(),
                descriptor.clone(),
            ));
        }
        code.line_map = class.lambda.is_some().then_some((body_first, range + 1));
        let start = code.new_label();
        code.mark(start);
        code.this_local(&class.name, start);
        for (index, descriptor) in method_parameters(&method.descriptor).iter().enumerate() {
            let slot = index as u32 + 1;
            let name = library_code
                .locals
                .iter()
                .find(|local| local.index as u32 == slot && local.start == 0)
                .map_or_else(|| format!("p{index}"), |local| local.name.clone());
            code.anonymous_parameter(&name, descriptor, start);
        }
        let insns = &library_code.insns;
        // The values that the walk keeps on the stack under a call: the kept fields, then the results.
        let mut below_count = 0usize;
        // Whether a lambda's body was inlined: its line is restored at the return (derived from kotlinc output).
        let mut inlined = false;
        // The locals that hold a kept field's value (the store is left out, the value stays on the stack), and
        // the locals that hold the lambda.
        let mut stacked: HashSet<u32> = HashSet::new();
        let mut lambda_locals: HashSet<u32> = HashSet::new();
        // The library's labels and locals in the copy: a jump keeps its target, a store of the body
        // (`previousCompare`) gets the next free slot of the copy and the name of the library's table.
        let mut labels: HashMap<usize, usize> = HashMap::new();
        let mut slots: HashMap<u32, u16> = HashMap::new();
        let parameter_slots: u32 = 1 + method_parameters(&method.descriptor)
            .iter()
            .map(|descriptor| Kind::width(descriptor))
            .sum::<u32>();
        // The line of the library's statement at the current place: a lambda's inlined body restores it
        // (derived from kotlinc output: `thenByDescending`'s object restores line 170 after each call).
        let mut current_line = first_line;
        let mut started = false;
        let lines_at: HashMap<usize, u32> = library_code.lines.iter().copied().collect();
        let mut index = 0;
        while index < insns.len() {
            match (&insns[index], insns.get(index + 1), insns.get(index + 2)) {
                // A label of the body keeps its place; a line that starts here is written when it changes
                // (derived from kotlinc output: `thenByDescending`'s object, line 170 at `iload_3` after `istore_3`).
                (Insn::Label(label), _, _) => {
                    let mapped = copy_label(&mut code, &mut labels, *label);
                    code.mark(mapped);
                    if let Some(&line) = lines_at.get(label)
                        // A copy of a function value inlines no body, so each of the library's line entries is kept.
                        && (!started || line != current_line || kept_lambda)
                    {
                        raw_line(&mut code, line);
                        current_line = line;
                        started = true;
                    }
                    index += 1
                }
                // A function value's field is read as it is, and its call is copied as the library makes it
                // (`this.$keySelector` then `invoke`; the value is not inlined). Derived from kotlinc output:
                // `countBy$$inlined$groupingBy$1.keyOf` and `sortByKey$$inlined$sortedBy$1.compare`.
                // A store of the field's value into a temporary, which the library's table does not name
                // (`compare`'s `astore_3`): the copy's temporary is unnamed too.
                (
                    Insn::Var(op::ALOAD, 0),
                    Some(Insn::Field(op::GETFIELD, _, field, _)),
                    Some(Insn::Var(op::ASTORE, slot)),
                ) if *field == lambda_field && kept_lambda => {
                    code.insn(Insn::Var(op::ALOAD, 0));
                    code.insn(Insn::Field(
                        op::GETFIELD,
                        class.name.clone(),
                        field.clone(),
                        lambda_descriptor.clone(),
                    ));
                    let mapped = match slots.get(&(*slot as u32)) {
                        Some(mapped) => *mapped,
                        None => {
                            let mapped = code.temporary(&lambda_descriptor);
                            slots.insert(*slot as u32, mapped);
                            mapped
                        }
                    };
                    code.insn(Insn::Var(op::ASTORE, i32::from(mapped)));
                    index += 3;
                }
                (Insn::Var(op::ALOAD, 0), Some(Insn::Field(op::GETFIELD, _, field, _)), _)
                    if *field == lambda_field && kept_lambda =>
                {
                    code.insn(Insn::Var(op::ALOAD, 0));
                    code.insn(Insn::Field(
                        op::GETFIELD,
                        class.name.clone(),
                        field.clone(),
                        lambda_descriptor.clone(),
                    ));
                    index += 2;
                }
                // The lambda's field, invoked in place: `this.$keySelector.invoke(element)`.
                (Insn::Var(op::ALOAD, 0), Some(Insn::Field(op::GETFIELD, _, field, _)), _)
                    if *field == lambda_field && lambda_arguments(insns, index + 2).is_some() =>
                {
                    let lambda = class.lambda.as_ref().ok_or_else(|| {
                        format!("{}: a function value is not lowered yet", class.library)
                    })?;
                    let (loads, invoke) = lambda_arguments(insns, index + 2).ok_or_else(|| {
                        format!("{}: a lambda call is not lowered yet", class.library)
                    })?;
                    let arguments: Vec<u32> = loads.iter().map(|(_, slot)| *slot).collect();
                    // The unused reference parameters of the lambda are not loaded (derived from kotlinc output).
                    let elided =
                        unused_reference_parameters(lambda, &class.names, method, &arguments)?;
                    for (position, (opcode, argument)) in loads.iter().enumerate() {
                        if elided.get(position).copied().unwrap_or(false) {
                            continue;
                        }
                        code.insn(Insn::Var(
                            *opcode,
                            copy_slot(&slots, parameter_slots, *argument as i32)?,
                        ));
                    }
                    code.elide_unused_reference = elided;
                    let below = vec![Kind::A; below_count];
                    code.marker_counts
                        .insert(class.marker.clone(), class.number - 1);
                    // A `Unit` lambda whose value the library pops (`afterChange`'s `invoke; pop`) leaves no
                    // value: the pop is the library's, and it is consumed with the call.
                    // Derived from kotlinc output: `observable`'s copy has no `Unit` nor `pop` after the body.
                    let unit_popped = is_unit_result(lambda)
                        && matches!(insns.get(invoke + 1), Some(Insn::Op(op::POP)));
                    let following = if unit_popped {
                        &insns[invoke + 1..invoke + 2]
                    } else {
                        unboxed_result(insns, invoke)
                    };
                    code.platform_selector = class.platform_value;
                    let consumed = inline_lambda(
                        &mut code,
                        facades,
                        lambda,
                        &class.callee,
                        &below,
                        following,
                        LambdaHints {
                            declared_result: None,
                            invoke_line: None,
                            source: None,
                            param_sources: Vec::new(),
                            expected: None,
                            alias: None,
                            box_in_scope: false,
                            erased_return: false,
                            accumulator: false,
                            call_line: None,
                            fake_line: None,
                            inline_only: false,
                            extension: false,
                            erased_join: false,
                            body_start: false,
                            body_same_line: true,
                            reused: Vec::new(),
                        },
                    )?;
                    code.elide_unused_reference = Vec::new();
                    below_count += 1;
                    raw_line(&mut code, current_line);
                    inlined = true;
                    index = invoke + 1 + consumed;
                }
                // A kept field read in place: `this.$this_groupingBy` (sourceIterator).
                (
                    Insn::Var(op::ALOAD, 0),
                    Some(Insn::Field(op::GETFIELD, _, field, descriptor)),
                    next,
                ) if *field != lambda_field && !matches!(next, Some(Insn::Var(op::ASTORE, _))) => {
                    code.insn(Insn::Var(op::ALOAD, 0));
                    code.insn(Insn::Field(
                        op::GETFIELD,
                        class.name.clone(),
                        field.clone(),
                        descriptor.clone(),
                    ));
                    index += 2;
                }
                (
                    Insn::Var(op::ALOAD, 0),
                    Some(Insn::Field(op::GETFIELD, _, field, descriptor)),
                    Some(Insn::Var(op::ASTORE, slot)),
                ) => {
                    if *field == lambda_field {
                        lambda_locals.insert(*slot as u32);
                    } else {
                        code.insn(Insn::Var(op::ALOAD, 0));
                        code.insn(Insn::Field(
                            op::GETFIELD,
                            class.name.clone(),
                            field.clone(),
                            descriptor.clone(),
                        ));
                        stacked.insert(*slot as u32);
                        below_count += 1;
                    }
                    index += 3;
                }
                (Insn::Var(op::ALOAD, slot), _, _) if stacked.contains(&(*slot as u32)) => {
                    index += 1
                }
                (Insn::Var(op::ALOAD, slot), _, _) if lambda_locals.contains(&(*slot as u32)) => {
                    match lambda_arguments(insns, index + 1) {
                        Some((loads, invoke)) => {
                            let lambda = class.lambda.as_ref().ok_or_else(|| {
                                format!("{}: a function value is not lowered yet", class.library)
                            })?;
                            for (opcode, argument) in &loads {
                                code.insn(Insn::Var(
                                    *opcode,
                                    copy_slot(&slots, parameter_slots, *argument as i32)?,
                                ));
                            }
                            let below = vec![Kind::A; below_count];
                            // Every call invokes the one lambda, which has one number in its markers.
                            code.marker_counts
                                .insert(class.marker.clone(), class.number - 1);
                            let following = unboxed_result(insns, invoke);
                            code.platform_selector = class.platform_value;
                            let consumed = inline_lambda(
                                &mut code,
                                facades,
                                lambda,
                                &class.callee,
                                &below,
                                following,
                                LambdaHints {
                                    declared_result: None,
                                    invoke_line: None,
                                    source: None,
                                    param_sources: Vec::new(),
                                    expected: None,
                                    alias: None,
                                    box_in_scope: true,
                                    erased_return: loads
                                        .iter()
                                        .any(|(opcode, _)| *opcode != op::ALOAD),
                                    accumulator: false,
                                    call_line: None,
                                    fake_line: None,
                                    inline_only: false,
                                    extension: false,
                                    erased_join: false,
                                    body_start: false,
                                    body_same_line: true,
                                    reused: Vec::new(),
                                },
                            )?;
                            below_count += 1;
                            inlined = true;
                            raw_line(&mut code, current_line);
                            index = invoke + 1 + consumed;
                        }
                        None => index += 1,
                    }
                }
                // A local of the body: loaded from its slot of the copy.
                (Insn::Var(opcode, slot), _, _) if (op::ILOAD..=op::ALOAD).contains(opcode) => {
                    let mapped = copy_slot(&slots, parameter_slots, *slot)?;
                    code.insn(Insn::Var(*opcode, mapped));
                    index += 1;
                }
                // A store of the body (`previousCompare`): the next free slot of the copy, named as the
                // library's table names it, from the end of the store.
                // Derived from kotlinc output (`thenByDescending`'s object: `istore_3` is `previousCompare`
                // in slot 3, its table entry runs from the store to the method's end).
                (Insn::Var(opcode, slot), next, _)
                    if (op::ISTORE..=op::ASTORE).contains(opcode) =>
                {
                    let next_label = match next {
                        Some(Insn::Label(label)) => Some(*label),
                        _ => None,
                    };
                    let entry = library_code
                        .locals
                        .iter()
                        .find(|local| local.index == *slot && Some(local.start) == next_label)
                        .ok_or_else(|| {
                            format!(
                                "{}.{}: a local of the copy has no name (row 15u33)",
                                class.library, method.name
                            )
                        })?;
                    let (name, descriptor) = (entry.name.clone(), entry.descriptor.clone());
                    let mapped = match slots.get(&(*slot as u32)) {
                        Some(mapped) => *mapped,
                        None => {
                            let mapped = code.temporary(&descriptor);
                            slots.insert(*slot as u32, mapped);
                            mapped
                        }
                    };
                    code.insn(Insn::Var(*opcode, i32::from(mapped)));
                    let start = code.here();
                    code.name_local(&name, &descriptor, mapped, start);
                    index += 1;
                }
                (Insn::Jump(opcode, target), _, _) => {
                    let mapped = copy_label(&mut code, &mut labels, *target);
                    code.insn(Insn::Jump(*opcode, mapped));
                    index += 1;
                }
                (Insn::Type(op::CHECKCAST, owner), _, _) => {
                    code.insn(Insn::Type(op::CHECKCAST, owner.clone()));
                    index += 1;
                }
                (Insn::Method(opcode, owner, name, descriptor, interface), _, _) => {
                    // A call of the library class's own method (the bridge `keyOf(Object)` calls `keyOf(char)`) is a
                    // call of the copy's method, as kotlinc's copy has it (derived from kotlinc output, probe `c1`).
                    let owner = if *owner == class.library && *opcode == op::INVOKEVIRTUAL {
                        class.name.clone()
                    } else {
                        owner.clone()
                    };
                    code.insn(Insn::Method(
                        *opcode,
                        owner,
                        name.clone(),
                        descriptor.clone(),
                        *interface,
                    ));
                    index += 1;
                }
                (Insn::Op(opcode @ (op::IRETURN | op::ARETURN | op::RETURN)), _, _) => {
                    if inlined {
                        raw_line(&mut code, current_line);
                    }
                    code.op(*opcode);
                    index += 1;
                }
                // An instruction without operand or with a constant, copied as it is (`afterChange`'s
                // `ldc "property"` and `return`).
                (Insn::Op(opcode), _, _) => {
                    code.op(*opcode);
                    index += 1;
                }
                (Insn::Ldc(constant), _, _) => {
                    code.insn(Insn::Ldc(constant.clone()));
                    index += 1;
                }
                (Insn::IntOp(opcode, operand), _, _) => {
                    code.insn(Insn::IntOp(*opcode, *operand));
                    index += 1;
                }
                (other, _, _) => {
                    return Err(format!(
                        "{}: the copy of {other:?} is not lowered yet (row 15u33)",
                        class.library
                    ));
                }
            }
        }
        let end = code.new_label();
        code.mark(end);
        let mut compare = crate::data::method(
            method.access,
            &method.name,
            method.descriptor.clone(),
            code,
            end,
            Vec::new(),
            Vec::new(),
        );
        let mut declared = class_declared.clone();
        declared.extend(declared_type_parameters(method.signature.as_deref()));
        let arguments = unbound_arguments(&class.type_arguments, &declared);
        compare.signature = method
            .signature
            .as_deref()
            .map(|signature| substitute_signature(facades, signature, &arguments))
            .transpose()?;
        copies.push(compare);
    }

    Ok(kt_asm::tree::ClassNode {
        version: library_class.version,
        access: library_class.access,
        name: class.name.clone(),
        signature: class_signature,
        super_name: library_class.super_name.clone(),
        interfaces: library_class.interfaces.clone(),
        source_file: library_class.source_file.clone(),
        // The copy's fields are made before its methods, as kotlinc's regeneration does it.
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:generateConstructorAndFields
        copy_order: true,
        header_outer: library_class.outer.clone(),
        source_debug: Some(debug.clone()),
        outer: Some((
            class.owner.clone(),
            Some((
                class
                    .enclosing
                    .clone()
                    .unwrap_or_else(|| class.method.clone()),
                class.descriptor.clone(),
            )),
        )),
        inner_classes: vec![kt_asm::tree::InnerClassNode {
            name: class.name.clone(),
            outer: None,
            inner: None,
            access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
        }],
        visible_annotations: vec![copied_metadata(&library_class, &class.library)],
        invisible_annotations: vec![kt_asm::tree::AnnotationNode {
            descriptor: "Lkotlin/jvm/internal/SourceDebugExtension;".to_owned(),
            values: vec![(
                "value".to_owned(),
                kt_asm::annotation::AnnotationValue::Array(vec![
                    kt_asm::annotation::AnnotationValue::String(debug),
                ]),
            )],
        }],
        fields,
        methods: std::iter::once(constructor).chain(copies).collect(),
    })
}

/// The arguments of a call of a lambda's `invoke` at `start`: the slots that its loads push, and the
/// index of the call. A call of the `FunctionN` interface takes `N` loads.
/// The arguments of a lambda's `invoke` at `start` as loads (opcode, slot), and the index of the call. Either the
/// loads of the reference arguments, or one primitive load that the library boxes with `valueOf` before the call
/// (`keyOf(char)` of `CharSequence.groupingBy`: `iload_1; Character.valueOf; invoke`). The inlined lambda takes the
/// primitive itself, as kotlinc's copy does (derived from kotlinc output, probe `c1`), so the box is left out.
fn lambda_arguments(insns: &[Insn], start: usize) -> Option<(Vec<(i32, u32)>, usize)> {
    if let Some((arguments, invoke)) = invoke_arguments(insns, start) {
        return Some((
            arguments
                .into_iter()
                .map(|slot| (op::ALOAD, slot))
                .collect(),
            invoke,
        ));
    }
    let Some(Insn::Var(opcode @ (op::ILOAD | op::LLOAD | op::FLOAD | op::DLOAD), slot)) =
        insns.get(start)
    else {
        return None;
    };
    let Some(Insn::Method(op::INVOKESTATIC, owner, name, descriptor, _)) = insns.get(start + 1)
    else {
        return None;
    };
    let wrapper = matches!(
        owner.as_str(),
        "java/lang/Character"
            | "java/lang/Integer"
            | "java/lang/Long"
            | "java/lang/Double"
            | "java/lang/Float"
            | "java/lang/Boolean"
            | "java/lang/Byte"
            | "java/lang/Short"
    );
    let primitive = match descriptor.as_str() {
        "(C)Ljava/lang/Character;"
        | "(Z)Ljava/lang/Boolean;"
        | "(B)Ljava/lang/Byte;"
        | "(S)Ljava/lang/Short;"
        | "(I)Ljava/lang/Integer;" => op::ILOAD,
        "(J)Ljava/lang/Long;" => op::LLOAD,
        "(F)Ljava/lang/Float;" => op::FLOAD,
        "(D)Ljava/lang/Double;" => op::DLOAD,
        _ => return None,
    };
    if !wrapper || name != "valueOf" || primitive != *opcode {
        return None;
    }
    match insns.get(start + 2) {
        Some(Insn::Method(op::INVOKEINTERFACE, owner, name, _, _))
            if name == "invoke" && owner == "kotlin/jvm/functions/Function1" =>
        {
            Some((vec![(*opcode, *slot as u32)], start + 2))
        }
        _ => None,
    }
}

/// Whether the `Integer.valueOf` at `box_at` boxes the `Int` parameter of the lambda that the copy
/// invokes next: the arguments after it are loads, then `invoke` of the lambda's `FunctionN`, and the
/// boxed one is the `Int` parameter at `arity - 1 - after`. Labels between them are passed over.
fn boxed_lambda_argument(insns: &[Insn], box_at: usize, lambda: &Lambda<'_>) -> bool {
    let Ok((params, _)) = lambda::function_types(&lambda.ty) else {
        return false;
    };
    let arity = params.len();
    let mut at = box_at + 1;
    let mut after = 0;
    loop {
        match insns.get(at) {
            Some(Insn::Label(_)) => at += 1,
            Some(Insn::Var(op::ALOAD, _)) => {
                after += 1;
                at += 1;
            }
            // A primitive argument may be boxed by the copy too (`iload; valueOf`): one argument.
            Some(Insn::Var(op::ILOAD, _)) => {
                after += 1;
                at += 1;
                if matches!(
                    insns.get(at),
                    Some(Insn::Method(op::INVOKESTATIC, owner, name, descriptor, _))
                        if owner == "java/lang/Integer" && name == "valueOf" && descriptor == "(I)Ljava/lang/Integer;"
                ) {
                    at += 1;
                }
            }
            _ => break,
        }
    }
    let Some(position) = arity.checked_sub(after + 1) else {
        return false;
    };
    let invokes = matches!(
        insns.get(at),
        Some(Insn::Method(op::INVOKEINTERFACE, owner, name, _, _))
            if name == "invoke" && *owner == format!("kotlin/jvm/functions/Function{arity}")
    );
    arity >= 2
        && invokes
        && code::descriptor(&params[position]).is_ok_and(|descriptor| descriptor == "I")
}

fn invoke_arguments(insns: &[Insn], start: usize) -> Option<(Vec<u32>, usize)> {
    let mut arguments = Vec::new();
    let mut at = start;
    while let Some(Insn::Var(op::ALOAD, slot)) = insns.get(at) {
        arguments.push(*slot as u32);
        at += 1;
    }
    match insns.get(at) {
        Some(Insn::Method(op::INVOKEINTERFACE, owner, name, _, _))
            if name == "invoke"
                && !arguments.is_empty()
                && *owner == format!("kotlin/jvm/functions/Function{}", arguments.len()) =>
        {
            Some((arguments, at))
        }
        _ => None,
    }
}

/// The instructions after a lambda's `invoke` at `invoke` that unbox its result (`checkcast Integer;
/// intValue`, or `checkcast Number; intValue` of a generic result): the inlined body's primitive is the
/// value as it is (derived from kotlinc output: `thenComparator`'s copy). Other instructions are not given.
fn unboxed_result(insns: &[Insn], invoke: usize) -> &[Insn] {
    match (insns.get(invoke + 1), insns.get(invoke + 2)) {
        (
            Some(Insn::Type(op::CHECKCAST, cast)),
            Some(Insn::Method(op::INVOKEVIRTUAL, owner, name, _, _)),
        ) if owner == cast
            && matches!(
                name.as_str(),
                "intValue"
                    | "longValue"
                    | "doubleValue"
                    | "floatValue"
                    | "booleanValue"
                    | "charValue"
            ) =>
        {
            &insns[invoke + 1..invoke + 3]
        }
        _ => &[],
    }
}

/// Whether the value that a `return` returns is a lambda's `invoke`, read as it is, or unboxed after it
/// (`checkcast Number; longValue`: `LongArray.getOrElse` with a `Long` lambda). Derived from kotlinc output
/// (probe `Qk` of row 15u36ac): the body's `return` then has its `nop` as the `invoke` does.
fn lambda_invoke_before_return(before: &[Insn]) -> bool {
    let is_invoke = |insn: Option<&Insn>| {
        matches!(
            insn,
            Some(Insn::Method(op::INVOKEINTERFACE, owner, name, _, _))
                if owner.starts_with("kotlin/jvm/functions/Function") && name == "invoke"
        )
    };
    let mut real = before
        .iter()
        .rev()
        .filter(|insn| !matches!(insn, Insn::Label(_)));
    match real.next() {
        Some(Insn::Method(op::INVOKEVIRTUAL, owner, name, _, _))
            if name.ends_with("Value") && owner.starts_with("java/lang/") =>
        {
            matches!(real.next(), Some(Insn::Type(op::CHECKCAST, cast)) if cast == owner)
                && is_invoke(real.next())
        }
        other => is_invoke(other),
    }
}

/// The label of the copy that a label of the library's body becomes: created at its first use.
fn copy_label(code: &mut Code<'_>, labels: &mut HashMap<usize, usize>, label: usize) -> usize {
    *labels.entry(label).or_insert_with(|| code.new_label())
}

/// The inliner's next local index in a body's own indexes after `insns`: one past its highest local, from
/// `base`. Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/InlineAdapter.java:updateIndex
fn body_end_index(insns: &[Insn], base: u32) -> u32 {
    let mut end = base;
    for insn in insns {
        match insn {
            Insn::Var(opcode, slot) => {
                let width = if matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE) {
                    2
                } else {
                    1
                };
                end = end.max(*slot as u32 + width);
            }
            Insn::Iinc(slot, _) => end = end.max(*slot as u32 + 1),
            _ => {}
        }
    }
    end
}

/// The slot of the copy for a local of the library's body: a parameter keeps its slot, a local the
/// slot its store gave it.
fn copy_slot(slots: &HashMap<u32, u16>, parameter_slots: u32, slot: i32) -> Result<i32, String> {
    let slot = slot as u32;
    if let Some(mapped) = slots.get(&slot) {
        return Ok(i32::from(*mapped));
    }
    if slot < parameter_slots {
        return Ok(slot as i32);
    }
    Err(format!(
        "a local of a library copy is read before it is stored (slot {slot}, row 15u33)"
    ))
}

/// The line of a library constructor's call of `Object.<init>`: the last line that starts at or before
/// the call's instruction.
/// The superclass constructor call of a library constructor that is not `Object`'s: its owner, its
/// descriptor, and the positions of the constructor's parameters that it passes, in order. The call
/// takes `aload_0` and loads of the parameters before it (`ObservableProperty.<init>(initialValue)`).
/// None when the superclass is `Object`, or when the call takes something else.
fn super_constructor_call(
    constructor: &kt_asm::tree::MethodNode,
    parameters: &[String],
) -> Result<Option<(String, String, Vec<usize>)>, String> {
    let Some(code) = constructor.code.as_ref() else {
        return Ok(None);
    };
    let Some(at) = code.insns.iter().position(
        |insn| matches!(insn, Insn::Method(op::INVOKESPECIAL, _, name, _, _) if name == "<init>"),
    ) else {
        return Ok(None);
    };
    let Insn::Method(_, owner, _, descriptor, _) = &code.insns[at] else {
        return Ok(None);
    };
    if owner == "java/lang/Object" {
        return Ok(None);
    }
    let mut loads: Vec<u32> = Vec::new();
    let mut from = at;
    while from > 0 {
        match &code.insns[from - 1] {
            Insn::Var(op::ALOAD, slot) => loads.push(*slot as u32),
            _ => break,
        }
        from -= 1;
    }
    loads.reverse();
    if loads.first() != Some(&0) || loads.len() != method_parameters(descriptor).len() + 1 {
        return Err(format!(
            "{owner}.<init>: a superclass call with other arguments is not lowered yet"
        ));
    }
    let mut slot_of = 1u32;
    let mut slots = Vec::new();
    for parameter in parameters {
        slots.push(slot_of);
        slot_of += Kind::width(parameter);
    }
    let positions = loads[1..]
        .iter()
        .map(|slot| {
            slots
                .iter()
                .position(|s| s == slot)
                .ok_or_else(|| format!("{owner}.<init>: a superclass argument is not a parameter"))
        })
        .collect::<Result<Vec<usize>, String>>()?;
    Ok(Some((owner.clone(), descriptor.clone(), positions)))
}

fn super_call_line(constructor: &kt_asm::tree::MethodNode) -> Option<u32> {
    let code = constructor.code.as_ref()?;
    let call = code.insns.iter().position(
        |insn| matches!(insn, Insn::Method(op::INVOKESPECIAL, _, name, _, _) if name == "<init>"),
    )?;
    code.lines
        .iter()
        .filter_map(|(label, line)| {
            let at = code
                .insns
                .iter()
                .position(|insn| matches!(insn, Insn::Label(l) if l == label))?;
            (at <= call).then_some((at, *line))
        })
        .max_by_key(|(at, _)| *at)
        .map(|(_, line)| line)
}

/// The `kotlin.Metadata` of a copy of a library anonymous object: the library's data (`d1`, `d2`) with
/// the class kind and the class's extra flags, as kotlinc writes it (`groupingBy`'s object, derived
/// from kotlinc output). A lambda's class (synthetic, no data) keeps the synthetic annotation.
/// The field of `anonymousObjectOriginName` in a class's protobuf message (`JvmProtoBuf`).
const ORIGIN_FIELD: u32 = 103;

/// Appends a protobuf varint.
fn varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn copied_metadata(
    library: &kt_asm::tree::ClassNode,
    origin: &str,
) -> kt_asm::tree::AnnotationNode {
    let values = library
        .visible_annotations
        .iter()
        .find(|annotation| annotation.descriptor == "Lkotlin/Metadata;")
        .map(|annotation| &annotation.values);
    let kind = values.and_then(|values| {
        values
            .iter()
            .find_map(|(name, value)| match (name.as_str(), value) {
                ("k", kt_asm::annotation::AnnotationValue::Int(kind)) => Some(*kind),
                _ => None,
            })
    });
    let data = |name: &str| -> Option<Vec<String>> {
        values?
            .iter()
            .find_map(|(key, value)| match (key.as_str(), value) {
                (key, kt_asm::annotation::AnnotationValue::Array(items)) if key == name => items
                    .iter()
                    .map(|item| match item {
                        kt_asm::annotation::AnnotationValue::String(text) => Some(text.clone()),
                        _ => None,
                    })
                    .collect(),
                _ => None,
            })
    };
    match (kind, data("d1"), data("d2")) {
        (Some(1), Some(mut d1), Some(d2)) => {
            // The copy's message ends with the library's module name (field 101), then the origin
            // name of the anonymous object (field 103, `anonymousObjectOriginName`): the string index
            // of the library class in `d2`. Derived from kotlinc output (`groupingBy`'s object).
            if let Some(index) = d2.iter().position(|name| name.as_str() == origin) {
                let mut field = Vec::new();
                varint(&mut field, (ORIGIN_FIELD << 3) as u64);
                varint(&mut field, index as u64);
                if let Some(last) = d1.last_mut() {
                    last.extend(field.iter().map(|byte| char::from(*byte)));
                }
            }
            crate::facade::metadata_annotation(crate::facade::CLASS_KIND, d1, d2)
        }
        _ => crate::facade::synthetic_metadata_annotation(),
    }
}

/// The type parameters that a generic signature declares (`<T:Ljava/lang/Object;>` declares `T`).
fn declared_type_parameters(signature: Option<&str>) -> Vec<String> {
    let Some(rest) = signature.and_then(|signature| signature.strip_prefix('<')) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    let mut name = String::new();
    let mut depth = 0usize;
    // Whether the next characters are a declaration's name, not a bound.
    let mut expecting = true;
    for c in rest.chars() {
        if expecting && depth == 0 {
            match c {
                '>' => break,
                ':' => {
                    if !name.is_empty() {
                        names.push(std::mem::take(&mut name));
                    }
                    expecting = false;
                }
                _ => name.push(c),
            }
            continue;
        }
        match c {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => expecting = true,
            _ => {}
        }
    }
    names
}

/// The call's type arguments whose parameters the signature does not declare.
fn unbound_arguments(arguments: &[(String, Type)], declared: &[String]) -> Vec<(String, Type)> {
    arguments
        .iter()
        .filter(|(name, _)| !declared.contains(name))
        .cloned()
        .collect()
}

/// The type parameters that a type mentions, with their names in the caller: a type argument of the
/// copy's signature that is itself generic in the caller's type parameters (`Pair<T, Int>` in `countBy<T>`).
fn caller_scope(
    facades: &Module<'_>,
    ty: &Type,
) -> Result<Vec<(kt_front::types::TypeParamId, String)>, String> {
    fn collect(
        facades: &Module<'_>,
        ty: &Type,
        scope: &mut Vec<(kt_front::types::TypeParamId, String)>,
    ) -> Result<(), String> {
        match ty {
            Type::Param { id, .. } => {
                if !scope.iter().any(|(param, _)| param == id) {
                    let name = facades
                        .type_param_name(*id)
                        .ok_or_else(|| format!("a type parameter of {ty:?} has no name"))?;
                    scope.push((*id, name));
                }
            }
            Type::Class { args, .. } => {
                for argument in args {
                    if let kt_front::types::TypeArg::Type(_, argument) = argument {
                        collect(facades, argument, scope)?;
                    }
                }
            }
            Type::Flexible(lower, upper) => {
                collect(facades, lower, scope)?;
                collect(facades, upper, scope)?;
            }
            Type::Error => {}
        }
        Ok(())
    }
    let mut scope = Vec::new();
    collect(facades, ty, &mut scope)?;
    Ok(scope)
}

/// A generic signature with the type parameters of the call replaced by their types (`TT;` becomes
/// `Ljava/lang/String;`), as kotlinc writes the signatures of a copy. A type parameter of another name
/// keeps its name; a call's type argument that is not a plain class is refused (row 15u21).
fn substitute_signature(
    facades: &Module<'_>,
    signature: &str,
    arguments: &[(String, Type)],
) -> Result<String, String> {
    let mut out = String::with_capacity(signature.len());
    let chars: Vec<char> = signature.chars().collect();
    let mut index = 0;
    // Whether the next character starts a type (after `(`, `)`, `<`, `;`, `+`, `-`, `*`, `[`, `>`-free).
    let mut at_type = true;
    while index < chars.len() {
        let c = chars[index];
        if at_type && c == 'T' {
            let end = chars[index..]
                .iter()
                .position(|c| *c == ';')
                .map(|offset| index + offset)
                .ok_or_else(|| format!("{signature}: a type variable without `;`"))?;
            let name: String = chars[index + 1..end].iter().collect();
            match arguments.iter().find(|(parameter, _)| *parameter == name) {
                // A type parameter of the caller is kept as a type variable of the copy's signature
                // (`Grouping<TT;TK;>` in `countBy<T, K>`'s copy), derived from kotlinc output (probe `p1`).
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform
                // (the object's signatures pass through; the type parameters are the call's, which the call-site
                // regeneration gives. The substitution itself is derived from kotlinc output, not from that file.)
                Some((_, Type::Param { id, .. })) => {
                    let caller = facades.type_param_name(*id).ok_or_else(|| {
                        format!("{signature}: a type parameter of {name} has no name")
                    })?;
                    out.push('T');
                    out.push_str(&caller);
                    out.push(';');
                }
                Some((_, ty)) => {
                    // A primitive type argument is its wrapper class in a generic signature, and a value class of
                    // the module is its own class (`Grouping<Word, Word>` of `groupingBy` over `List<Word>`, derived
                    // from kotlinc output, sweep `d17`), not its underlying type.
                    let descriptor = match ty {
                        Type::Class { id, .. } if crate::code::is_any_value_class(ty) => {
                            format!("L{};", id.internal_name())
                        }
                        // A parameterized class keeps its type arguments with every declaration-site wildcard, even
                        // a final one (`Lkotlin/Pair<+Ljava/lang/Integer;+Ljava/lang/String;>;`, derived from kotlinc
                        // output, probe `p1`): the copy's signatures are written in the `Generic` mode, not the
                        // parameter or return mode, which drop the wildcard of a final argument. The mode is
                        // derived from kotlinc output; the rule is that of `generic_argument_descriptor`.
                        Type::Class { args, .. } if !args.is_empty() => {
                            let scope = caller_scope(facades, ty)?;
                            crate::code::generic_argument_descriptor(ty, &scope, facades)?
                        }
                        _ => crate::lambda::boxed(&crate::code::descriptor(ty)?),
                    };
                    // An array is its descriptor in a signature (`ObservableProperty<[I>` for an `IntArray`,
                    // derived from kotlinc output, fixture `valtypes15r44a1a2b`).
                    if !descriptor.starts_with('[')
                        && (!descriptor.starts_with('L') || !descriptor.ends_with(';'))
                    {
                        return Err(format!(
                            "{signature}: the type argument {ty:?} of {name} is not a class (row 15u21)"
                        ));
                    }
                    out.push_str(&descriptor);
                }
                None => {
                    out.push('T');
                    out.push_str(&name);
                    out.push(';');
                }
            }
            index = end + 1;
            at_type = true;
            continue;
        }
        if at_type && c == 'L' {
            // A class name: copied up to its type arguments or its end.
            let end = chars[index..]
                .iter()
                .position(|c| *c == '<' || *c == ';')
                .map(|offset| index + offset)
                .ok_or_else(|| format!("{signature}: a class type without `;`"))?;
            out.extend(&chars[index..end]);
            index = end;
            at_type = false;
            continue;
        }
        out.push(c);
        at_type = matches!(c, '(' | ')' | '<' | ';' | '+' | '-' | '*' | '[');
        index += 1;
    }
    Ok(out)
}

/// A line number at the current place of the code, which is not mapped by the code's line map.
fn raw_line(code: &mut Code<'_>, line: u32) {
    code.raw_line(line);
}

/// The descriptors of the parameters of a method.
fn method_parameters(descriptor: &str) -> Vec<String> {
    let close = descriptor.rfind(')').unwrap_or(0);
    let mut out = Vec::new();
    let mut rest = &descriptor[1..close];
    while !rest.is_empty() {
        let end = match rest.as_bytes()[0] {
            b'L' => rest.find(';').map_or(rest.len(), |end| end + 1),
            b'[' => {
                let element = rest.trim_start_matches('[');
                let count = rest.len() - element.len();
                count
                    + if element.starts_with('L') {
                        element.find(';').map_or(element.len(), |end| end + 1)
                    } else {
                        1
                    }
            }
            _ => 1,
        };
        out.push(rest[..end].to_owned());
        rest = &rest[end..];
    }
    out
}

/// The kinds of values on the operand stack, which a spilled value needs to be stored and loaded.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    I,
    F,
    J,
    D,
    A,
}

impl Kind {
    fn of_descriptor(descriptor: &str) -> Option<Kind> {
        match descriptor.as_bytes().first()? {
            b'V' => None,
            b'J' => Some(Kind::J),
            b'D' => Some(Kind::D),
            b'F' => Some(Kind::F),
            b'L' | b'[' => Some(Kind::A),
            _ => Some(Kind::I),
        }
    }

    fn descriptor(self) -> &'static str {
        match self {
            Kind::I => "I",
            Kind::F => "F",
            Kind::J => "J",
            Kind::D => "D",
            Kind::A => OBJECT,
        }
    }

    fn wide(self) -> bool {
        matches!(self, Kind::J | Kind::D)
    }

    /// The width of a value of the descriptor in local variable slots.
    fn width(descriptor: &str) -> u32 {
        match descriptor {
            "J" | "D" => 2,
            _ => 1,
        }
    }
}

/// The kinds of the arguments of a method descriptor, and the kind of its return value.
fn signature(descriptor: &str) -> (Vec<Kind>, Option<Kind>) {
    let close = descriptor.find(')').unwrap_or(descriptor.len());
    let bytes = &descriptor.as_bytes()[1..close];
    let mut args = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        while bytes[i] == b'[' {
            i += 1;
        }
        if bytes[i] == b'L' {
            while bytes[i] != b';' {
                i += 1;
            }
        }
        i += 1;
        args.push(Kind::of_descriptor(&descriptor[1 + start..1 + i]).unwrap_or(Kind::A));
    }
    (args, Kind::of_descriptor(&descriptor[close + 1..]))
}

/// The operand stack of the code before instruction `stop`, a straight-line simulation: after a jump
/// or a return the stack is the one recorded for the label that comes next.
fn stack_before(insns: &[Insn], stop: usize) -> Result<Vec<Kind>, String> {
    let mut stack = Vec::new();
    let mut at_label: HashMap<usize, Vec<Kind>> = HashMap::new();
    let mut reachable = true;
    for insn in &insns[..stop] {
        if let Insn::Label(label) = insn {
            if !reachable {
                stack = at_label.get(label).cloned().unwrap_or_default();
                reachable = true;
            }
        } else if reachable {
            simulate(insn, &mut stack, &mut at_label, &mut reachable)?;
        }
    }
    Ok(stack)
}

fn pop(stack: &mut Vec<Kind>) -> Result<Kind, String> {
    stack
        .pop()
        .ok_or_else(|| "the operand stack of a library method underflows".to_owned())
}

/// The effect of one instruction on the kinds of the operand stack.
fn simulate(
    insn: &Insn,
    stack: &mut Vec<Kind>,
    at_label: &mut HashMap<usize, Vec<Kind>>,
    reachable: &mut bool,
) -> Result<(), String> {
    match insn {
        Insn::Op(opcode) => simulate_op(*opcode, stack, reachable)?,
        Insn::IntOp(opcode, _) => match *opcode {
            op::BIPUSH | op::SIPUSH => stack.push(Kind::I),
            op::NEWARRAY => {
                pop(stack)?;
                stack.push(Kind::A);
            }
            other => return Err(format!("the instruction {other} is not simulated")),
        },
        Insn::Var(opcode, _) => match *opcode {
            21..=25 => {
                stack.push([Kind::I, Kind::J, Kind::F, Kind::D, Kind::A][(*opcode - 21) as usize])
            }
            54..=58 => {
                pop(stack)?;
            }
            169 => {}
            other => return Err(format!("the local instruction {other} is not simulated")),
        },
        Insn::Iinc(..) => {}
        Insn::Type(opcode, _) => match *opcode {
            op::NEW => stack.push(Kind::A),
            op::ANEWARRAY | op::CHECKCAST => {
                pop(stack)?;
                stack.push(Kind::A);
            }
            op::INSTANCEOF => {
                pop(stack)?;
                stack.push(Kind::I);
            }
            other => return Err(format!("the type instruction {other} is not simulated")),
        },
        Insn::Field(opcode, _, _, descriptor) => match *opcode {
            op::GETSTATIC => stack.extend(Kind::of_descriptor(descriptor)),
            op::PUTSTATIC => {
                pop(stack)?;
            }
            op::GETFIELD => {
                pop(stack)?;
                stack.extend(Kind::of_descriptor(descriptor));
            }
            op::PUTFIELD => {
                pop(stack)?;
                pop(stack)?;
            }
            other => return Err(format!("the field instruction {other} is not simulated")),
        },
        Insn::Method(opcode, _, _, descriptor, _) => {
            let (args, result) = signature(descriptor);
            let receiver = usize::from(*opcode != op::INVOKESTATIC);
            for _ in 0..args.len() + receiver {
                pop(stack)?;
            }
            stack.extend(result);
        }
        Insn::InvokeDynamic(_, descriptor, _, _) => {
            let (args, result) = signature(descriptor);
            for _ in 0..args.len() {
                pop(stack)?;
            }
            stack.extend(result);
        }
        Insn::Jump(opcode, label) => {
            match *opcode {
                153..=158 => {
                    pop(stack)?;
                }
                159..=166 => {
                    pop(stack)?;
                    pop(stack)?;
                }
                198 | 199 => {
                    pop(stack)?;
                }
                _ => {}
            }
            at_label.entry(*label).or_insert_with(|| stack.clone());
            if *opcode == op::GOTO {
                *reachable = false;
            }
        }
        Insn::Ldc(constant) => stack.push(match constant {
            Constant::Int(_) => Kind::I,
            Constant::Float(_) => Kind::F,
            Constant::Long(_) => Kind::J,
            Constant::Double(_) => Kind::D,
            _ => Kind::A,
        }),
        Insn::TableSwitch {
            default, labels, ..
        } => {
            pop(stack)?;
            for label in labels.iter().chain(std::iter::once(default)) {
                at_label.entry(*label).or_insert_with(|| stack.clone());
            }
            *reachable = false;
        }
        Insn::LookupSwitch {
            default, labels, ..
        } => {
            pop(stack)?;
            for label in labels.iter().chain(std::iter::once(default)) {
                at_label.entry(*label).or_insert_with(|| stack.clone());
            }
            *reachable = false;
        }
        Insn::MultiANewArray(_, dimensions) => {
            for _ in 0..*dimensions {
                pop(stack)?;
            }
            stack.push(Kind::A);
        }
        Insn::Label(_) => {}
    }
    Ok(())
}

fn simulate_op(opcode: i32, stack: &mut Vec<Kind>, reachable: &mut bool) -> Result<(), String> {
    match opcode {
        op::NOP | code::OPTIONAL_NOP => {}
        op::ACONST_NULL => stack.push(Kind::A),
        op::ICONST_M1..=op::ICONST_5 => stack.push(Kind::I),
        9..=10 => stack.push(Kind::J),
        11..=13 => stack.push(Kind::F),
        14..=15 => stack.push(Kind::D),
        op::POP => {
            pop(stack)?;
        }
        op::POP2 => {
            if !pop(stack)?.wide() {
                pop(stack)?;
            }
        }
        op::DUP => {
            let top = *stack.last().ok_or("the operand stack underflows")?;
            stack.push(top);
        }
        op::DUP_X1 => {
            let first = pop(stack)?;
            let second = pop(stack)?;
            stack.extend([first, second, first]);
        }
        op::SWAP => {
            let first = pop(stack)?;
            let second = pop(stack)?;
            stack.extend([first, second]);
        }
        96..=115 => {
            pop(stack)?;
            pop(stack)?;
            stack.push([Kind::I, Kind::J, Kind::F, Kind::D][((opcode - 96) % 4) as usize]);
        }
        116..=119 => {
            let kind = pop(stack)?;
            stack.push(kind);
        }
        120..=131 => {
            pop(stack)?;
            pop(stack)?;
            stack.push(if opcode % 2 == 1 { Kind::J } else { Kind::I });
        }
        133..=147 => {
            pop(stack)?;
            let target = match opcode {
                133 | 140 | 143 => Kind::J,
                134 | 137 | 144 => Kind::F,
                135 | 138 | 141 => Kind::D,
                _ => Kind::I,
            };
            stack.push(target);
        }
        148..=152 => {
            pop(stack)?;
            pop(stack)?;
            stack.push(Kind::I);
        }
        46..=53 => {
            pop(stack)?;
            pop(stack)?;
            stack.push(
                [
                    Kind::I,
                    Kind::J,
                    Kind::F,
                    Kind::D,
                    Kind::A,
                    Kind::I,
                    Kind::I,
                    Kind::I,
                ][(opcode - 46) as usize],
            );
        }
        79..=86 => {
            for _ in 0..3 {
                pop(stack)?;
            }
        }
        op::IRETURN..=op::ARETURN => {
            pop(stack)?;
            stack.clear();
            *reachable = false;
        }
        op::RETURN => {
            stack.clear();
            *reachable = false;
        }
        op::ARRAYLENGTH => {
            pop(stack)?;
            stack.push(Kind::I);
        }
        op::ATHROW => {
            pop(stack)?;
            stack.clear();
            *reachable = false;
        }
        op::MONITORENTER | op::MONITOREXIT => {
            pop(stack)?;
        }
        other => return Err(format!("the instruction {other} is not simulated")),
    }
    Ok(())
}

/// The kinds of the operand stack that lie under the arguments and the receiver of the call at
/// `call`, which an inlined lambda must keep (they are spilled while the lambda body runs).
fn stack_under_call(insns: &[Insn], call: usize) -> Result<Vec<Kind>, String> {
    let Insn::Method(_, _, _, descriptor, _) = &insns[call] else {
        return Err("a lambda is called by an instruction other than invoke".to_owned());
    };
    let (args, _) = signature(descriptor);
    let mut stack = stack_before(insns, call)?;
    for _ in 0..args.len() + 1 {
        pop(&mut stack)?;
    }
    Ok(stack)
}

/// The parameter of an inline function: a value on the stack, or a lambda literal of the call.
enum Passed<'r, 'a> {
    Value(&'r Expr<'a>),
    Lambda(Rc<Lambda<'a>>),
    /// The arguments of a `vararg` parameter, built into its array.
    Vararg(&'r [(bool, Expr<'a>)]),
    /// A parameter left to its default, with the index of the parameter.
    Default(usize),
}

/// The library slots that the body of a method stores into (by a store or an `iinc`).
fn stored_slots(code: &CodeNode) -> HashSet<u32> {
    code.insns
        .iter()
        .filter_map(|insn| match insn {
            Insn::Var(opcode, slot) if (op::ISTORE..=op::ASTORE).contains(opcode) => {
                Some(*slot as u32)
            }
            Insn::Iinc(slot, _) => Some(*slot as u32),
            _ => None,
        })
        .collect()
}

/// Whether the instructions at `index` are a parameter check: a load, then the name of the parameter,
/// then `Intrinsics.checkNotNullParameter`.
fn is_parameter_check(insns: &[Insn], index: usize) -> bool {
    matches!(
        (insns.get(index + 1), insns.get(index + 2)),
        (
            Some(Insn::Ldc(Constant::String(_))),
            Some(Insn::Method(op::INVOKESTATIC, owner, name, _, _)),
        ) if owner == INTRINSICS && name == "checkNotNullParameter"
    )
}

/// Whether the local of a library body at `index` is a marker of a function inlined inside an
/// `@InlineOnly` body, which kotlinc's inliner drops (`find`'s `$i$f$firstOrNull`).
fn dropped_marker(library: &LibraryMethod, function: &FunctionSymbol<'_>, index: u32) -> bool {
    library.inline_only
        && library.code.locals.iter().any(|local| {
            local.index as u32 == index
                && local.name.starts_with("$i$f$")
                && local.name != format!("$i$f${}", function.name)
        })
}

/// Whether a library inline function is `@InlineOnly`, which kotlinc expands without markers.
pub(crate) fn is_inline_only(facades: &Module<'_>, function: &FunctionSymbol<'_>) -> bool {
    let Some(part) = function.flags.body_class.as_deref() else {
        return false;
    };
    let jvm_name = function
        .jvm_name
        .clone()
        .unwrap_or_else(|| function.name.clone());
    let descriptor = match &function.jvm_descriptor {
        Some(stated) => stated.clone(),
        None => match code::function_descriptor(function) {
            Ok(descriptor) => descriptor,
            Err(_) => return false,
        },
    };
    facades
        .library_method(part, &jvm_name, &descriptor)
        .is_ok_and(|method| method.inline_only)
}

/// Whether a property read expands an `@InlineOnly` getter in place (`x.absoluteValue`): the getter's
/// `getX$annotations(P)V` method is the one that is `@InlineOnly`, as in `Expr::GetProperty` lowering.
// Kotlin: libraries/stdlib/jvm/src/kotlin/util/MathJVM.kt:absoluteValue
pub(crate) fn is_inline_only_getter(
    facades: &Module<'_>,
    symbol: &kt_front::symbols::PropertySymbol<'_>,
) -> bool {
    let Some(part) = &symbol.part else {
        return false;
    };
    let Some(receiver) = &symbol.receiver else {
        return false;
    };
    let Ok(receiver_descriptor) = code::descriptor(receiver) else {
        return false;
    };
    let getter = symbol
        .getter_jvm
        .as_ref()
        .and_then(|(name, _)| name.clone())
        .unwrap_or_else(|| code::getter_name(&symbol.name));
    facades
        .library_method(
            part,
            &format!("{getter}$annotations"),
            &format!("({receiver_descriptor})V"),
        )
        .is_ok_and(|method| method.inline_only)
}

/// Whether an inline function's lambdas are inlined in place: a library body calls them
/// (`Function.invoke`); one that only hands them to an object it makes (`sortedBy`'s
/// `$$inlined$compareBy$1`) does not, and kotlinc keeps a `new` before such a call's value. A
/// source inline function counts as calling them (derived from kotlinc output).
pub(crate) fn invokes_lambdas_in_place(
    facades: &Module<'_>,
    function: &FunctionSymbol<'_>,
) -> bool {
    let Some(part) = function.flags.body_class.as_deref() else {
        return true;
    };
    let jvm_name = function
        .jvm_name
        .clone()
        .unwrap_or_else(|| function.name.clone());
    let descriptor = match &function.jvm_descriptor {
        Some(stated) => stated.clone(),
        None => match code::function_descriptor(function) {
            Ok(descriptor) => descriptor,
            Err(_) => return true,
        },
    };
    facades
        .library_method(part, &jvm_name, &descriptor)
        .map_or(true, |method| {
            method.code.insns.iter().any(|insn| {
                matches!(insn, Insn::Method(op::INVOKEINTERFACE, owner, name, _, _)
                    if owner.starts_with("kotlin/jvm/functions/Function") && name == "invoke")
            })
        })
}

/// Whether an expression is an array literal built by a builtin (`intArrayOf(1, 2)`, `arrayOf("a")`), whose
/// temporary the lowering takes in the next free slot.
fn is_array_literal(value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call { function, args, .. }
        if matches!(function.origin, kt_front::symbols::Origin::Builtin)
            && matches!(function.name.as_str(), "arrayOf" | "intArrayOf" | "longArrayOf" | "charArrayOf" | "booleanArrayOf" | "byteArrayOf" | "shortArrayOf" | "doubleArrayOf" | "floatArrayOf")
            && matches!(args.as_slice(), [Argument::Vararg(..)]))
}

/// Whether an argument is a `Long` or `Int` range test (`id.toLong() in 0..MASK`, `month in 1..12`): its temporary
/// for the tested value is taken in the first free slot of the call's entry, before the body's frame (`require`'s
/// message and marker come after it). Derived from kotlinc output (probe `q1`, `Q1Kt.f`: `lstore_1`, then `$i$f$require`
/// at 2, where rmt had `lstore_3`; fixture `chk15u48dd`, `Date.<init>`: `istore 4` for the month, marker at 5).
fn is_long_range_in(value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call { function, dispatch: Some(range), args, in_operator: true, .. }
        if function.name == "contains"
            && matches!(args.as_slice(), [Argument::Value(_)])
            && matches!(&**range, Expr::Call { function: range_fn, .. }
                if range_fn.name == "rangeTo")
            && code::descriptor(&range.ty()).is_ok_and(|d| d == "Lkotlin/ranges/LongRange;" || d == "Lkotlin/ranges/IntRange;"))
}

/// The first slot that the body of a method loads, after its parameter checks.
/// Whether kotlinc can evaluate the arguments of a call of this body in place: the body loads every
/// argument once, in order, before anything with a side effect, a jump or a protected range, and
/// never reads or writes an argument after that.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/inlineArgumentsInPlace.kt:canInlineArgumentsInPlace
fn can_inline_arguments_in_place(code: &CodeNode, descriptors: &[String]) -> bool {
    let widths: Vec<u32> = descriptors.iter().map(|d| Kind::width(d)).collect();
    let end: u32 = widths.iter().sum();
    let starts: HashSet<usize> = code.handlers.iter().map(|handler| handler.start).collect();
    let prohibited = |insn: &Insn| match insn {
        Insn::Jump(..) | Insn::TableSwitch { .. } | Insn::LookupSwitch { .. } => true,
        Insn::Op(opcode) => {
            (op::IRETURN..=op::RETURN).contains(opcode)
                || *opcode == op::ATHROW
                || matches!(*opcode, op::MONITORENTER | op::MONITOREXIT)
                || matches!(*opcode, op::IDIV | op::LDIV | op::IREM | op::LREM)
                || (op::IALOAD..=op::SALOAD).contains(opcode)
                || (op::IASTORE..=op::SASTORE).contains(opcode)
        }
        Insn::Field(opcode, owner, name, _) => match *opcode {
            op::PUTSTATIC | op::PUTFIELD => true,
            op::GETSTATIC => !matches!(
                (owner.as_str(), name.as_str()),
                ("kotlin/Result", "Companion") | ("kotlin/_Assertions", "ENABLED")
            ),
            _ => false,
        },
        Insn::Method(..) | Insn::InvokeDynamic(..) => true,
        Insn::Type(opcode, _) => matches!(*opcode, op::CHECKCAST | op::ANEWARRAY),
        Insn::IntOp(opcode, _) => *opcode == op::NEWARRAY,
        Insn::MultiANewArray(..) => true,
        _ => false,
    };
    let insns = &code.insns;
    let mut expected = 0u32;
    let mut argument = 0usize;
    let mut index = 0;
    while index < insns.len() && expected < end {
        let insn = &insns[index];
        if let Insn::Label(label) = insn
            && starts.contains(label)
        {
            return false;
        }
        if let Insn::Var(opcode, slot) = insn {
            let slot = *slot as u32;
            if (op::ISTORE..=op::ASTORE).contains(opcode) && slot < end {
                return false;
            }
            if (op::ILOAD..=op::ALOAD).contains(opcode) {
                if *opcode == op::ALOAD && is_parameter_check(insns, index) {
                    index += 3;
                    continue;
                }
                if slot == expected {
                    expected += widths[argument];
                    argument += 1;
                    index += 1;
                    while matches!(&insns.get(index), Some(Insn::Var(o, s)) if o == opcode && *s as u32 == slot)
                    {
                        index += 1;
                    }
                    continue;
                } else if slot < end {
                    return false;
                }
                index += 1;
                continue;
            }
        }
        if let Insn::Iinc(slot, _) = insn
            && (*slot as u32) < end
        {
            return false;
        }
        if prohibited(insn) {
            return false;
        }
        index += 1;
    }
    if expected < end {
        return false;
    }
    insns[index..].iter().all(|insn| match insn {
        Insn::Var(_, slot) | Insn::Iinc(slot, _) => (*slot as u32) >= end,
        _ => true,
    })
}

/// Whether an argument can be evaluated in place: `None` when its code stores a local (an inline
/// call that is not `@InlineOnly` or that takes a lambda, a `when`, a `try`, a block), which makes
/// kotlinc keep all the call's arguments in locals; otherwise whether it has an inline call in it.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/InplaceArgumentsMethodTransformer.kt:isUnsafeToMove
fn movable_argument(facades: &Module<'_>, expr: &Expr<'_>) -> Option<bool> {
    fn values<'r, 'a>(args: &'r [Argument<'a>]) -> Option<Vec<&'r Expr<'a>>> {
        let mut values = Vec::new();
        for arg in args {
            match arg {
                Argument::Value(Expr::Lambda(_)) => return None,
                Argument::Value(value) => values.push(value),
                Argument::Vararg(elements, _) => values.extend(elements.iter().map(|(_, e)| e)),
                Argument::Default => {}
            }
        }
        Some(values)
    }
    fn all<'r, 'a: 'r>(
        facades: &Module<'_>,
        exprs: impl IntoIterator<Item = &'r Expr<'a>>,
    ) -> Option<bool> {
        let mut inline = false;
        for expr in exprs {
            inline |= movable_argument(facades, expr)?;
        }
        Some(inline)
    }
    match expr {
        // A `super` receiver is a plain `aload_0` like `this`; `maxOf(super<W>.f(), 3)` is not
        // unsafe to move (derived from kotlinc output, `Duck.speed` of the sweep program e37, row 15u41i4).
        Expr::Const { .. }
        | Expr::GetLocal { .. }
        | Expr::This { .. }
        | Expr::Super { .. }
        | Expr::Object { .. }
        | Expr::EnumEntry { .. }
        | Expr::ClassLiteral { .. } => Some(false),
        Expr::Call {
            function,
            dispatch,
            extension,
            args,
            ..
        } => {
            let inner = all(
                facades,
                dispatch
                    .iter()
                    .chain(extension.iter())
                    .map(|e| &**e)
                    .chain(values(args)?),
            )?;
            if function.flags.inline {
                if function.flags.body_class.is_none() || !is_inline_only(facades, function) {
                    return None;
                }
                return Some(true);
            }
            Some(inner)
        }
        Expr::New { args, .. } => all(facades, values(args)?),
        Expr::GetProperty {
            dispatch,
            extension,
            ..
        } => all(
            facades,
            dispatch.iter().chain(extension.iter()).map(|e| &**e),
        ),
        Expr::TypeOp { operand, .. } | Expr::NotNull { operand, .. } => {
            movable_argument(facades, operand)
        }
        Expr::Template { parts, .. } => all(facades, parts),
        // Its jumps stay inside it, and it stores nothing. Unless its left value is a call or another value that
        // kotlinc keeps in a temporary (`tmp = left; if (tmp != null) tmp else right`): that store makes the call's
        // arguments unsafe to move (`m["b"] = (m["a"] ?: 0)` stores its arguments, probes `e1`, `e3`).
        Expr::Elvis { left, .. }
            if !matches!(&**left, Expr::GetLocal { .. } | Expr::Const { .. }) =>
        {
            None
        }
        Expr::Elvis { left, right, .. } => all(facades, [&**left, &**right]),
        _ => None,
    }
}

/// The length of an in-place body's leading `new; dup` (a constructor's), after labels and parameter
/// checks: kotlinc evaluates the arguments after it (`String(bytes, Charsets.UTF_8)`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
fn in_place_prefix_len(insns: &[Insn]) -> usize {
    let mut at = 0;
    let mut end = 0;
    while at < insns.len() {
        match &insns[at] {
            Insn::Label(_) => at += 1,
            Insn::Var(op::ALOAD, _) if is_parameter_check(insns, at) => at += 3,
            Insn::Type(op::NEW, _) | Insn::Op(op::DUP) => {
                at += 1;
                end = at;
            }
            _ => break,
        }
    }
    end
}

/// Whether the body starts (after labels and parameter checks) with the loads of its arguments, in
/// order, one after the other.
// With `after_new`, a constructor's `new; dup` may come before the loads.
fn starts_with_argument_loads(code: &CodeNode, slot_of: &[u32], after_new: bool) -> bool {
    let insns = &code.insns;
    let mut index = 0;
    let mut next = 0;
    while index < insns.len() && next < slot_of.len() {
        match &insns[index] {
            Insn::Label(_) => index += 1,
            Insn::Var(op::ALOAD, _) if is_parameter_check(insns, index) => index += 3,
            // A constructor's `new; dup` before its arguments: kotlinc allows instructions before a load
            // (`String(bytes, Charsets.UTF_8)` is `new; dup; aload_0; getstatic; invokespecial`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/inlineArgumentsInPlace.kt:canInlineArgumentsInPlace
            Insn::Type(op::NEW, _) | Insn::Op(op::DUP) if after_new && next == 0 => index += 1,
            Insn::Var(opcode, slot)
                if (op::ILOAD..=op::ALOAD).contains(opcode) && *slot as u32 == slot_of[next] =>
            {
                next += 1;
                index += 1;
            }
            _ => return false,
        }
    }
    next == slot_of.len()
}

fn first_load(code: &CodeNode) -> Option<u32> {
    let insns = &code.insns;
    let mut index = 0;
    while index < insns.len() {
        if matches!(insns[index], Insn::Var(op::ALOAD, _)) && is_parameter_check(insns, index) {
            index += 3;
            continue;
        }
        if let Insn::Var(opcode, slot) = &insns[index]
            && (op::ILOAD..=op::ALOAD).contains(opcode)
        {
            return Some(*slot as u32);
        }
        // An allocation and its `dup` do not touch a local, so a parameter after them is still the first load.
        // A body's leading `nop` (the start marker of an inlined body, `Result.getOrNull-impl`) touches no local either
        // (derived from kotlinc output: `printlnwide15u22c1`).
        if matches!(
            insns[index],
            Insn::Label(_) | Insn::Type(op::NEW, _) | Insn::Op(op::DUP | op::NOP)
        ) {
            index += 1;
            continue;
        }
        return None;
    }
    None
}

/// How many times the body of a method loads each slot, not counting the parameter checks that the
/// expansion leaves out.
fn load_counts(code: &CodeNode) -> HashMap<u32, u32> {
    let insns = &code.insns;
    let mut counts = HashMap::new();
    let mut index = 0;
    while index < insns.len() {
        if matches!(insns[index], Insn::Var(op::ALOAD, _)) && is_parameter_check(insns, index) {
            index += 3;
            continue;
        }
        if let Insn::Var(opcode, slot) = &insns[index]
            && (op::ILOAD..=op::ALOAD).contains(opcode)
        {
            *counts.entry(*slot as u32).or_insert(0) += 1;
        }
        index += 1;
    }
    counts
}

/// The ids of the parameters that a reference's lambda declares: they count down from the top of the
/// id space, so that they do not meet the locals of the function.
/// A bound property reference (`c::code`) passed to an inline function, as the lambda that reads the
/// property of its receiver, a local, with no parameters. The lambda returns the property's type; kotlinc
/// inlines the reference's body and writes no class for it (fixture `boundprimprop15r35bt3`).
/// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
pub(crate) fn bound_property_lambda<'a>(
    property: &Rc<kt_front::symbols::PropertySymbol<'a>>,
    receiver: &kt_front::fir::Expr<'a>,
    line: u32,
) -> Result<Lambda<'a>, String> {
    let ty = Type::class(
        kt_front::names::ClassId::new("kotlin", "Function0".to_owned()),
        vec![kt_front::types::TypeArg::Type(
            kt_front::types::Variance::Out,
            property.ty.clone(),
        )],
    );
    let (_, ret) = lambda::function_types(&ty)?;
    let (dispatch, extension) = if property.receiver.is_some() {
        (None, Some(Box::new(receiver.clone())))
    } else {
        (Some(Box::new(receiver.clone())), None)
    };
    let body = Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(Rc::clone(property)),
        dispatch,
        extension,
        safe: false,
        ty: ret.clone(),
        line,
    };
    Ok(Lambda {
        key: 0,
        parameters: Vec::new(),
        receiver: None,
        return_type: ret,
        ty,
        body: Box::new(body),
        line,
        captures: Vec::new(),
        local_calls: Vec::new(),
        this_classes: Vec::new(),
        from_reference: true,
        sam_via_function: false,
        sam_in_projection: false,
        sam: None,
        local_number: 0,
        lambda_ordinal: None,
        local_path: String::new(),
        receiver_name: None,
    })
}

fn reference_local_id() -> LocalId {
    // `u32::MAX` is the receiver that is on the stack, so the count starts below it.
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX - 1);
    NEXT.fetch_sub(1, std::sync::atomic::Ordering::Relaxed)
}

/// An unbound reference to a function, `f` in `map(String::f)`, as the lambda it stands for: its
/// parameters pass to the function, and a receiver (an extension's or a member's) is the first one.
/// kotlinc expands such a reference the same way when the function is inline.
/// A function whose bound reference is inlined as a call on the bound value: a member of a class, or a
/// non-inline extension of a top-level function (`s::startsWith`, the bound value is its receiver).
/// Kotlin: compiler/ir/ir.inline/src/org/jetbrains/kotlin/ir/inline/FunctionInlining.kt:evaluateArguments
fn bound_member_or_extension(function: &FunctionSymbol<'_>) -> bool {
    match &function.owner {
        Owner::Class(_) => function.receiver.is_none() && !function.flags.is_static,
        Owner::Package { .. } => {
            function.receiver.is_some() && !function.flags.inline && !function.flags.is_static
        }
        Owner::Local(_) => false,
    }
}

pub(crate) fn reference_lambda<'a>(
    function: &Rc<FunctionSymbol<'a>>,
    constructor: bool,
    bound: Option<&Expr<'a>>,
    ty: &Type,
    line: u32,
) -> Result<Lambda<'a>, String> {
    // The reference's type is a `KFunctionN`, whose arguments are the function type's; the lambda
    // has the function type `FunctionN` of the same arguments.
    let Type::Class {
        args,
        nullable: false,
        ..
    } = ty
    else {
        return Err(format!("a reference of type {ty:?} is not lowered yet"));
    };
    let ty = &Type::class(
        kt_front::names::ClassId::new("kotlin", format!("Function{}", args.len() - 1)),
        args.clone(),
    );
    let (params, ret) = lambda::function_types(ty)?;
    let ids: Vec<LocalId> = params.iter().map(|_| reference_local_id()).collect();
    let values: Vec<Expr<'a>> = ids
        .iter()
        .zip(&params)
        .map(|(id, ty)| Expr::GetLocal {
            id: *id,
            ty: ty.clone(),
            line,
        })
        .collect();
    // A constructor reference has no receiver: its values are the constructor's arguments.
    // A static member (a companion's or a Java class's static method) has no receiver.
    let receiver_taken = bound.is_none()
        && !constructor
        && !function.flags.is_static
        && (function.receiver.is_some() || matches!(function.owner, Owner::Class(_)));
    let (receiver, rest) = if bound.is_some() {
        (None, values)
    } else if !constructor
        && !function.flags.is_static
        && (function.receiver.is_some() || matches!(function.owner, Owner::Class(_)))
    {
        let (first, rest) = values
            .split_first()
            .ok_or_else(|| format!("the reference to {} has no receiver", function.name))?;
        (Some(first.clone()), rest.to_vec())
    } else {
        (None, values)
    };
    // The values fill the parameters in order; a `vararg` parameter takes the rest in an array.
    let mut remaining = rest.into_iter();
    let mut args = Vec::new();
    for parameter in &function.params {
        if parameter.vararg_element.is_some() {
            args.push(Argument::Vararg(
                remaining.by_ref().map(|value| (false, value)).collect(),
                None,
            ));
        } else if let Some(value) = remaining.next() {
            args.push(Argument::Value(value));
        } else if parameter.has_default {
            // A parameter that the function type does not pass is left to its default.
            args.push(Argument::Default);
        } else {
            return Err(format!(
                "the reference to {} takes too few values",
                function.name
            ));
        }
    }
    // A type parameter of the function is the type that the function type gives where the function
    // has the parameter itself, or its result (`::enumValueOf` as `(String) -> T`).
    let value_types: Vec<Type> = if receiver_taken {
        params[1..].to_vec()
    } else {
        params.clone()
    };
    let type_args: Vec<Type> = function
        .type_params
        .iter()
        .map(|id| {
            let is_param = |ty: &Type| matches!(ty, Type::Param { id: found, .. } if found == id);
            let inferred = if is_param(&function.return_type) {
                Some(ret.clone())
            } else {
                function
                    .params
                    .iter()
                    .zip(&value_types)
                    .find(|(parameter, _)| is_param(&parameter.ty))
                    .map(|(_, ty)| ty.clone())
            };
            // A type argument that the reference's type does not give is not read by the call, which is
            // not reified in it; the checker gives the receiver's type arguments, and the rest is `Any`.
            match inferred {
                Some(Type::Param { id: found, .. }) if function.type_params.contains(&found) => {
                    Ok::<Type, String>(Type::simple(kt_front::names::ClassId::new("kotlin", "Any")))
                }
                Some(ty) => Ok(ty),
                None => Ok(Type::simple(kt_front::names::ClassId::new("kotlin", "Any"))),
            }
        })
        .collect::<Result<_, _>>()?;
    // `String::plus` is the concatenation of its receiver and its argument, as kotlinc's inline body is.
    let body = if !constructor
        && bound.is_none()
        && crate::reference::is_string_plus_reference(function)
    {
        match (receiver, args.as_slice()) {
            (Some(receiver), [Argument::Value(other)]) => Expr::Template {
                parts: vec![receiver, other.clone()],
                line,
            },
            _ => {
                return Err(format!(
                    "the reference to {} takes too few values",
                    function.name
                ));
            }
        }
    } else if constructor {
        Expr::New {
            constructor: Rc::clone(function),
            type_args: Vec::new(),
            args,
            ty: ret.clone(),
            line,
            end_line: line,
            outer: None,
            captured: Vec::new(),
        }
    } else {
        let (dispatch, extension) = match (&function.owner, function.receiver.is_some()) {
            // A bound extension (`s::startsWith`) takes its bound value as its receiver.
            (_, true) => (None, bound.cloned().or(receiver).map(Box::new)),
            (Owner::Class(_), false) => (bound.cloned().or(receiver).map(Box::new), None),
            _ => (None, None),
        };
        Expr::Call {
            function: Rc::clone(function),
            dispatch,
            extension,
            type_args,
            args,
            safe: false,
            in_operator: false,
            ty: ret.clone(),
            line,
            end_line: line,
        }
    };
    Ok(Lambda {
        key: 0,
        parameters: ids,
        receiver: None,
        return_type: ret,
        ty: ty.clone(),
        body: Box::new(body),
        line,
        captures: Vec::new(),
        local_calls: Vec::new(),
        this_classes: Vec::new(),
        from_reference: true,
        sam_via_function: false,
        sam_in_projection: false,
        sam: None,
        local_number: 0,
        lambda_ordinal: None,
        local_path: String::new(),
        receiver_name: None,
    })
}

/// The lambda that a reference to a member property stands for, `{ receiver -> receiver.property }`:
/// the reference's type is a `KProperty1`, whose arguments are the receiver's and the value's types.
pub(crate) fn property_lambda<'a>(
    property: &Rc<kt_front::symbols::PropertySymbol<'a>>,
    ty: &Type,
    line: u32,
) -> Result<Lambda<'a>, String> {
    let Type::Class {
        args,
        nullable: false,
        ..
    } = ty
    else {
        return Err(format!("a reference of type {ty:?} is not lowered yet"));
    };
    if args.len() != 2 {
        return Err(format!(
            "a reference to property {} takes a receiver",
            property.name
        ));
    }
    let ty = &Type::class(
        kt_front::names::ClassId::new("kotlin", "Function1".to_owned()),
        args.clone(),
    );
    let (params, ret) = lambda::function_types(ty)?;
    let id = reference_local_id();
    let receiver = Expr::GetLocal {
        id,
        ty: params[0].clone(),
        line,
    };
    let body = Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(Rc::clone(property)),
        dispatch: Some(Box::new(receiver)),
        extension: None,
        safe: false,
        ty: ret.clone(),
        line,
    };
    Ok(Lambda {
        key: 0,
        parameters: vec![id],
        receiver: None,
        return_type: ret,
        ty: ty.clone(),
        body: Box::new(body),
        line,
        captures: Vec::new(),
        local_calls: Vec::new(),
        this_classes: Vec::new(),
        from_reference: true,
        sam_via_function: false,
        sam_in_projection: false,
        sam: None,
        local_number: 0,
        lambda_ordinal: None,
        local_path: String::new(),
        receiver_name: None,
    })
}

/// Refuses a body of a reified inline function that builds or reads a lambda object of its own, other
/// than the `INSTANCE` of an anonymous library class (`copy_singleton_objects` copies that one). Such a
/// body keeps its marker in the lambda's class, which kotlinc inlines and rmt does not (row 15u24).
fn refuse_lambda_objects(
    facades: &Module<'_>,
    function: &FunctionSymbol<'_>,
    insns: &[Insn],
) -> Result<(), String> {
    let reified = function
        .type_params
        .iter()
        .any(|id| facades.is_reified(*id));
    if reified
        && insns.iter().any(|insn| match insn {
            Insn::Field(op::GETSTATIC, owner, field, _) => {
                owner.contains('$') && !(field == "INSTANCE" && is_anonymous(owner))
            }
            Insn::Type(op::NEW, owner) => owner.contains('$'),
            _ => false,
        })
    {
        return Err(format!(
            "{}: a reified inline function with a lambda object is not lowered yet (row 15u24)",
            function.name
        ));
    }
    Ok(())
}

/// The copies of the anonymous library objects that a reified inline body reads as their `INSTANCE`
/// (`Sequence.filterIsInstance`'s `filter { it is R }`, the class `$filterIsInstance$1`). Each read is
/// redirected to a copy named `Owner$method$$inlined$callee$N`, whose class is `singleton_copy`.
/// Derived from kotlinc output (`s15u24c`: the copy is the library class with its marker inlined).
pub(crate) fn copy_singleton_objects(
    facades: &Module<'_>,
    function: &FunctionSymbol<'_>,
    owner: &str,
    method: &str,
    descriptor: &str,
    insns: &[Insn],
    type_args: &[Type],
) -> Result<Vec<Insn>, String> {
    let mut out = insns.to_vec();
    if !function
        .type_params
        .iter()
        .any(|id| facades.is_reified(*id))
    {
        return Ok(out);
    }
    for insn in &mut out {
        let Insn::Field(op::GETSTATIC, library, field, read) = insn else {
            continue;
        };
        if field != "INSTANCE" || !is_anonymous(library) || *read != format!("L{library};") {
            continue;
        }
        let name = facades.inlined_name(owner, method, &function.name);
        let class = singleton_copy(
            facades,
            function,
            library,
            &name,
            (owner, method, descriptor),
            type_args,
        )?;
        facades.add_inlined_object(class);
        *read = format!("L{name};");
        *library = name;
    }
    Ok(out)
}

/// The class of a copy of an anonymous library object (`library`, named `name`): the library class with
/// its own name replaced, its reified markers replaced by the call's type arguments, and its enclosing
/// method the caller's. Its source map and metadata are the library's (kotlinc's copy of
/// `SequencesKt___SequencesKt$filterIsInstance$1` is that class in the caller). Derived from kotlinc output.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
fn singleton_copy(
    facades: &Module<'_>,
    function: &FunctionSymbol<'_>,
    library: &str,
    name: &str,
    (owner, method, descriptor): (&str, &str, &str),
    type_args: &[Type],
) -> Result<kt_asm::tree::ClassNode, String> {
    let library_class = facades.library_class(library)?;
    let rename_owner = |text: &str| {
        if text == library {
            name.to_owned()
        } else {
            text.to_owned()
        }
    };
    let rename_descriptor =
        |text: &str| text.replace(&format!("L{library};"), &format!("L{name};"));
    let renamed = |insn: &Insn| match insn {
        Insn::Type(opcode, class) => Insn::Type(*opcode, rename_owner(class)),
        Insn::Field(opcode, class, field, descriptor) => Insn::Field(
            *opcode,
            rename_owner(class),
            field.clone(),
            rename_descriptor(descriptor),
        ),
        Insn::Method(opcode, class, method, descriptor, interface) => Insn::Method(
            *opcode,
            rename_owner(class),
            method.clone(),
            rename_descriptor(descriptor),
            *interface,
        ),
        Insn::Ldc(Constant::Class(class)) => Insn::Ldc(Constant::Class(rename_owner(class))),
        other => other.clone(),
    };
    let arguments: Vec<(String, Type)> = function
        .type_params
        .iter()
        .enumerate()
        .filter_map(|(position, id)| {
            Some((
                facades.type_param_name(*id)?,
                type_args.get(position)?.clone(),
            ))
        })
        .collect();
    let class_declared = declared_type_parameters(library_class.signature.as_deref());
    let mut methods = Vec::with_capacity(library_class.methods.len());
    for method_node in &library_class.methods {
        let mut method_copy = method_node.clone();
        if let Some(code) = &method_node.code {
            let insns: Vec<Insn> = code.insns.iter().map(renamed).collect();
            // The `<clinit>` only makes the object; the other methods have the markers of the body.
            let insns = if method_node.name == "<clinit>" {
                insns
            } else {
                reified_markers(facades, function, &insns, type_args)?
            };
            let locals = code
                .locals
                .iter()
                .map(|local| LocalVariableNode {
                    descriptor: rename_descriptor(&local.descriptor),
                    ..local.clone()
                })
                .collect();
            method_copy.code = Some(CodeNode {
                insns,
                locals,
                ..code.clone()
            });
        }
        let mut declared = class_declared.clone();
        declared.extend(declared_type_parameters(method_node.signature.as_deref()));
        method_copy.signature = method_node
            .signature
            .as_deref()
            .map(|signature| {
                substitute_signature(
                    facades,
                    signature,
                    &unbound_arguments(&arguments, &declared),
                )
            })
            .transpose()?;
        methods.push(method_copy);
    }
    Ok(kt_asm::tree::ClassNode {
        version: library_class.version,
        access: library_class.access,
        name: name.to_owned(),
        signature: library_class
            .signature
            .as_deref()
            .map(|signature| {
                substitute_signature(
                    facades,
                    signature,
                    &unbound_arguments(&arguments, &class_declared),
                )
            })
            .transpose()?,
        super_name: library_class.super_name.clone(),
        interfaces: library_class.interfaces.clone(),
        source_file: library_class.source_file.clone(),
        source_debug: library_class.source_debug.clone(),
        copy_order: true,
        header_outer: library_class.outer.clone(),
        outer: Some((
            owner.to_owned(),
            Some((method.to_owned(), descriptor.to_owned())),
        )),
        inner_classes: vec![kt_asm::tree::InnerClassNode {
            name: name.to_owned(),
            outer: None,
            inner: None,
            access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
        }],
        visible_annotations: vec![crate::facade::synthetic_metadata_annotation()],
        invisible_annotations: library_class.invisible_annotations.clone(),
        fields: library_class
            .fields
            .iter()
            .map(|field| kt_asm::tree::FieldNode {
                descriptor: rename_descriptor(&field.descriptor),
                ..field.clone()
            })
            .collect(),
        methods,
    })
}

/// The `reifiedOperationMarker` calls of a library body, each replaced by the call's type argument, as
/// kotlinc's `ReifiedTypeInliner` does when it inlines the body. The marker's string names the reified
/// parameter, which is `type_args` at its position in `function`. `arrayOfNulls<T>` and `Array<T>()`
/// (operation 0) are an `anewarray` of the argument, `is T` (operation 3) an `instanceof` of its class,
/// and `T::class.java` (operation 4) the class constant. Any other marker, or one that names no reified
/// parameter of `function`, is refused: the call would throw `UnsupportedOperationException` at run time
/// (row 15u24).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
fn reified_markers(
    facades: &Module<'_>,
    function: &FunctionSymbol<'_>,
    insns: &[Insn],
    type_args: &[Type],
) -> Result<Vec<Insn>, String> {
    let mut out = Vec::with_capacity(insns.len());
    let mut index = 0;
    while index < insns.len() {
        // The body's `needClassReification` check is for the body's own reified call; the inliner
        // leaves it out, and the receiver it was after stays on the stack (`s15u24c`, derived from kotlinc output).
        if let Insn::Method(op::INVOKESTATIC, owner, name, descriptor, _) = &insns[index]
            && owner == INTRINSICS
            && name == "needClassReification"
            && descriptor == "()V"
        {
            index += 1;
            continue;
        }
        if let Insn::Op(opcode) = &insns[index]
            && (op::ICONST_0..=op::ICONST_5).contains(opcode)
            && let Some(Insn::Ldc(Constant::String(marker))) = insns.get(index + 1)
            && let Some(Insn::Method(op::INVOKESTATIC, owner, name, _, _)) = insns.get(index + 2)
            && owner == INTRINSICS
            && name == "reifiedOperationMarker"
        {
            let operation = opcode - op::ICONST_0;
            let refused = || {
                format!(
                    "{}: a reified marker {operation} of {marker} is not lowered yet (row 15u24)",
                    function.name
                )
            };
            let stripped = marker.strip_suffix('?').unwrap_or(marker);
            let position = function
                .type_params
                .iter()
                .position(|id| {
                    facades.is_reified(*id)
                        && facades.type_param_name(*id).as_deref() == Some(stripped)
                })
                .ok_or_else(refused)?;
            // A type argument that the call infers (`filterIsInstanceTo(d)`, `R` from `C`) is not in the
            // call's type arguments yet (row 15u24c1).
            let argument = type_args.get(position).ok_or_else(|| {
                format!(
                    "{}: the reified type argument {stripped} is inferred by the call, not lowered yet (row 15u24c1)",
                    function.name
                )
            })?;
            // `JAVA_CLASS` (operation 4): the body's `Object` class constant, cast to `Class`, is the class.
            let class_constant = match (insns.get(index + 3), insns.get(index + 4)) {
                (
                    Some(Insn::Ldc(Constant::Class(object))),
                    Some(Insn::Type(op::CHECKCAST, class)),
                ) if object == "java/lang/Object" && class == "java/lang/Class" => {
                    Some(code::class_literal_name(argument)?)
                }
                _ => None,
            };
            match (operation, insns.get(index + 3), class_constant) {
                (0, Some(Insn::Type(op::ANEWARRAY, _)), _) => {
                    out.push(Insn::Type(op::ANEWARRAY, code::bound_class(argument)?));
                    index += 4;
                }
                (3, Some(Insn::Type(op::INSTANCEOF, object)), _)
                    if object == "java/lang/Object" && !code::is_nullable(argument) =>
                {
                    out.push(Insn::Type(op::INSTANCEOF, code::bound_class(argument)?));
                    index += 4;
                }
                (4, _, Some(name)) => {
                    out.push(Insn::Ldc(Constant::Class(name)));
                    index += 5;
                }
                _ => return Err(refused()),
            }
            continue;
        }
        out.push(insns[index].clone());
        index += 1;
    }
    Ok(out)
}

/// The number of local variable slots that a library method uses, from its instructions and tables.
/// Whether the highest local of a library body is the subject of a `when (val x = ..)` that kotlinc keeps on the
/// stack: stored, loaded back by the next instruction, `ifnonnull L`, and at `L` the lambda call takes it as its
/// argument (`aload f; aload t; invokeinterface`, `getOrElse`'s `onFailure(exception)`). `recover`, whose `L` starts
/// with `getstatic Result.Companion`, keeps its slot. Derived from kotlinc output (sweep `a06`: `dup; ifnonnull;
/// .. astore 4` for the lambda's `it`, so the body's `exception` takes no slot).
fn null_test_temporary_top(code: &CodeNode) -> bool {
    let Some(top) = code
        .insns
        .iter()
        .filter_map(|insn| match insn {
            Insn::Var(opcode, slot) if (op::ISTORE..=op::ASTORE).contains(opcode) => Some(*slot),
            _ => None,
        })
        .max()
    else {
        return false;
    };
    let insns = &code.insns;
    insns.iter().enumerate().any(|(index, insn)| {
        if !matches!(insn, Insn::Var(op::ASTORE, slot) if *slot == top) {
            return false;
        }
        let mut rest = insns[index + 1..].iter().filter(|insn| !matches!(insn, Insn::Label(_)));
        let (Some(Insn::Var(op::ALOAD, loaded)), Some(Insn::Jump(op::IFNONNULL, target))) =
            (rest.next(), rest.next())
        else {
            return false;
        };
        if *loaded != top {
            return false;
        }
        let after: Vec<&Insn> = insns
            .iter()
            .skip_while(|insn| !matches!(insn, Insn::Label(label) if label == target))
            .skip(1)
            .filter(|insn| !matches!(insn, Insn::Label(_)))
            .take(3)
            .collect();
        matches!(
            after[..],
            [Insn::Var(op::ALOAD, _), Insn::Var(op::ALOAD, t), Insn::Method(op::INVOKEINTERFACE, ..)] if *t == top
        )
    })
}

fn local_count(code: &CodeNode) -> u32 {
    let mut count = 0;
    for insn in &code.insns {
        match insn {
            Insn::Var(opcode, slot) => {
                let wide = matches!(*opcode, 22 | 24 | 55 | 57);
                count = count.max(*slot as u32 + 1 + u32::from(wide));
            }
            Insn::Iinc(slot, _) => count = count.max(*slot as u32 + 1),
            _ => {}
        }
    }
    for local in &code.locals {
        count = count.max(local.index as u32 + Kind::width(&local.descriptor));
    }
    count
}

/// The name of a local of an inlined library method in the caller: a name of the method gets `$iv`,
/// as kotlinc renames the locals it inlines; the inline function markers `$i$f$...` keep their names
/// (a lambda's `$i$a$...` gets `$iv` too).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:visitLocalVariable
fn inlined_name(name: &str, depth: usize) -> String {
    if name.starts_with("$i$f$") {
        name.to_owned()
    } else if name == "this" {
        // The receiver of a library body is `this_$iv` in the caller (`Delegates.observable`'s receiver,
        // derived from kotlinc output; MethodInliner.kt:calculateNewNameUsingTheOldScheme renames `this`).
        format!("this_{}", "$iv".repeat(depth))
    } else {
        format!("{name}{}", "$iv".repeat(depth))
    }
}

/// The code that the `$default` method of a library inline function runs for a parameter that is left
/// to its default: the instructions between the test of its mask bit and its store, without the store.
/// kotlinc's inliner expands this code at the call.
fn default_value(
    method: &CodeNode,
    mask_slot: u32,
    bit: i32,
    store: i32,
) -> Result<Vec<Insn>, String> {
    let insns = &method.insns;
    let malformed = || format!("the default of the mask bit {bit} is not a plain value");
    let test = (3..insns.len())
        .find(|&k| {
            matches!(insns[k], Insn::Jump(op::IFEQ, _))
                && matches!(insns[k - 1], Insn::Op(op::IAND))
                && int_constant(&insns[k - 2]) == Some(bit)
                && matches!(insns[k - 3], Insn::Var(op::ILOAD, slot) if slot == mask_slot as i32)
        })
        .ok_or_else(malformed)?;
    let Insn::Jump(_, target) = insns[test] else {
        return Err(malformed());
    };
    let end = (test + 1..insns.len())
        .find(|&k| matches!(insns[k], Insn::Label(label) if label == target))
        .ok_or_else(malformed)?;
    let body = &insns[test + 1..end];
    let Some((last, value)) = body.split_last() else {
        return Err(malformed());
    };
    // The default's value is stored in its parameter's slot with the store of its kind: an `Int` default is an
    // `istore` (`CharSequence.split(regex)`'s `limit = 0`, probe `c.kt`: `iconst_0; istore_3`).
    let Insn::Var(store_op, slot) = last else {
        return Err(malformed());
    };
    if !matches!(
        *store_op,
        op::ASTORE | op::ISTORE | op::LSTORE | op::FSTORE | op::DSTORE
    ) {
        return Err(malformed());
    }
    if *slot != store
        || value.iter().any(|insn| {
            matches!(
                insn,
                Insn::Var(..)
                    | Insn::Iinc(..)
                    | Insn::Label(_)
                    | Insn::Jump(..)
                    | Insn::TableSwitch { .. }
                    | Insn::LookupSwitch { .. }
            )
        })
    {
        return Err(malformed());
    }
    Ok(value.to_vec())
}

pub(crate) fn int_constant(insn: &Insn) -> Option<i32> {
    match insn {
        Insn::Op(opcode) if (op::ICONST_0..=op::ICONST_5).contains(opcode) => {
            Some(opcode - op::ICONST_0)
        }
        Insn::IntOp(op::BIPUSH | op::SIPUSH, value) => Some(*value),
        _ => None,
    }
}

/// Whether a path of the body returns the value of a call erased to `Object` that is not a lambda's
/// `invoke`, directly or through a `goto` to the return (`getOrElse`'s `get(index)`).
fn erased_call_returned(insns: &[Insn]) -> bool {
    let next_real = |from: usize| {
        insns[from..]
            .iter()
            .find(|insn| !matches!(insn, Insn::Label(_)))
    };
    let returns = |from: usize| match next_real(from) {
        Some(Insn::Op(op::ARETURN)) => true,
        Some(Insn::Jump(op::GOTO, target)) => insns
            .iter()
            .position(|insn| matches!(insn, Insn::Label(label) if label == target))
            .is_some_and(|at| matches!(next_real(at), Some(Insn::Op(op::ARETURN)))),
        _ => false,
    };
    insns.iter().enumerate().any(|(index, insn)| {
        matches!(insn, Insn::Method(_, owner, name, descriptor, _)
            if descriptor.ends_with(")Ljava/lang/Object;")
                && !(name == "invoke" && owner.starts_with("kotlin/jvm/functions/Function")))
            && returns(index + 1)
    })
}

/// Whether the value that the instruction at `load` pushes is the receiver of a `FunctionN.invoke`
/// that takes it off the stack, in the straight-line code after it (`minOf`'s
/// `selector.invoke(iterator.next())`, whose argument is a call).
fn invoked_from_stack(insns: &[Insn], load: usize) -> bool {
    let mut stack = vec![Kind::A];
    let mut at_label = HashMap::new();
    let mut reachable = true;
    for insn in &insns[load + 1..] {
        match insn {
            Insn::Label(_) => continue,
            Insn::Jump(..) | Insn::TableSwitch { .. } | Insn::LookupSwitch { .. } => return false,
            Insn::Method(opcode, owner, name, descriptor, _) => {
                let (params, _) = signature(descriptor);
                let taken = params.len() + usize::from(*opcode != op::INVOKESTATIC);
                if taken >= stack.len() {
                    return name == "invoke"
                        && owner.starts_with("kotlin/jvm/functions/Function")
                        && taken == stack.len();
                }
            }
            _ => {}
        }
        if simulate(insn, &mut stack, &mut at_label, &mut reachable).is_err() || stack.is_empty() {
            return false;
        }
    }
    false
}

/// Whether an argument is a call through `$default` with a `vararg` array (`split(" ")`), whose array
/// keeps its slot when it is the first argument of an `@InlineOnly` function.
fn keeps_vararg_array(parameter: Option<&Passed<'_, '_>>) -> bool {
    matches!(parameter, Some(Passed::Value(Expr::Call { function, args, .. }))
        if !function.flags.inline
            && args.iter().any(|argument| matches!(argument, Argument::Vararg(..)))
            && args.iter().any(|argument| matches!(argument, Argument::Default)))
}

/// Removes the store and load of an inline body's temporary local: a `store s` followed at once by
/// `load s`, where `s` is written and read nowhere else in the body (`++count` in `count`'s body is
/// `iinc; iload; istore t; iload t; ifge`). The value stays on the stack, and no label or line
/// lies between the two instructions, so the pair is a no-op to remove.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:optimizeTemporaryVals
fn eliminate_body_temporaries(insns: Vec<Insn>) -> Vec<Insn> {
    let mut writes: HashMap<i32, u32> = HashMap::new();
    let mut reads: HashMap<i32, u32> = HashMap::new();
    for insn in &insns {
        match insn {
            Insn::Var(opcode, slot) if (op::ISTORE..=op::ASTORE).contains(opcode) => {
                *writes.entry(*slot).or_default() += 1;
            }
            Insn::Var(opcode, slot) if (op::ILOAD..=op::ALOAD).contains(opcode) => {
                *reads.entry(*slot).or_default() += 1;
            }
            Insn::Iinc(slot, _) => {
                *writes.entry(*slot).or_default() += 2;
                *reads.entry(*slot).or_default() += 2;
            }
            _ => {}
        }
    }
    let temporary = |slot: i32| writes.get(&slot) == Some(&1) && reads.get(&slot) == Some(&1);
    let mut out: Vec<Insn> = Vec::with_capacity(insns.len());
    let mut index = 0;
    while index < insns.len() {
        if let (Insn::Var(store, slot), Some(Insn::Var(load, next))) =
            (&insns[index], insns.get(index + 1))
            && (op::ISTORE..=op::ASTORE).contains(store)
            && *load == *store - (op::ISTORE - op::ILOAD)
            && slot == next
            && temporary(*slot)
        {
            index += 2;
            continue;
        }
        out.push(insns[index].clone());
        index += 1;
    }
    out
}

/// The classes whose value an iterator is taken from for kotlinc's `ProgressionIteratorBasicValue`: a range or
/// progression cast to `Iterable` keeps its type.
const PROGRESSION_CASTS: [&str; 7] = [
    "java/lang/Iterable",
    "kotlin/ranges/CharProgression",
    "kotlin/ranges/CharRange",
    "kotlin/ranges/IntProgression",
    "kotlin/ranges/IntRange",
    "kotlin/ranges/LongProgression",
    "kotlin/ranges/LongRange",
];

/// The kind of the range that the value the instruction at `end` pushes is: a load of a range slot, or such a load cast
/// to `Iterable`, `IntProgression` or `IntRange`.
fn range_value_kind(insns: &[Insn], end: usize, ranges: &HashMap<i32, char>) -> Option<char> {
    match &insns[end] {
        Insn::Var(op::ALOAD, slot) => ranges.get(slot).copied(),
        Insn::Type(op::CHECKCAST, class) if PROGRESSION_CASTS.contains(&class.as_str()) => {
            match end.checked_sub(1).map(|previous| &insns[previous]) {
                Some(Insn::Var(op::ALOAD, slot)) => ranges.get(slot).copied(),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The index of the instruction after `index` that is not a label.
fn next_real(insns: &[Insn], index: usize) -> Option<usize> {
    (index + 1..insns.len()).find(|&j| !matches!(insns[j], Insn::Label(_)))
}

/// The `Iterator.next` calls, in an expansion's instructions, of an iterator that kotlinc reads as a primitive: the
/// iterator of an `IntRange`, `IntProgression` or `LongRange` (`iterator()` called on a range or a copy of it), kept
/// in a local that only `hasNext` and `next` read. `receivers` are the slots that hold the receiver of the expansion,
/// with the primitive of its range. A range that is stored from any other value is no range, and an iterator that any
/// other use reads is tainted: its calls stay. Returns each call's primitive. Derived from kotlinc output
/// (`(2 until n).none { }`, sweep `v11`: `checkcast IntIterator; nextInt`; `(2L until n).none { }`: `LongIterator;
/// nextLong`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/BoxingInterpreter.kt:naryOperation
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/ProgressionIteratorBasicValue.kt:byProgressionClassType
fn progression_next_calls(insns: &[Insn], receivers: &[(u32, char)]) -> HashMap<usize, char> {
    // The slots that hold a range, with the primitive of its elements: the receivers, and the slots stored from a range.
    let mut ranges: HashMap<i32, char> = receivers
        .iter()
        .map(|(slot, kind)| (*slot as i32, *kind))
        .collect();
    let mut converged = false;
    // The backward jumps of the expansion, as the instruction index of the jump and of its label: a loop is
    // `[label, jump]`.
    let label_index: HashMap<usize, usize> = insns
        .iter()
        .enumerate()
        .filter_map(|(index, insn)| match insn {
            Insn::Label(id) => Some((*id, index)),
            _ => None,
        })
        .collect();
    let loops: Vec<(usize, usize)> = insns
        .iter()
        .enumerate()
        .filter_map(|(index, insn)| match insn {
            Insn::Jump(_, target) => label_index
                .get(target)
                .filter(|&&label| label <= index)
                .map(|&label| (label, index)),
            _ => None,
        })
        .collect();
    for _ in 0..8 {
        let mut next = ranges.clone();
        for (index, insn) in insns.iter().enumerate() {
            if let Insn::Var(op::ASTORE, slot) = insn
                && index > 0
                && let Some(kind) = range_value_kind(insns, index - 1, &ranges)
            {
                next.insert(*slot, kind);
            }
        }
        for (index, insn) in insns.iter().enumerate() {
            if let Insn::Var(opcode, slot) = insn
                && (op::ISTORE..=op::ASTORE).contains(opcode)
                && !(*opcode == op::ASTORE
                    && index > 0
                    && range_value_kind(insns, index - 1, &ranges).is_some())
                && range_store_seen(insns, index, *slot, &ranges, &loops)
            {
                next.remove(slot);
            }
        }
        if next == ranges {
            converged = true;
            break;
        }
        ranges = next;
    }
    if !converged {
        return HashMap::new();
    }
    // The `iterator()` calls on a range, and the locals they store their iterator in, with the primitive.
    let mut iterator_calls: HashMap<usize, char> = HashMap::new();
    let mut iterator_slots: HashMap<i32, char> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Method(op::INVOKEINTERFACE, owner, name, descriptor, _) = insn
            && owner == "java/lang/Iterable"
            && name == "iterator"
            && descriptor == "()Ljava/util/Iterator;"
            && index > 0
            && let Some(kind) = range_value_kind(insns, index - 1, &ranges)
            && let Some(store) = next_real(insns, index)
            && let Insn::Var(op::ASTORE, slot) = &insns[store]
        {
            iterator_calls.insert(index, kind);
            iterator_slots.insert(*slot, kind);
        }
    }
    // An iterator local is used only by `hasNext` and `next`, and is stored only from a range's `iterator()`.
    let mut nexts: HashMap<usize, char> = HashMap::new();
    for (slot, kind) in iterator_slots {
        let mut calls = Vec::new();
        let mut usable = true;
        for (index, insn) in insns.iter().enumerate() {
            match insn {
                Insn::Var(op::ASTORE, stored) if *stored == slot => {
                    if !(index > 0 && iterator_calls.get(&(index - 1)) == Some(&kind)) {
                        usable = false;
                    }
                }
                Insn::Var(_, loaded) if *loaded == slot => {
                    let Some(call) = next_real(insns, index) else {
                        usable = false;
                        break;
                    };
                    match &insns[call] {
                        Insn::Method(op::INVOKEINTERFACE, owner, name, descriptor, _)
                            if owner == "java/util/Iterator"
                                && name == "hasNext"
                                && descriptor == "()Z" => {}
                        Insn::Method(op::INVOKEINTERFACE, owner, name, descriptor, _)
                            if owner == "java/util/Iterator"
                                && name == "next"
                                && descriptor == "()Ljava/lang/Object;" =>
                        {
                            calls.push(call);
                        }
                        _ => usable = false,
                    }
                }
                _ => {}
            }
        }
        if usable {
            nexts.extend(calls.into_iter().map(|call| (call, kind)));
        }
    }
    nexts
}

/// The result of a scan for boxed primitives: the instructions that the rewrite removes or replaces, the
/// number of boxes among them, and the locals that hold a boxed value in some store with the primitive
/// each one holds (`I`, `J` or `D`).
struct BoxScan {
    removed: Vec<bool>,
    replaced: Vec<Option<Vec<Insn>>>,
    boxes: usize,
    unboxed: HashMap<i32, char>,
    /// The joins whose every path carries a box of one kind (`resolved` in `scan_boxes`).
    joins: usize,
}

/// Whether a store of a non-range value to `slot` at `store` can reach a read of the range that the slot holds:
/// a range read (an `aload` of the slot that copies it, casts it or calls `iterator()` on it) after the store, or in
/// a loop that holds the store. A later read that only passes the slot's value on (`aload` for an argument) is not a
/// range read, so the store that reuses the slot (the inlined `destination` parameter of `mapTo`) does not end the range.
// Derived from kotlinc output, not from the pinned sources: `println((2 until 6).map { it + 1 })` (probe `m2`,
// sweep `s15u14b13a1c`), where slot 0 holds the range and then the inlined `destination` list.
fn range_store_seen(
    insns: &[Insn],
    store: usize,
    slot: i32,
    ranges: &HashMap<i32, char>,
    loops: &[(usize, usize)],
) -> bool {
    let range_read = |index: usize| {
        matches!(insns[index], Insn::Var(op::ALOAD, loaded) if loaded == slot)
            && ranges.contains_key(&slot)
            && next_real(insns, index).is_some_and(|consumer| match &insns[consumer] {
                Insn::Var(op::ASTORE, _) | Insn::Type(op::CHECKCAST, _) => true,
                Insn::Method(op::INVOKEINTERFACE, owner, name, _, _) => {
                    owner == "java/lang/Iterable" && name == "iterator"
                }
                _ => false,
            })
    };
    let reads: Vec<usize> = (0..insns.len())
        .filter(|&index| range_read(index))
        .collect();
    reads.iter().any(|&read| read > store)
        || loops.iter().any(|&(start, end)| {
            start <= store && store <= end && reads.iter().any(|&read| start <= read && read <= end)
        })
}

/// The primitive a box holds, from its `valueOf` (`Integer.valueOf(I)`, `Long.valueOf(J)`,
/// `Double.valueOf(D)`).
fn box_kind(owner: &str, descriptor: &str) -> Option<char> {
    match (owner, descriptor) {
        ("java/lang/Integer", "(I)Ljava/lang/Integer;") => Some('I'),
        ("java/lang/Long", "(J)Ljava/lang/Long;") => Some('J'),
        ("java/lang/Double", "(D)Ljava/lang/Double;") => Some('D'),
        ("java/lang/Character", "(C)Ljava/lang/Character;") => Some('C'),
        ("java/lang/Boolean", "(Z)Ljava/lang/Boolean;") => Some('Z'),
        ("java/lang/Short", "(S)Ljava/lang/Short;") => Some('S'),
        ("java/lang/Byte", "(B)Ljava/lang/Byte;") => Some('B'),
        ("java/lang/Float", "(F)Ljava/lang/Float;") => Some('F'),
        _ => None,
    }
}

/// The `Number` accessor that reads a box's primitive back (`intValue`, `longValue`, `doubleValue`).
fn unbox_accessor(kind: char) -> (&'static str, &'static str) {
    match kind {
        'J' => ("longValue", "()J"),
        'D' => ("doubleValue", "()D"),
        'C' => ("charValue", "()C"),
        'Z' => ("booleanValue", "()Z"),
        'S' => ("shortValue", "()S"),
        'B' => ("byteValue", "()B"),
        'F' => ("floatValue", "()F"),
        _ => ("intValue", "()I"),
    }
}

/// Pops `count` operand-stack entries of an instruction that reads them as plain values; a boxed entry
/// there is a use the rewrite does not handle.
/// The `checkcast Number; intValue` and `Integer.valueOf(I)` after the `checkcast Number` at `index`, when the box
/// is stored as `checkcast Comparable; astore` (the erased `R` local of `maxByOrNull { it.value }` over an `Int`).
/// Returns the indices of the `intValue` and the `valueOf`. Labels between them are passed over only when no jump
/// goes to them. Derived from kotlinc output (fixture `maxby15u19aaaa`: `getValue; checkcast Integer; checkcast
/// Comparable; astore`, no `intValue` and no `valueOf`; the pinned sources are not fetched here).
fn reboxed_int(insns: &[Insn], index: usize, platform_entries: bool) -> Option<(usize, usize)> {
    let next_real =
        |from: usize| (from..insns.len()).find(|at| !matches!(insns[*at], Insn::Label(_)));
    let unbox = next_real(index + 1)?;
    let rebox = next_real(unbox + 1)?;
    let cast = next_real(rebox + 1)?;
    let store = next_real(cast + 1)?;
    let is_intvalue = matches!(&insns[unbox], Insn::Method(op::INVOKEVIRTUAL, owner, name, desc, _)
        if owner == "java/lang/Number" && name == "intValue" && desc == "()I");
    let is_valueof = matches!(&insns[rebox], Insn::Method(op::INVOKESTATIC, owner, name, desc, _)
        if owner == "java/lang/Integer" && name == "valueOf" && desc == "(I)Ljava/lang/Integer;");
    let is_cast =
        matches!(&insns[cast], Insn::Type(op::CHECKCAST, class) if class == "java/lang/Comparable");
    let is_store = matches!(&insns[store], Insn::Var(op::ASTORE, _));
    // Only a `Map.Entry.getValue()` read: kotlinc casts its `Object` to `Integer` (fixture `maxby15u19aaaa`). A
    // `Pair.second` read keeps `checkcast Number; intValue` and the `int` store (fixture `safecalltemp15u37u`).
    let from_entry = (0..index)
        .rev()
        .find(|at| !matches!(insns[*at], Insn::Label(_)))
        .is_some_and(|at| {
            matches!(&insns[at], Insn::Method(_, owner, name, _, _)
            if owner == "java/util/Map$Entry" && name == "getValue")
        });
    let jumped_over = insns[index + 1..rebox].iter().any(|insn| match insn {
        Insn::Label(label) => insns
            .iter()
            .any(|other| matches!(other, Insn::Jump(_, target) if target == label)),
        _ => false,
    });
    // The entries come from a Java class receiver (`platform_entries`: the receiver's `invokevirtual entrySet`, of
    // `HashMap`, `LinkedHashMap`, `TreeMap`), whose values are platform `Integer`s that kotlinc casts to `Integer`.
    // An interface receiver (`Map`, `MutableMap`: `invokeinterface entrySet`) gives `Int`, which kotlinc unboxes to
    // an `int` (`checkcast Number; intValue; istore`). Derived from kotlinc output (probes p2, p3 of row 15u48a:
    // sweep `d17`, a `Map` parameter keeps `intValue`; `maxby15u19aaaa`, a `LinkedHashMap` literal, does not).
    (is_intvalue && is_valueof && is_cast && is_store && from_entry && platform_entries && !jumped_over
        && matches!(insns[index], Insn::Type(op::CHECKCAST, ref class) if class == "java/lang/Number"))
    .then_some((unbox, rebox))
}

fn take_plain(stack: &mut Vec<Option<(char, usize)>>, count: usize) -> Option<()> {
    for _ in 0..count {
        if stack.pop().flatten().is_some() {
            return None;
        }
    }
    Some(())
}

/// The arguments of a call: a box that a call takes is kept as it is, so the `valueOf` that made it is not
/// removed; the other boxes of the expansion are still removed (kotlinc decides per boxed value: a value used
/// by a call is tainted and not optimized, the others are). Other boxes stay refused (`take_plain`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:transform
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/BoxingInterpreter.kt:checkUsedValue
fn take_call_arguments(
    stack: &mut Vec<Option<(char, usize)>>,
    count: usize,
    scan: &mut BoxScan,
) -> Option<()> {
    for _ in 0..count {
        match stack.pop().flatten() {
            None => {}
            Some((_, usize::MAX)) => return None,
            Some((_, origin)) => {
                scan.removed[origin] = false;
                scan.boxes = scan.boxes.saturating_sub(1);
            }
        }
    }
    Some(())
}

/// Records that a slot holds a box of `kind`; a slot that holds two kinds of box is a use the rewrite
/// does not handle.
fn record_box(unboxed: &mut HashMap<i32, char>, slot: i32, kind: char) -> Option<()> {
    match unboxed.insert(slot, kind) {
        Some(previous) if previous != kind => None,
        _ => Some(()),
    }
}

/// One scan over an expansion's instructions. A stack entry is `Some(kind)` when it holds a box of that
/// primitive, which the rewrite turns into the primitive. The state is per store, not per slot: a load
/// reads the kind of the last store to its slot before it (a slot may hold an `Object` for one value and a
/// boxed `Int` for the next, as kotlinc reuses slots). `seeds` are slots that hold a box from the start.
fn scan_boxes(
    insns: &[Insn],
    seeds: &[(u32, char)],
    progression_nexts: &HashMap<usize, char>,
    platform_entries: bool,
) -> Option<BoxScan> {
    let mut scan = BoxScan {
        removed: vec![false; insns.len()],
        replaced: vec![None; insns.len()],
        boxes: 0,
        unboxed: HashMap::new(),
        joins: 0,
    };
    // The slots whose last store was a box, and its kind.
    let mut boxed: HashMap<i32, char> = seeds
        .iter()
        .map(|(slot, kind)| (*slot as i32, *kind))
        .collect();
    for (slot, kind) in &boxed {
        scan.unboxed.insert(*slot, *kind);
    }
    // A stack entry: the box kind, and the index of the `valueOf` whose removal a call that takes the box undoes
    // (`usize::MAX` for a value that is no box of a `valueOf`).
    let mut stack: Vec<Option<(char, usize)>> = Vec::new();
    // The slots read as a reference before any box is stored in them. A box stored after such a read is
    // read again around a loop (`reduce`'s accumulator: `aload 4` at the loop head, `Integer.valueOf; astore 4`
    // at its end), which the linear scan does not follow, so the box stays.
    let mut plain_reads: HashSet<i32> = HashSet::new();
    // The slots whose last store was a plain reference.
    let mut plain_stored: HashSet<i32> = HashSet::new();
    // The slots stored since the last loop head: a read of a slot that is not stored again in the iteration
    // reads what the previous one left (`reduce`'s accumulator). A loop head is a label that a jump after it
    // goes back to.
    let mut label_at: HashMap<usize, usize> = HashMap::new();
    for (position, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            label_at.insert(*label, position);
        }
    }
    let loop_heads: HashSet<usize> = insns
        .iter()
        .enumerate()
        .filter_map(|(position, insn)| match insn {
            Insn::Jump(_, target) if label_at.get(target).is_some_and(|at| *at < position) => {
                Some(*target)
            }
            _ => None,
        })
        .collect();
    // A label that a jump before it goes to (the join of a lambda's value and an erased value of another path):
    // the stack there is merged with the other path's value, which is no box, so no box before it is removed with
    // its unboxing (derived from kotlinc output, probe `inner15u39c8a2`: `valueOf; checkcast Number; intValue` after
    // the join of `getOrElse`'s lambda keeps the box).
    let join_targets: HashSet<usize> = insns
        .iter()
        .enumerate()
        .filter_map(|(position, insn)| match insn {
            Insn::Jump(_, target) if label_at.get(target).is_some_and(|at| *at > position) => {
                Some(*target)
            }
            _ => None,
        })
        .collect();
    let mut stored_since_label: HashSet<i32> = HashSet::new();
    // The kind of the box (or `None` for a plain value) on the stack of each `goto` to a label, by label: a join
    // whose every incoming path carries a box of one kind has its boxes removed with its unboxing (kotlinc's
    // `RedundantBoxingMethodTransformer` merges equal boxes, derived from kotlinc output: `Result.fold` of an `Int`,
    // fixture `intfold15u44b2ba`, both lambdas' `valueOf` and the `checkcast Number; intValue` after the join go).
    let mut carried: HashMap<usize, Vec<Option<char>>> = HashMap::new();
    let mut resolved: HashSet<usize> = HashSet::new();
    // The instructions a re-boxing `checkcast Integer` took the place of (`reboxed_int`), passed over by the scan.
    let mut skipped: HashSet<usize> = HashSet::new();
    let mut index = 0;
    while index < insns.len() {
        if skipped.contains(&index) {
            index += 1;
            continue;
        }
        match &insns[index] {
            Insn::Label(label) => {
                if loop_heads.contains(label) {
                    stored_since_label.clear();
                }
                // The stack is only a join when the code before the label falls into it: after a `goto`, a return or
                // an `athrow` the stack here is the jump's, which the linear scan does not follow.
                let falls_in = insns[..index]
                    .iter()
                    .rev()
                    .find(|insn| !matches!(insn, Insn::Label(_)))
                    .is_some_and(|insn| {
                        !matches!(insn, Insn::Jump(op::GOTO, _))
                            && !matches!(insn, Insn::Op(opcode) if (op::IRETURN..=op::RETURN).contains(opcode) || *opcode == op::ATHROW)
                    });
                let direct = insns[..index]
                    .iter()
                    .rposition(|insn| !matches!(insn, Insn::Label(_)));
                let incoming = carried.get(label).cloned().unwrap_or_default();
                let direct_kind = stack.last().copied().flatten().map(|(kind, _)| kind);
                if falls_in
                    && !incoming.is_empty()
                    && direct_kind.is_some()
                    && incoming.iter().all(|kind| *kind == direct_kind)
                    && stack.len() == 1
                {
                    // Every path brings a box of the same kind: the join keeps the boxes out, and the unboxing after it
                    // is removed with them. The top entry is no `valueOf` of its own (`usize::MAX`), so a call that
                    // takes it refuses the rewrite.
                    if let Some(entry) = stack.last_mut() {
                        *entry = direct_kind.map(|kind| (kind, usize::MAX));
                    }
                    resolved.insert(*label);
                    scan.joins += 1;
                } else if !incoming.iter().all(Option::is_none) {
                    // A box carried to a join that does not merge equal boxes: the rewrite does not handle it.
                    return None;
                } else if join_targets.contains(label) && falls_in {
                    // The box just before the join (`valueOf; L: checkcast Number; intValue`) keeps its `valueOf`:
                    // the other path brings the erased value, so the unboxing after the join is not removed with it.
                    for entry in stack.iter_mut() {
                        if let Some((_, origin)) = *entry
                            && origin != usize::MAX
                            && Some(origin) == direct
                        {
                            scan.removed[origin] = false;
                            scan.boxes = scan.boxes.saturating_sub(1);
                            *entry = None;
                        }
                    }
                }
            }
            Insn::Op(opcode) => match *opcode {
                op::NOP | code::OPTIONAL_NOP => {}
                1..=15 => stack.push(None),
                op::POP => take_plain(&mut stack, 1)?,
                op::DUP => {
                    if stack.last().copied().flatten().is_some() {
                        return None;
                    }
                    stack.push(None);
                }
                op::SWAP => {
                    let len = stack.len();
                    if len < 2 {
                        return None;
                    }
                    stack.swap(len - 1, len - 2);
                }
                46..=53 | 96..=115 | 120..=131 | 148..=152 => {
                    take_plain(&mut stack, 2)?;
                    stack.push(None);
                }
                116..=119 | 133..=147 | op::ARRAYLENGTH => {
                    take_plain(&mut stack, 1)?;
                    stack.push(None);
                }
                79..=86 => take_plain(&mut stack, 3)?,
                op::IRETURN..=op::ARETURN | op::ATHROW => {
                    take_plain(&mut stack, 1)?;
                    stack.clear();
                }
                op::RETURN => stack.clear(),
                op::MONITORENTER | op::MONITOREXIT => take_plain(&mut stack, 1)?,
                _ => return None,
            },
            Insn::IntOp(opcode, _) => match *opcode {
                op::BIPUSH | op::SIPUSH => stack.push(None),
                op::NEWARRAY => {
                    take_plain(&mut stack, 1)?;
                    stack.push(None);
                }
                _ => return None,
            },
            Insn::Var(opcode, slot) => match *opcode {
                op::ILOAD..=op::DLOAD => stack.push(None),
                op::ALOAD => {
                    if let Some(kind) = boxed.get(slot).copied() {
                        let load = match kind {
                            'J' => op::LLOAD,
                            'D' => op::DLOAD,
                            'F' => op::FLOAD,
                            _ => op::ILOAD,
                        };
                        scan.replaced[index] = Some(vec![Insn::Var(load, *slot)]);
                        record_box(&mut scan.unboxed, *slot, kind)?;
                        stack.push(Some((kind, usize::MAX)));
                    } else {
                        if plain_stored.contains(slot) && !stored_since_label.contains(slot) {
                            plain_reads.insert(*slot);
                        }
                        stack.push(None);
                    }
                }
                op::ISTORE..=op::ASTORE => {
                    let value = stack.pop().flatten().map(|(kind, _)| kind);
                    stored_since_label.insert(*slot);
                    if *opcode == op::ASTORE {
                        if let Some(kind) = value {
                            if plain_reads.contains(slot) {
                                return None;
                            }
                            plain_stored.remove(slot);
                            boxed.insert(*slot, kind);
                            let store = match kind {
                                'J' => op::LSTORE,
                                'D' => op::DSTORE,
                                'F' => op::FSTORE,
                                _ => op::ISTORE,
                            };
                            scan.replaced[index] = Some(vec![Insn::Var(store, *slot)]);
                            record_box(&mut scan.unboxed, *slot, kind)?;
                        } else {
                            plain_stored.insert(*slot);
                            boxed.remove(slot);
                        }
                    } else if value.is_some() {
                        return None;
                    }
                }
                _ => return None,
            },
            Insn::Iinc(slot, _) => {
                if boxed.contains_key(slot) {
                    return None;
                }
            }
            Insn::Type(opcode, descriptor) => match *opcode {
                op::NEW => stack.push(None),
                op::CHECKCAST => {
                    // A plain `Object` unboxed to an `int` and boxed again for an erased `Comparable` local
                    // (`maxByOrNull { it.value }` over a `Map<String, Int>`) is the `Integer` cast alone, as kotlinc has it.
                    if stack.last().copied().flatten().is_none()
                        && let Some((unbox, rebox)) = reboxed_int(insns, index, platform_entries)
                    {
                        scan.replaced[index] = Some(vec![Insn::Type(
                            op::CHECKCAST,
                            "java/lang/Integer".to_owned(),
                        )]);
                        scan.removed[unbox] = true;
                        scan.removed[rebox] = true;
                        scan.boxes += 1;
                        skipped.insert(unbox);
                        skipped.insert(rebox);
                        take_plain(&mut stack, 1)?;
                        stack.push(None);
                        index += 1;
                        continue;
                    }
                    if let Some((kind, _)) = stack.last().copied().flatten() {
                        let next = insns.get(index + 1);
                        let (accessor, accessor_desc) = unbox_accessor(kind);
                        // The unboxing of a box (`checkcast Number; intValue`, `longValue`, `doubleValue`):
                        // both go.
                        let box_owner = if kind == 'C' {
                            "java/lang/Character"
                        } else if kind == 'Z' {
                            "java/lang/Boolean"
                        } else {
                            "java/lang/Number"
                        };
                        let is_unbox = descriptor == box_owner
                            && matches!(next, Some(Insn::Method(op::INVOKEVIRTUAL, owner, name, desc, _))
                                if owner == box_owner && name == accessor && desc == accessor_desc);
                        if is_unbox {
                            scan.removed[index] = true;
                            scan.removed[index + 1] = true;
                            stack.pop();
                            stack.push(None);
                            index += 2;
                            continue;
                        }
                        // A `Comparable` cast of a box (the erased type of `maxByOrNull`'s locals) is a
                        // no-op on the box: it goes, and the value stays boxed.
                        if descriptor == "java/lang/Comparable" {
                            scan.removed[index] = true;
                        } else {
                            return None;
                        }
                    } else {
                        take_plain(&mut stack, 1)?;
                        stack.push(None);
                    }
                }
                op::ANEWARRAY | op::INSTANCEOF => {
                    take_plain(&mut stack, 1)?;
                    stack.push(None);
                }
                _ => return None,
            },
            Insn::Field(opcode, _, _, descriptor) => match *opcode {
                op::GETSTATIC => stack.push(None),
                op::PUTSTATIC => take_plain(&mut stack, 1)?,
                op::GETFIELD => {
                    take_plain(&mut stack, 1)?;
                    if Kind::of_descriptor(descriptor).is_some() {
                        stack.push(None);
                    }
                }
                op::PUTFIELD => take_plain(&mut stack, 2)?,
                _ => return None,
            },
            Insn::Method(opcode, owner, name, descriptor, _) => {
                let (args, result) = signature(descriptor);
                let receiver = usize::from(*opcode != op::INVOKESTATIC);
                // A `Long` or `Double` box is removed only where the caller boxed a value for the erased local it
                // is stored into (`fold(0.0)`'s accumulator); other boxes of them stay (`use`'s `R`, fixture
                // `forelvis15s7k`, where kotlinc keeps `Long.valueOf; astore`).
                // A `Comparable` cast between the box and its store is no part of the store (the erased local of
                // `minOf { it.toLong() }`'s body: `Long.valueOf; checkcast Comparable; astore`).
                let next_store = insns[index + 1..].iter().find(|insn| {
                    !matches!(insn, Insn::Label(_))
                        && !matches!(insn, Insn::Type(op::CHECKCAST, descriptor) if descriptor == "java/lang/Comparable")
                });
                // The `Long` box of a `Comparable` overload's erased result: `Long.valueOf; checkcast Comparable; astore`.
                let comparable_store = matches!(
                    insns[index + 1..].iter().find(|insn| !matches!(insn, Insn::Label(_))),
                    Some(Insn::Type(op::CHECKCAST, descriptor)) if descriptor == "java/lang/Comparable"
                ) && matches!(next_store, Some(Insn::Var(op::ASTORE, _)));
                // The box that flows to a join: the next instruction that is not a `nop` is a `goto`, or a label that a
                // jump goes to (a join reached by falling in). A `Long` or `Boolean` box there is removed with the
                // unboxing after the join (`Result.fold` of a `Long` or a `Boolean`, fixtures `longfold15u44b2baa` and
                // `boolfold15u44b2bab`: `Long.valueOf; goto` and `Long.valueOf; nop; L: checkcast Number; longValue`).
                // Derived from kotlinc output (the pinned sources are not fetched here).
                let flows_to_join = insns[index + 1..]
                    .iter()
                    .find_map(|insn| match insn {
                        Insn::Op(op::NOP | code::OPTIONAL_NOP) => None,
                        Insn::Label(label) => join_targets.contains(label).then_some(true),
                        Insn::Jump(op::GOTO, _) => Some(true),
                        _ => Some(false),
                    })
                    .unwrap_or(false);
                let box_of_seed = |kind: char| {
                    kind == 'I'
                        || kind == 'C'
                        || matches!(next_store, Some(Insn::Var(op::ASTORE, slot))
                            if seeds.iter().any(|(seed, _)| *seed as i32 == *slot))
                        || ((kind == 'J' || kind == 'D') && comparable_store)
                        || ((kind == 'J' || kind == 'Z') && flows_to_join)
                };
                if let Some(kind) = (*opcode == op::INVOKESTATIC && name == "valueOf")
                    .then(|| box_kind(owner, descriptor))
                    .flatten()
                    .filter(|kind| box_of_seed(*kind))
                {
                    // The box itself: its primitive argument stays, as the boxed value's primitive.
                    take_plain(&mut stack, 1)?;
                    stack.push(Some((kind, index)));
                    scan.removed[index] = true;
                    scan.boxes += 1;
                } else if *opcode == op::INVOKEINTERFACE
                    && owner == "java/lang/Comparable"
                    && name == "compareTo"
                    && descriptor == "(Ljava/lang/Object;)I"
                    && let Some(Insn::Jump(jump, target)) = insns.get(index + 1)
                    && (op::IFEQ..=op::IFLE).contains(jump)
                    && stack.len() >= 2
                    && stack[stack.len() - 2..]
                        .iter()
                        .all(|entry| matches!(entry, Some(('I', _))))
                {
                    // `a.compareTo(b)` of two boxed `Int`s followed by `if<cond>` is `if_icmp<cond>` on the
                    // two `int`s (kotlinc's `RedundantBoxingMethodTransformer` compares them directly).
                    stack.truncate(stack.len() - 2);
                    scan.removed[index] = true;
                    scan.replaced[index + 1] = Some(vec![Insn::Jump(
                        match *jump {
                            op::IFEQ => op::IF_ICMPEQ,
                            op::IFNE => op::IF_ICMPNE,
                            op::IFLT => op::IF_ICMPLT,
                            op::IFGE => op::IF_ICMPGE,
                            op::IFGT => op::IF_ICMPGT,
                            _ => op::IF_ICMPLE,
                        },
                        *target,
                    )]);
                    if stack.iter().any(Option::is_some) {
                        return None;
                    }
                    index += 2;
                    continue;
                } else if *opcode == op::INVOKEINTERFACE
                    && owner == "java/lang/Comparable"
                    && name == "compareTo"
                    && descriptor == "(Ljava/lang/Object;)I"
                    && let Some(Insn::Jump(jump, _)) = insns.get(index + 1)
                    && (op::IFEQ..=op::IFLE).contains(jump)
                    && stack.len() >= 2
                    && stack[stack.len() - 2..]
                        .iter()
                        .all(|entry| matches!(entry, Some(('J', _))))
                {
                    // `a.compareTo(b)` of two boxed `Long`s followed by `if<cond>` is `lcmp; if<cond>` on the two
                    // `long`s (derived from kotlinc output, `minOf { it.toLong() }`: `lload; lload; lcmp; ifle`).
                    stack.truncate(stack.len() - 2);
                    scan.replaced[index] = Some(vec![Insn::Op(op::LCMP)]);
                    if stack.iter().any(Option::is_some) {
                        return None;
                    }
                    index += 1;
                    continue;
                } else if *opcode == op::INVOKEINTERFACE
                    && owner == "java/lang/Comparable"
                    && name == "compareTo"
                    && descriptor == "(Ljava/lang/Object;)I"
                    && matches!(insns.get(index + 1), Some(Insn::Jump(jump, _)) if (op::IFEQ..=op::IFLE).contains(jump))
                    && stack.len() >= 2
                    && stack[stack.len() - 2..]
                        .iter()
                        .all(|entry| matches!(entry, Some(('D', _))))
                {
                    // `a.compareTo(b)` of two boxed `Double`s (the erased locals of `maxByOrNull { it.area() }`'s
                    // body: `Double.valueOf; checkcast Comparable; astore`) is `Double.compare` on the two
                    // `double`s, then the jump on its `int` (derived from kotlinc output, `c37` `largest`:
                    // `dload; dload; Double.compare(DD)I; ifge`; the inlined `compareTo` is the `Double` one).
                    stack.truncate(stack.len() - 2);
                    stack.push(None);
                    scan.replaced[index] = Some(vec![Insn::Method(
                        op::INVOKESTATIC,
                        "java/lang/Double".to_owned(),
                        "compare".to_owned(),
                        "(DD)I".to_owned(),
                        false,
                    )]);
                    if stack.iter().any(Option::is_some) {
                        return None;
                    }
                    index += 1;
                    continue;
                } else if let Some(kind) = progression_nexts.get(&index).copied() {
                    // The `next()` of a progression's iterator: its element is read as the primitive
                    // (`checkcast IntIterator; invokevirtual nextInt()I`, `LongIterator.nextLong()J`), so the box goes.
                    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/BoxingInterpreter.kt:naryOperation
                    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:transform
                    let (iterator, accessor, desc) = match kind {
                        'J' => ("kotlin/collections/LongIterator", "nextLong", "()J"),
                        'C' => ("kotlin/collections/CharIterator", "nextChar", "()C"),
                        _ => ("kotlin/collections/IntIterator", "nextInt", "()I"),
                    };
                    take_plain(&mut stack, 1)?;
                    stack.push(Some((kind, usize::MAX)));
                    scan.replaced[index] = Some(vec![
                        Insn::Type(op::CHECKCAST, iterator.to_owned()),
                        Insn::Method(
                            op::INVOKEVIRTUAL,
                            iterator.to_owned(),
                            accessor.to_owned(),
                            desc.to_owned(),
                            false,
                        ),
                    ]);
                    scan.boxes += 1;
                } else {
                    take_call_arguments(&mut stack, args.len() + receiver, &mut scan)?;
                    if result.is_some() {
                        stack.push(None);
                    }
                }
            }
            Insn::InvokeDynamic(_, descriptor, _, _) => {
                let (args, result) = signature(descriptor);
                take_plain(&mut stack, args.len())?;
                if result.is_some() {
                    stack.push(None);
                }
            }
            Insn::Jump(opcode, jump_target) => {
                match *opcode {
                    // A boxed value that a `goto` carries to its join (`if (c) boxed else other`, a
                    // `getOrDefault` of an `Int`) is read after the join with other values too: the
                    // linear scan does not follow it, so the boxes stay, as kotlinc keeps them.
                    // Derived from kotlinc output (`Result.getOrDefault` of an `Int`: `Integer.valueOf`
                    // is kept and the join is `checkcast Number; intValue`).
                    op::GOTO if stack.iter().any(Option::is_some) && stack.len() != 1 => {
                        return None;
                    }
                    op::GOTO => {
                        let kind = stack.last().copied().flatten().map(|(kind, _)| kind);
                        carried.entry(*jump_target).or_default().push(kind);
                        stack.clear();
                    }
                    153..=158 | 198 | 199 => take_plain(&mut stack, 1)?,
                    159..=166 => take_plain(&mut stack, 2)?,
                    _ => return None,
                }
                if stack.iter().any(Option::is_some) {
                    return None;
                }
            }
            Insn::Ldc(_) => stack.push(None),
            Insn::TableSwitch { .. } | Insn::LookupSwitch { .. } | Insn::MultiANewArray(..) => {
                return None;
            }
        }
        index += 1;
    }
    if stack.iter().any(Option::is_some) {
        return None;
    }
    // A box carried to a label that no join merged (a backward `goto`, or a join with a plain value) is refused.
    if carried
        .iter()
        .any(|(label, kinds)| kinds.iter().any(Option::is_some) && !resolved.contains(label))
    {
        return None;
    }
    Some(scan)
}

/// Removes the boxing of a primitive that an expansion stores into an erased (`Object`) local, as
/// kotlinc's `RedundantBoxingMethodTransformer` does: the box goes, the local holds the primitive, its copies
/// read it as that primitive, its unboxing uses (`checkcast Number; intValue`, `longValue`, `doubleValue`) go,
/// and `compareTo` of two boxed `Int`s becomes an integer comparison. The decision is made per store (see
/// `scan_boxes`). `seeds` are the locals the caller stored a box into, with the primitive. The rewrite is all
/// or nothing: a boxed value used any other way, or a boxed value left on the stack at the end, leaves the
/// instructions as they are.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:transform
// (derived from kotlinc output: the box of `fold(0)`'s initial value is removed, the accumulator's copy and
// the lambda's unboxing read the `int`; `fold(0.0)` the same with `dstore`/`doubleValue` (fixture `inlslots15u13e`);
// the pinned sources are not fetched here)
/// The rewritten instructions, the locals that now hold a primitive with its kind, and the removed instructions.
type BoxRewrite = (Vec<Insn>, HashMap<i32, char>, Vec<usize>);

/// The rewritten instructions, the locals with their kinds, and for each instruction the number of instructions it
/// became (0 removed, 2 split in two, as `next` becomes `checkcast IntIterator; nextInt`).
fn unbox_erased_locals(
    insns: &[Insn],
    seeds: &[(u32, char)],
    receivers: &[(u32, char)],
    platform_entries: bool,
) -> Option<BoxRewrite> {
    let nexts = progression_next_calls(insns, receivers);
    let scan = scan_boxes(insns, seeds, &nexts, platform_entries)?;
    if scan.boxes == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(insns.len());
    let mut counts = Vec::with_capacity(insns.len());
    for (index, insn) in insns.iter().enumerate() {
        if scan.removed[index] {
            counts.push(0);
            continue;
        }
        match &scan.replaced[index] {
            Some(replacement) => {
                counts.push(replacement.len());
                out.extend(replacement.iter().cloned());
            }
            None => {
                counts.push(1);
                out.push(insn.clone());
            }
        }
    }
    Some((out, scan.unboxed, counts))
}

/// Folds the int comparisons of an inline body whose operands are constants: an `Int` literal argument
/// stored into a parameter's slot that the body never stores to again, or an int constant. The jump becomes
/// a `goto` when the condition holds and is removed otherwise; the code left unreachable is removed, and a
/// `goto` to the next label is dropped. kotlinc runs this pass on the method after inlining (an inlined
/// `getOrElse(2) { .. }` loses its `index >= 0` check).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/ConstantConditionEliminationMethodTransformer.kt:transform
fn fold_constant_conditions(
    insns: Vec<Insn>,
    constants: &HashMap<u32, i32>,
    handlers: &[kt_asm::tree::TryCatchNode],
) -> Vec<Insn> {
    if constants.is_empty() {
        return insns;
    }
    let value = |insn: &Insn| match insn {
        Insn::Var(op::ILOAD, slot) => constants.get(&(*slot as u32)).copied(),
        other => int_constant(other),
    };
    let mut out: Vec<Insn> = Vec::with_capacity(insns.len());
    let mut folded = false;
    for insn in insns {
        let fold = match &insn {
            Insn::Jump(opcode, target) if (op::IF_ICMPEQ..=op::IF_ICMPLE).contains(opcode) => {
                match out.len().checked_sub(2).map(|i| (&out[i], &out[i + 1])) {
                    Some((a, b)) => match (value(a), value(b)) {
                        (Some(a), Some(b)) => Some((
                            2,
                            match *opcode {
                                op::IF_ICMPEQ => a == b,
                                op::IF_ICMPNE => a != b,
                                op::IF_ICMPLT => a < b,
                                op::IF_ICMPGE => a >= b,
                                op::IF_ICMPGT => a > b,
                                _ => a <= b,
                            },
                            *target,
                        )),
                        _ => None,
                    },
                    None => None,
                }
            }
            Insn::Jump(opcode, target) if (op::IFEQ..=op::IFLE).contains(opcode) => {
                out.last().and_then(value).map(|a| {
                    (
                        1,
                        match *opcode {
                            op::IFEQ => a == 0,
                            op::IFNE => a != 0,
                            op::IFLT => a < 0,
                            op::IFGE => a >= 0,
                            op::IFGT => a > 0,
                            _ => a <= 0,
                        },
                        *target,
                    )
                })
            }
            _ => None,
        };
        match fold {
            Some((operands, holds, target)) => {
                folded = true;
                out.truncate(out.len() - operands);
                if holds {
                    out.push(Insn::Jump(op::GOTO, target));
                }
            }
            None => out.push(insn),
        }
    }
    if !folded {
        return out;
    }
    // The code no jump reaches after a `goto`, a return or a throw.
    let mut targets: HashSet<usize> = handlers.iter().map(|handler| handler.handler).collect();
    for insn in &out {
        match insn {
            Insn::Jump(_, target) => {
                targets.insert(*target);
            }
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                targets.insert(*default);
                targets.extend(labels.iter().copied());
            }
            _ => {}
        }
    }
    let mut live: Vec<Insn> = Vec::with_capacity(out.len());
    let mut reachable = true;
    for insn in out {
        match &insn {
            Insn::Label(label) => {
                if targets.contains(label) {
                    reachable = true;
                }
                live.push(insn);
            }
            _ if !reachable => {}
            Insn::Jump(op::GOTO, _)
            | Insn::Op(op::IRETURN..=op::RETURN | op::ATHROW)
            | Insn::TableSwitch { .. }
            | Insn::LookupSwitch { .. } => {
                reachable = false;
                live.push(insn);
            }
            _ => live.push(insn),
        }
    }
    // A `goto` to the label that follows it (through other labels).
    let mut result: Vec<Insn> = Vec::with_capacity(live.len());
    for (index, insn) in live.iter().enumerate() {
        if let Insn::Jump(op::GOTO, target) = insn
            && live[index + 1..]
                .iter()
                .take_while(|next| matches!(next, Insn::Label(_)))
                .any(|next| matches!(next, Insn::Label(label) if label == target))
        {
            continue;
        }
        result.push(insn.clone());
    }
    result
}

/// Expands a call of an inline function of a library. The receiver (of an extension) and the value
/// arguments are evaluated into the slots of the method's parameters, and the lambda literals are
/// given to the body as the lambda parameters are called. Returns the descriptor of the result.
pub fn expand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    type_args: &[Type],
    receiver: Option<&Expr<'a>>,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    // A value class of the module that reaches a type parameter of the inlined body (`xs.fold(Sku("")) { .. }`,
    // `xs.filter { .. }` over `List<Sku>`, `q.let { it }`) must be boxed with `box-impl` wherever the body sees
    // it as `T`, and unboxed where the lambda reads it. The expansion passes the underlying value instead (it
    // printed `a` where kotlinc prints `Sku(code=a)`, and a `VerifyError` for `fold` over a value class over
    // `Int`; derived from kotlinc output, sweep `c01`), so it is refused (row 15u39e10a).
    if !function.type_params.is_empty() {
        let mut mentioned: Vec<Type> = type_args.to_vec();
        mentioned.extend(receiver.map(|r| r.ty()));
        mentioned.extend(args.iter().filter_map(|argument| match argument {
            kt_front::fir::Argument::Value(value) => Some(value.ty()),
            _ => None,
        }));
        let mentions_any = mentioned.iter().any(mentions_module_value_class);
        // `filterIsInstance` is lowered over a `List`, `MutableList`, `Iterable` and `Array` receiver (row 15u39e10i2,
        // 15u39e10i6); a `Set` or `Collection` receiver is not (row 15u39e10i6).
        let lowered_receiver = receiver.is_some_and(|r| {
            matches!(r.ty(), Type::Class { id, .. }
                if matches!(id.internal_name().as_str(),
                    "kotlin/collections/List" | "kotlin/collections/MutableList" | "kotlin/collections/Iterable" | "kotlin/Array"))
        });
        if mentions_any && function.name == "filterIsInstance" && !lowered_receiver {
            return Err(
                "filterIsInstance: over a Set or Collection receiver of a value class of the module is not lowered yet (row 15u39e10i6)"
                    .to_owned(),
            );
        }
        if mentions_any
            && !(mentioned.iter().all(lifted_position)
                && (lifted_function(function.name.as_str())
                    || unboxed_result_class(receiver, function.name.as_str()).is_some()
                    || result_list_getter(receiver, function.name.as_str())))
        {
            return Err(format!(
                "{}: an inline library call over a value class of the module is not boxed yet (row 15u39e10i, 15u39e10a2b1, 15u39e10a2b1g)",
                function.name
            ));
        }
    }
    // Whether a library expansion is open around this one: the lambdas inside it reserve their spills.
    code.library_depth += 1;
    // A later expansion among a constructor's arguments has its `new; dup` under it too.
    let uninitialized_below = code.uninitialized_below;
    let references_before = code.reference_markers.len();
    // A type argument that is a reified parameter of the user inline function being expanded is its call's type
    // (`xs.filterIsInstance<T>()` in `typedMap<Id>`: the library's `is T` checks `Id`, sweep `d33`).
    let type_args: Vec<Type> = type_args
        .iter()
        .map(|ty| code::substitute_reified(ty, &code.reified))
        .collect();
    // The discarded flag of an enclosing inline lambda is kept aside while this call is lowered: this call's own
    // lambda sets it for itself, and it would otherwise replace the enclosing lambda's flag (`run { ..map { } }` as
    // a statement took the value path, row 15u35a2cb). Derived from kotlinc output, probe `a` of row 15u35a2cb.
    let outer_lambda_discarded = code.lambda_discarded;
    let expanded = expand_call(
        code, facades, function, &type_args, receiver, args, call_line,
    );
    code.lambda_discarded = outer_lambda_discarded;
    code.uninitialized_below = uninitialized_below;
    // The lambdas made from this call's callable references are gone: their addresses are free.
    for key in code.reference_markers.split_off(references_before) {
        code.lambda_markers.remove(&key);
        code.lambda_marker_slots.remove(&key);
    }
    code.library_depth -= 1;
    expanded
}

/// Whether a call is `Result.fold(onSuccess = f, onFailure = { .. })` with `onSuccess` a function value rather than a
/// lambda literal (`thenTry`'s `fold(onSuccess = f, ..)`). kotlinc's `invoke` of `f` returns the boxed `Result` as an
/// `Object`, so the expansion joins a boxed value: the `onFailure` lambda's unboxed `Result` is boxed (`box-impl`),
/// and the call's value is `checkcast kotlin/Result; unbox-impl` after the join. Derived from kotlinc output (probes
/// `p2` of row 15u39e12b: `a1`, `a5`, `a6`, `a7`, `a8`; `a4` and `a9` with a literal `onSuccess` are not boxed).
pub(crate) fn fold_of_function_value(function: &FunctionSymbol<'_>, args: &[Argument<'_>]) -> bool {
    function.name == "fold"
        && function.flags.inline
        && matches!(&function.receiver, Some(Type::Class { id, .. }) if id.internal_name() == "kotlin/Result")
        && matches!(args, [Argument::Value(on_success), Argument::Value(Expr::Lambda(_))]
            if !matches!(on_success, Expr::Lambda(_)))
}

/// The library inline functions over a value class of the module that are lowered (row 15u39e10a). Each one is
/// measured on the grid `target/e10a/grid` (probes of `List<Sku>`, `List<Qty>`, `List<Cents>`), derived from kotlinc
/// output. A function that is not listed is refused, as are shapes outside `lifted_position`.
const LIFTED_FUNCTIONS: &[&str] = &[
    "buildList",
    "buildMap",
    "filterValues",
    "compareBy",
    "count",
    "listOf",
    "maxBy",
    "associate",
    "associateBy",
    "filter",
    "any",
    "find",
    "firstOrNull",
    "forEach",
    "filterIsInstance",
    "fold",
    "getOrElse",
    "getOrPut",
    "groupingBy",
    "groupBy",
    "ifEmpty",
    "let",
    "map",
    "mapNotNull",
    "maxByOrNull",
    "minByOrNull",
    "mapValues",
    "onEach",
    "reduce",
    "runCatching",
    "success",
    "failure",
    "set",
    "sortedBy",
    "sortedByDescending",
    "sumOf",
    "takeIf",
    "run",
    "with",
    "zip",
    "mutableListOf",
    "mapCatching",
    "recover",
    "all",
];

/// Whether `getOrThrow()` of a non-null `Result` over a reference that mentions a value class of the module (`Result<List<Token>>`)
/// is lowered: its erased value is cast to the class of the result (`checkcast java/util/List`), and the join of a `fold`
/// is unboxed where it is read (`library::fold_of_function_value`). Derived from kotlinc output (probe `p3` of row
/// 15u39e12b: `lst`, `direct`, `cnt`, `viaMap`).
fn result_list_getter(receiver: Option<&Expr<'_>>, name: &str) -> bool {
    if name != "getOrThrow" {
        return false;
    }
    matches!(receiver.map(Expr::ty), Some(Type::Class { id, args, .. })
        if id.internal_name() == "kotlin/Result"
            && matches!(args.as_slice(), [kt_front::types::TypeArg::Type(_, value)]
                if !code::is_module_value_class(value) && code::descriptor(value).is_ok_and(|d| d.starts_with('L') || d.starts_with('['))))
}

/// Whether a call is `getOrThrow()` of a `kotlin.Result` receiver: the Kotlin inline function of `kotlin/ResultKt`
/// (`throwOnFailure(value); value as T`). kotlinc copies its receiver and writes the return's line again at the
/// return instruction (derived from kotlinc output, probe `p1` of row 15u39e12b1).
pub(crate) fn is_result_get_or_throw(receiver: Option<&Expr<'_>>, name: &str) -> bool {
    name == "getOrThrow" && is_result_receiver(receiver)
}

/// Whether a call is `getOrThrow()` or `getOrDefault(..)` of a `kotlin.Result` receiver: the Kotlin inline functions of
/// `kotlin/ResultKt`, whose erased value is cast at the return (`code::closing_line_of`).
pub(crate) fn is_result_erased_member(receiver: Option<&Expr<'_>>, name: &str) -> bool {
    matches!(name, "getOrThrow" | "getOrDefault") && is_result_receiver(receiver)
}

fn is_result_receiver(receiver: Option<&Expr<'_>>) -> bool {
    matches!(receiver.map(Expr::ty), Some(Type::Class { id, .. }) if id.internal_name() == "kotlin/Result")
}

/// The value class of the module that `Result<Email>.getOrThrow()` and `getOrDefault(..)` return: a non-null value
/// class over a reference (`Email(val raw: String)`). The erased value is cast to the class and unboxed, as kotlinc
/// does (`checkcast Email; unbox-impl`; derived from kotlinc output, probe `p1` of row 15u39e10i9c). A primitive
/// underlying (`Qty(val units: Int)`) and a nullable class are not lowered.
fn unboxed_result_class(receiver: Option<&Expr<'_>>, name: &str) -> Option<(String, String)> {
    if !matches!(name, "getOrThrow" | "getOrDefault") {
        return None;
    }
    let Type::Class { id, args, .. } = receiver?.ty() else {
        return None;
    };
    if id.internal_name() != "kotlin/Result" {
        return None;
    }
    let [kt_front::types::TypeArg::Type(_, value)] = args.as_slice() else {
        return None;
    };
    match value {
        Type::Class {
            id: class,
            nullable: false,
            ..
        } if code::is_module_value_class(value) => code::value_class_underlying(class)
            .filter(|underlying| underlying.starts_with('L'))
            .map(|underlying| (class.internal_name(), underlying)),
        _ => None,
    }
}

/// Whether a lambda returns a value class of the module over a primitive (`{ acc, q -> Qty(..) }` of `fold`).
fn lambda_returns_primitive_value_class(lambda: &Lambda<'_>) -> bool {
    lambda::function_types(&lambda.ty).is_ok_and(|(_, ret)| code::is_primitive_value_class(&ret))
}

/// Whether a library inline function is lowered over these value-class type arguments. The primitive
/// underlyings (`Qty(val units: Int)`, `Cents(val raw: Long)`) are lowered too (row 15u39e10a2: `fold`, `reduce`,
/// `mapNotNull`, `takeIf`, derived from kotlinc output, fixture `vcprimlib15u39e10a2`).
fn lifted_function(name: &str) -> bool {
    LIFTED_FUNCTIONS.contains(&name)
}

/// Whether a type is one the lowered library shapes take: a value class of the module itself, or a collection
/// (`List`, `Iterable`, `Set`, `Collection`, `Array`, `Result`) whose arguments are such types or do not mention a
/// value class. A value class inside another class (`IndexedValue<Sku>`, `Pair<Sku, _>`) is refused.
/// Whether a type is or mentions a nullable value class of the module (`Word?`, `List<Word?>`).
fn lifted_position(ty: &Type) -> bool {
    if !mentions_module_value_class(ty) {
        return true;
    }
    match ty {
        Type::Class { .. } if code::is_module_value_class(ty) => true,
        Type::Class { id, args, .. } => {
            let internal = id.internal_name();
            // The type arguments are lifted positions themselves (`Pair<Sku, Qty>`, `Map.Entry<Sku, Qty>` of
            // `map { Pair(it.key, it.value) }`, `Function1<Sku, _>`). A user generic class (`Event<Payload>`) is
            // not: its `toString` and `copy` of a value class field are not lowered (rows 15u39e10a2a, 15u39e10a2b1).
            let arguments_lifted = args.iter().all(|arg| match arg {
                kt_front::types::TypeArg::Type(_, inner) => lifted_position(inner),
                kt_front::types::TypeArg::Star => true,
            });
            matches!(
                internal.as_str(),
                "kotlin/collections/List"
                    | "kotlin/collections/MutableList"
                    | "kotlin/collections/Iterable"
                    | "kotlin/collections/Collection"
                    | "kotlin/collections/Set"
                    | "kotlin/collections/MutableSet"
                    | "kotlin/Array"
                    | "kotlin/Result"
                    | "kotlin/collections/Grouping"
                    | "kotlin/collections/Map"
                    | "kotlin/collections/MutableMap"
                    | "java/util/LinkedHashMap"
                    | "java/util/HashMap"
            ) || (matches!(
                internal.as_str(),
                "kotlin/Pair" | "kotlin/Triple"
                    | "java/util/Map$Entry"
                    | "kotlin/collections/Map$Entry"
                    | "kotlin/collections/MutableMap$MutableEntry"
            ) && arguments_lifted)
                || (internal
                    .strip_prefix("kotlin/Function")
                    .is_some_and(|n| n.parse::<u32>().is_ok())
                    && arguments_lifted)
                // A user generic class over lifted arguments (`Event<Payload>`, `Box<Meters>`): its members are
                // lowered with the value class fields as their underlying values (rows 15u39e10a2b, 15u39e10a2b1).
                || (!internal.starts_with("kotlin/") && !internal.starts_with("java/") && !args.is_empty()
                    && arguments_lifted)
        }
        Type::Flexible(lower, upper) => lifted_position(lower) && lifted_position(upper),
        _ => false,
    }
}

/// Whether a type is, or has among its type arguments, a value class of the module.
pub fn mentions_module_value_class(ty: &Type) -> bool {
    match ty {
        Type::Class { args, .. } => {
            code::is_module_value_class(ty)
                || args.iter().any(|arg| match arg {
                    kt_front::types::TypeArg::Type(_, inner) => mentions_module_value_class(inner),
                    kt_front::types::TypeArg::Star => false,
                })
        }
        Type::Flexible(lower, upper) => {
            mentions_module_value_class(lower) || mentions_module_value_class(upper)
        }
        _ => false,
    }
}

/// The values an inlined lambda's method takes: the lambda's captures, and the captures of the local
/// functions its body calls that it does not take itself. A recursive call of the local function that
/// the lambda is in (`fun f(n) = memo.getOrPut(n) { f(n - 1) }`) has no closure while the function is
/// checked, so the lambda's captures lack the function's values (`memo`). kotlinc's marker shift counts
/// them: its `answer$iv` follows the marker (fixture `localrec15u31a`, derived from kotlinc output).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/inlineCodegenUtils.kt:calcMarkerShift
fn captured_values(lambda: &Lambda<'_>, facades: &Module<'_>) -> Vec<kt_front::fir::Capture> {
    let mut values = lambda.captures.clone();
    for key in &lambda.local_calls {
        if let Some((_, _, captures)) = facades.local_function(*key) {
            for capture in captures {
                if !values.iter().any(|value| same_capture(value, &capture)) {
                    values.push(capture);
                }
            }
        }
    }
    values
}

/// Whether two captures are the same value (a local, the receiver of a key, or `this`).
fn same_capture(a: &kt_front::fir::Capture, b: &kt_front::fir::Capture) -> bool {
    use kt_front::fir::Capture;
    match (a, b) {
        (Capture::Local { id: x, .. }, Capture::Local { id: y, .. }) => x == y,
        (Capture::Receiver { key: x, .. }, Capture::Receiver { key: y, .. }) => x == y,
        (Capture::This, Capture::This) => true,
        _ => false,
    }
}

/// Whether an inline lambda of the call hoists a captured local of an anonymous object into a slot of its own
/// (`captured_fields`). kotlinc then stores the receiver uncast and casts the lambda's copy after the hoist
/// (derived from kotlinc output, probe `sharedinc15r44g3b`: `aload_0; astore_1; aload_0; getfield $x; istore_2;
/// aload_1; checkcast; astore_3`). Row 15r44g3b2.
fn lambda_hoists_captured(code: &Code<'_>, lambdas: &HashMap<u32, Rc<Lambda<'_>>>) -> bool {
    !code.in_reference
        && code.this_class.is_some()
        && lambdas.values().any(|lambda| {
            lambda.captures.iter().any(|capture| {
                matches!(capture, kt_front::fir::Capture::Local { id, .. } if code.captured_fields.contains_key(id))
            })
        })
}

fn expand_call<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    type_args: &[Type],
    receiver: Option<&Expr<'a>>,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    let expected = code.call_result.take();
    let nullable_value_result = code.nullable_value_result.take();
    let unboxed_result = unboxed_result_class(receiver, function.name.as_str());
    let fold_function_value = fold_of_function_value(function, args);
    let erased_argument = std::mem::take(&mut code.erased_inline_argument);
    let erased_result = std::mem::take(&mut code.erased_result);
    let erased_println = std::mem::take(&mut code.erased_println_result);
    // The erased-box flag of an enclosing call is kept aside while this call's lambdas are lowered.
    let outer_erased_box = std::mem::take(&mut code.lambda_erased_box);
    let call_discarded = std::mem::take(&mut code.call_discarded);
    let println_argument = std::mem::take(&mut code.println_argument_call);
    let println_inline = std::mem::take(&mut code.println_inline_call);
    let stacked_inline = std::mem::take(&mut code.stacked_inline_receiver);
    // The comparator of a `sortedWith` on a platform element (`code.platform_comparator_argument`).
    let platform_argument = std::mem::take(&mut code.platform_comparator_argument);
    let array_init_library = std::mem::take(&mut code.array_init_library_call);
    let closed_before = code.closed_count();
    let boxed_branch = std::mem::take(&mut code.boxed_branch);
    // An expansion of a library function is nested in the expansion of the caller's inline function too.
    code.expansions += 1;
    // The instructions of this expansion start here: an `Int` boxed into an erased local of the body is
    // unboxed when the body is written (`unbox_erased_locals`).
    let emit_start = code.insn_count();
    // The expansion is the not-null branch of a safe access (`dup; ifnull`) in the last few instructions.
    let after_null_test = code.insns()[..emit_start]
        .iter()
        .rev()
        .filter(|insn| !matches!(insn, Insn::Label(_)))
        .take(4)
        .any(|insn| matches!(insn, Insn::Jump(op::IFNULL, _)));
    let mut boxed_slots: Vec<(u32, char)> = Vec::new();
    // The locals of the expansion that hold an `int` after the unboxing, which their table entries describe.
    let mut unboxed_slots: HashMap<i32, char> = HashMap::new();
    // The wide (`J`, `D`) locals that an unboxing made of a one-slot `Object`: each takes one more slot, so
    // the body's slots above it move up by one (`fold(0.0)`'s accumulator, fixture `inlslots15u13e`).
    let mut wide_slots: Vec<i32> = Vec::new();
    let defer_call_line = std::mem::take(&mut code.defer_call_line);
    let inline_right_after_inline = std::mem::take(&mut code.inline_right_after_inline);
    let field_store_line = std::mem::take(&mut code.field_store_line);
    // The receiver expansion of a field initializer's inline call: the field's line stays at its
    // start, and its own line goes to its receiver's load.
    let field_receiver_line = std::mem::take(&mut code.field_receiver_line);
    // An expansion that is an argument evaluated in place: the call that it is an argument of has
    // marked its line already, before its arguments, so the return of this one has no line.
    let in_place_argument = std::mem::take(&mut code.in_place_argument);
    let call_line_marked = std::mem::take(&mut code.call_line_marked);
    // The expansions in this one's lambdas have no constructor under them.
    let uninitialized_below = std::mem::take(&mut code.uninitialized_below);
    let stacked_call_line = std::mem::take(&mut code.stacked_call_line);
    let initializer_value = std::mem::take(&mut code.initializer_value);
    let object_spread = std::mem::take(&mut code.object_spread);
    let no_return_line = std::mem::take(&mut code.no_return_line);
    let stored_expansion = std::mem::take(&mut code.stored_expansion);
    let initializer_expansion = std::mem::take(&mut code.initializer_expansion);
    let returned_expansion = std::mem::take(&mut code.returned_expansion);
    let local_initializer = std::mem::take(&mut code.local_initializer);
    let chain_inline_receiver = std::mem::take(&mut code.chain_inline_receiver);
    // Whether the expansion is the value of a condition that is jumped on.
    let in_condition = std::mem::take(&mut code.in_condition);
    let in_loop_condition = in_condition && std::mem::take(&mut code.in_loop_condition);
    let part = function
        .flags
        .body_class
        .clone()
        .ok_or_else(|| format!("{}: a library function without its class", function.name))?;
    let mut passed: Vec<Passed<'_, 'a>> = Vec::new();
    // A bound reference whose receiver is a field (`stored::set`): the receiver is evaluated once, into a
    // temporary, when the lambda is inlined, and the lambda's receiver is that temporary.
    let mut bound_receivers: Vec<(LocalId, Expr<'a>)> = Vec::new();
    let mut descriptors: Vec<String> = Vec::new();
    let mut types: Vec<Type> = Vec::new();
    if let Some(receiver) = receiver {
        let ty = function
            .receiver
            .clone()
            .ok_or_else(|| format!("{}: a receiver is not declared", function.name))?;
        // A platform `Int!`/`Long!` receiver of an inline `let`/`also` is stored as its wrapper (see the push below).
        let wrapper = index0_receiver_is_platform_wrapper(function, receiver)
            .then(|| code::descriptor(&ty).map(|d| crate::lambda::boxed(&d)))
            .transpose()?;
        descriptors.push(match wrapper {
            Some(boxed) => boxed,
            None => code::descriptor(&ty)?,
        });
        types.push(ty);
        passed.push(Passed::Value(receiver));
    }
    if args.len() != function.params.len() {
        return Err(format!(
            "{}: the arguments do not match the parameters",
            function.name
        ));
    }
    for (index, (argument, parameter)) in args.iter().zip(&function.params).enumerate() {
        if let Argument::Vararg(elements, _) = argument {
            descriptors.push(code::parameter_descriptor(parameter)?);
            types.push(parameter.ty.clone());
            passed.push(Passed::Vararg(elements));
            continue;
        }
        if let Argument::Default = argument {
            descriptors.push(code::parameter_descriptor(parameter)?);
            types.push(parameter.ty.clone());
            passed.push(Passed::Default(index));
            continue;
        }
        let Argument::Value(value) = argument else {
            return Err(format!(
                "{}: only plain arguments of a library inline function are lowered yet",
                function.name
            ));
        };
        descriptors.push(code::parameter_descriptor(parameter)?);
        types.push(parameter.ty.clone());
        passed.push(match value {
            Expr::Lambda(lambda) => Passed::Lambda(Rc::clone(lambda)),
            Expr::CallableReference {
                target: CallableTarget::Constructor(function),
                bound: None,
                ty,
                line,
                ..
            } => {
                let lambda = reference_lambda(function, true, None, ty, *line)?;
                for (index, id) in lambda.parameters.iter().enumerate() {
                    code.names.insert(*id, format!("p{index}"));
                }
                Passed::Lambda(Rc::new(lambda))
            }
            Expr::CallableReference {
                target: CallableTarget::Function(function),
                bound: None,
                ty,
                line,
                ..
            } => {
                let lambda = reference_lambda(function, false, None, ty, *line)?;
                // kotlinc names the parameters of a reference `p0`, `p1`, ...
                for (index, id) in lambda.parameters.iter().enumerate() {
                    code.names.insert(*id, format!("p{index}"));
                }
                Passed::Lambda(Rc::new(lambda))
            }
            // A member bound to a local (`xs.map(m::apply)`) is inlined as a call on the local, which
            // kotlinc reads where it is, with no class of its own.
            Expr::CallableReference {
                target: CallableTarget::Function(function),
                bound: Some(receiver),
                ty,
                line,
                ..
            } if matches!(receiver.as_ref(), Expr::GetLocal { .. })
                && bound_member_or_extension(function) =>
            {
                let lambda = reference_lambda(function, false, Some(receiver), ty, *line)?;
                for (index, id) in lambda.parameters.iter().enumerate() {
                    code.names.insert(*id, format!("p{index}"));
                }
                Passed::Lambda(Rc::new(lambda))
            }
            // A member bound to any other receiver (`stored::set`, a property of `this`; `"x"::equals`, a
            // constant) is inlined the same way, its receiver spilled into a temporary when the lambda is
            // inlined (`bound_receivers`). Kotlin: compiler/ir/ir.inline/src/org/jetbrains/kotlin/ir/inline/FunctionInlining.kt:evaluateArguments
            // (a bound value is a temporary unless it is an immutable `IrGetValue`, the local or `this` case above).
            Expr::CallableReference {
                target: CallableTarget::Function(function),
                bound: Some(receiver),
                ty,
                line,
                ..
            } if !matches!(receiver.as_ref(), Expr::This { .. })
                && bound_member_or_extension(function) =>
            {
                let id = reference_local_id();
                let local = Expr::GetLocal {
                    id,
                    ty: receiver.ty(),
                    line: *line,
                };
                let lambda = reference_lambda(function, false, Some(&local), ty, *line)?;
                bound_receivers.push((id, receiver.as_ref().clone()));
                for (index, id) in lambda.parameters.iter().enumerate() {
                    code.names.insert(*id, format!("p{index}"));
                }
                Passed::Lambda(Rc::new(lambda))
            }
            Expr::CallableReference {
                target: CallableTarget::Property(property),
                bound: None,
                ty,
                line,
                ..
            } => {
                let lambda = property_lambda(property, ty, *line)?;
                for (index, id) in lambda.parameters.iter().enumerate() {
                    code.names.insert(*id, format!("p{index}"));
                }
                Passed::Lambda(Rc::new(lambda))
            }
            // A lambda parameter of a user inline function, passed on by name to a library inline function
            // (`xs.map(f)`), is read as a value, which the copy does not hold: refused, row 15u21a3b. Its
            // inlined form differs from kotlinc's (the marker is named after the library function, the
            // lambda's parameter after the library's, the line table differs).
            Expr::GetLocal { id, .. }
                if code.params.contains_key(id)
                    && !code.slots.contains_key(id)
                    && !code.captured_fields.contains_key(id) =>
            {
                let (pending, lambda) = code.params[id].clone();
                code.by_name_lambdas.insert(
                    std::ptr::from_ref(lambda.as_ref()) as usize,
                    (pending, code.callee.clone()),
                );
                Passed::Lambda(lambda)
            }
            other => Passed::Value(other),
        });
    }
    let result = code::return_descriptor(&function.return_type)?;
    // The metadata's JVM descriptor states the parameters a value class is passed as (`J` for a
    // `Duration`), which the computed descriptor does not know.
    let descriptor = match &function.jvm_descriptor {
        Some(stated) if crate::access::split(stated).0.len() == descriptors.len() => {
            descriptors = crate::access::split(stated).0;
            stated.clone()
        }
        // An inline member of a library class: its method's descriptor leaves out the receiver,
        // which is its `this`.
        Some(stated)
            if receiver.is_some()
                && crate::access::split(stated).0.len() + 1 == descriptors.len() =>
        {
            stated.clone()
        }
        _ => format!("({}){result}", descriptors.concat()),
    };
    let jvm_name = function
        .jvm_name
        .clone()
        .unwrap_or_else(|| function.name.clone());
    let library = facades.library_method(&part, &jvm_name, &descriptor)?;

    let mut slot_of = Vec::new();
    let mut next_parameter = 0;
    for descriptor in &descriptors {
        slot_of.push(next_parameter);
        next_parameter += Kind::width(descriptor);
    }
    // A lambda the body only passes on as a value (`transform` of `String.replace(regex, transform)`, given to
    // `Regex.replace`) is an object made before the expansion, stored like any other argument: the body does
    // not call it. The body calls a lambda when its parameter is loaded and the next call is `invoke`.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
    // A parameter passed on to an instance method (`Regex.replace`) is materialized; one passed to a static
    // call (`compareByDescending`, an inlined library function) keeps its inlined form.
    let calls_parameter = |slot: u32| -> bool {
        let insns = &library.code.insns;
        insns.iter().enumerate().any(|(index, insn)| {
            matches!(insn, Insn::Var(op::ALOAD, loaded) if *loaded as u32 == slot)
                && (invoked_from_stack(insns, index)
                    || insns[index + 1..]
                        .iter()
                        // A parameter's null check (`Intrinsics.checkNotNullParameter`) is not its use.
                        .find(|next| match next {
                            Insn::Method(_, owner, ..) => owner != "kotlin/jvm/internal/Intrinsics",
                            Insn::InvokeDynamic(..) => true,
                            _ => false,
                        })
                        .is_some_and(|next| match next {
                            Insn::Method(op::INVOKEINTERFACE, owner, name, _, _) => {
                                name == "invoke"
                                    && owner.starts_with("kotlin/jvm/functions/Function")
                            }
                            Insn::Method(op::INVOKESTATIC, ..) => true,
                            // A constructor taking it (`compareByDescending$1(selector)`) keeps it inlined too.
                            Insn::Method(op::INVOKESPECIAL, _, name, _, _) => name == "<init>",
                            _ => false,
                        }))
        })
    };
    let receiver_offset = usize::from(receiver.is_some());
    for (index, parameter) in passed.iter_mut().enumerate() {
        let Passed::Lambda(_) = parameter else {
            continue;
        };
        let slot = slot_of[index];
        if index < receiver_offset || calls_parameter(slot) {
            continue;
        }
        if let Some(Argument::Value(value)) = args.get(index - receiver_offset) {
            *parameter = Passed::Value(value);
        }
    }
    let mut defaults: HashMap<usize, Vec<Insn>> = HashMap::new();
    if passed
        .iter()
        .any(|parameter| matches!(parameter, Passed::Default(_)))
    {
        let default_descriptor = format!("({}I{OBJECT}){result}", descriptors.concat());
        let default_method =
            facades.library_method(&part, &format!("{jvm_name}$default"), &default_descriptor)?;
        for (index, parameter) in passed.iter().enumerate() {
            if let Passed::Default(parameter_index) = parameter {
                let bit = 1i32 << *parameter_index;
                let value = default_value(
                    &default_method.code,
                    next_parameter,
                    bit,
                    slot_of[index] as i32,
                )?;
                defaults.insert(index, value);
            }
        }
    }
    let mut lambda_slots: HashMap<u32, Rc<Lambda<'a>>> = HashMap::new();
    // A function with a body of its own that returns a value of its own (`map { }`'s list) is not a
    // `Unit` expansion for its `Unit` lambda.
    let returns_value = !library.inline_only && !descriptor.ends_with(")V");
    // A `void` library function with a lambda parameter whose value is not `Unit` (`sortBy { }`): its body's `return`
    // writes no line of its own (derived from kotlinc output, probe `p1`).
    let void_with_lambda = !library.inline_only
        && !returns_value
        && passed
            .iter()
            .any(|parameter| matches!(parameter, Passed::Lambda(_)));
    let unit_expansion = !returns_value
        && passed.iter().any(|parameter| match parameter {
            Passed::Lambda(lambda) => lambda::function_types(&lambda.ty)
                .is_ok_and(|(_, ret)| matches!(&ret, Type::Class { id, .. } if id.internal_name() == "kotlin/Unit")),
            Passed::Value(_) | Passed::Vararg(_) | Passed::Default(_) => false,
        });
    for (index, parameter) in passed.iter().enumerate() {
        if let Passed::Lambda(lambda) = parameter {
            lambda_slots.insert(slot_of[index], Rc::clone(lambda));
        }
    }
    // A receiver that is a local of the caller is read from the local's own slot, with no copy, when
    // the body reads its parameter slot once and never stores into it (kotlinc does the same).
    let stored = stored_slots(&library.code);
    let loads = load_counts(&library.code);
    let mut aliases: HashMap<u32, u16> = HashMap::new();
    // A local of a subtype of the parameter is read in place, and cast to the parameter's class at its
    // first load, as kotlinc's inliner casts the argument where the body reads it.
    let mut pending_casts: HashMap<u32, String> = HashMap::new();
    // A call with a default argument stores its receiver first, as kotlinc does, since the default's code runs
    // before the body.
    let has_defaults = passed
        .iter()
        .any(|parameter| matches!(parameter, Passed::Default(_)));
    // A local receiver is copied, not aliased, when a later argument is an expression that is not a local or a
    // constant (`e.lowercase(ROOT)`: kotlinc stores `e` into the expansion's `$this` temp first).
    // In a method whose in-place pass is rejected (`code::inplace_blocked`), kotlinc stores every argument of an
    // `@InlineOnly` call, the receiver too (`m["b"] = 2` is `aload_0; astore_1; ldc "b"; astore_2; ..`).
    let copied_receiver = (passed.len() > 1
        && (library.inline_only && (code::inplace_blocked(code) || !code.operands.is_empty())
            || passed.iter().skip(1).any(|parameter| {
                matches!(parameter, Passed::Value(value)
                    if !matches!(value, Expr::GetLocal { .. } | Expr::Const { .. }))
            })))
        // `Result<T>.getOrThrow()` is a Kotlin inline function (`kotlin/ResultKt`, not an `-impl` member): kotlinc
        // stores its receiver in the body's own local, even when it is a local of the caller, because the body
        // reads it twice (`aload_0; astore_1; aload_1; throwOnFailure; aload_1; checkcast`). Derived from kotlinc
        // output (probe `p1` of row 15u39e12b1: `g`, `h`, and the lambda `it.getOrThrow()` of `e`).
        || is_result_get_or_throw(receiver, function.name.as_str());
    for (index, parameter) in passed.iter().enumerate() {
        if let Passed::Value(Expr::GetLocal { id, .. }) = parameter
            && !has_defaults
            && !(index == 0 && copied_receiver)
            && !stored.contains(&slot_of[index])
            && loads.contains_key(&slot_of[index])
            && matches!(types[index], Type::Class { .. })
            && !code.shared_locals.contains(id)
            && let Some((local_slot, local_descriptor)) = code.slots.get(id).cloned()
            && (local_descriptor.starts_with('L')
                // A primitive array parameter read twice by the body (`s.copyOf()` of `DoubleArray`) is read in place too,
                // kotlinc's `$this` alias; without it the second read used a slot that was never stored (a VerifyError).
                || local_descriptor.starts_with('[')
                || crate::code::is_value_class_type(&types[index]))
            && first_load(&library.code) == Some(slot_of[index])
        {
            // A single argument, the receiver, that the body reads more than once is read in place too: kotlinc
            // inlines the local itself when no other argument can change it (derived from kotlinc output:
            // `val r = runCatching { 5 }; println(r.getOrNull())` reads `r`'s slot three times, fixture `printlnwide15u22c1`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
            if local_descriptor == descriptors[index]
                && (loads.get(&slot_of[index]) == Some(&1)
                    || (passed.len() == 1 && loads.contains_key(&slot_of[index])))
            {
                aliases.insert(slot_of[index], local_slot);
            } else if local_descriptor.starts_with('L')
                && descriptors[index].starts_with('L')
                && !descriptors[index].starts_with("[")
                // A cast value read twice (`isNullOrBlank` of a `String?` local, as a
                // `CharSequence?`) is no plain load: kotlinc stores it in the body's own local
                // (derived from kotlinc output: `aload_1; checkcast; astore_2`, `UriKt.appendToPath`).
                && loads.get(&slot_of[index]) == Some(&1)
            {
                aliases.insert(slot_of[index], local_slot);
                let class = descriptors[index][1..descriptors[index].len() - 1].to_owned();
                pending_casts.insert(slot_of[index], class);
            }
        }
    }
    // A class `this` argument read once in the body is read from the `this` slot, with no copy, as a
    // local is (derived from kotlinc output: `synchronized(this) { .. }` in an object's method is
    // `aload_0; astore_3; aload_3; monitorenter`, not a copy of `this` into the body's first slot).
    for (index, parameter) in passed.iter().enumerate() {
        if let Passed::Value(Expr::This {
            target: kt_front::fir::ThisTarget::Class(_),
            ..
        }) = parameter
            && !has_defaults
            && !(index == 0 && copied_receiver)
            && !stored.contains(&slot_of[index])
            && loads.get(&slot_of[index]) == Some(&1)
            && first_load(&library.code) == Some(slot_of[index])
            && !code.is_lambda
            && let Some(this_slot) = code.this_slot
            // A supertype parameter (`lock: Any`) takes `this` as it is: an upcast needs no cast.
            && descriptors[index].starts_with('L')
            && !descriptors[index].starts_with('[')
            && !crate::code::is_value_class_type(&types[index])
            && code.this_class.is_some()
        {
            aliases.insert(slot_of[index], this_slot);
        }
    }
    // An inline (function-typed) parameter, or a parameter of an `@InlineOnly` function other than its
    // receiver, whose argument is a local of the caller reads that local: kotlinc passes the local
    // itself, with no copy and no entry in the table (`b.map(nextFn)` reads `nextFn`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
    // The parameters that read a local of the caller take no slot of the body.
    let mut remapped: HashMap<u32, u32> = HashMap::new();
    let first_value = usize::from(receiver.is_some());
    for (index, parameter) in passed.iter().enumerate().skip(first_value) {
        let Some(declared) = function.params.get(index - first_value) else {
            continue;
        };
        let inline_parameter = lambda::is_function_type(&declared.ty) && !declared.noinline;
        // A value of a type parameter's type given to a function with a lambda (`with(receiver: T) { }`) is
        // copied to the body's own local, not read from the caller's (derived from kotlinc output:
        // `aload_1; astore_2`); `plusElement(element: T)` reads the caller's local.
        let copied_for_lambda = matches!(declared.ty, Type::Param { .. })
            && function
                .params
                .iter()
                .any(|p| lambda::is_function_type(&p.ty));
        if let Passed::Value(Expr::GetLocal { id, .. }) = parameter
            && (inline_parameter || (library.inline_only && !copied_for_lambda))
            && !has_defaults
            && !aliases.contains_key(&slot_of[index])
            && !stored.contains(&slot_of[index])
            // A shared local's slot holds its `Ref` cell, not the argument's value (row 15r44g).
            && !code.shared_locals.contains(id)
            && let Some((local_slot, local_descriptor)) = code.slots.get(id).cloned()
        {
            let reference =
                |descriptor: &str| descriptor.starts_with('L') || descriptor.starts_with('[');
            // A value class of the module given to an erased type parameter is boxed by its `box-impl` where it
            // is stored, so the caller's local is not read in place (`Result.success(t)`: `aload_0; box-impl`).
            let erased_module_value = matches!(types[index], Type::Param { .. })
                && matches!(parameter, Passed::Value(value) if code::is_module_value_class(&value.ty()));
            let no_boxing = if reference(&local_descriptor) {
                reference(&descriptors[index])
                    && !crate::code::is_value_class_type(&types[index])
                    && !erased_module_value
            } else {
                local_descriptor == descriptors[index]
            };
            if no_boxing {
                aliases.insert(slot_of[index], local_slot);
                remapped.insert(slot_of[index], Kind::width(&descriptors[index]));
            }
        }
    }
    // A receiver is evaluated before the body's locals are reserved, as kotlinc does: a receiver that is
    // itself an inline call takes the slots from the caller's first free one, and the body's locals come
    // after its value is on the stack.
    let saved_slots = code.save_slots();
    // An expansion that is an argument of an `@InlineOnly` call keeps its parameters' slots after it
    // ends (`with(xs.map { }) { }`: `with`'s receiver takes the slot after `map`'s receiver); in a
    // chain of other inline calls the next one reuses them (`xs.map { }.map { }`).
    let keep_parameter_slots = std::mem::take(&mut code.inline_only_argument);
    let keep_all_slots = std::mem::take(&mut code.keep_expansion_slots);
    let keep_receiver_copy = std::mem::take(&mut code.keep_receiver_copy);
    let keep_chain_statement = std::mem::take(&mut code.chain_statement_link);
    // The receiver's slot, which the chain's link keeps below it (`keep_receiver_copy`).
    let mut receiver_copy_end: Option<u16> = None;
    let mut parameters_end = saved_slots;
    // `enumValues<T>()` is kotlinc's intrinsic (`Owner.values()`), which has no expansion boundary.
    let receiver_is_inline_call = match passed.first() {
        Some(Passed::Value(Expr::Call { function, .. })) => {
            function.flags.inline
                && function.name != "enumValues"
                && !is_inline_only(facades, function)
        }
        _ => false,
    };
    // An `@InlineOnly` receiver (`text.lowercase()`) is stored after its expansion: the source inline call that
    // follows it starts with a `nop` on the call's line too (probe `p1`, row 15u37z).
    let receiver_is_inline_only_call = match passed.first() {
        Some(Passed::Value(Expr::Call { function, .. })) => {
            function.flags.inline
                && function.name != "enumValues"
                && is_inline_only(facades, function)
        }
        _ => false,
    };
    // A pure constant or a (non-inline) call receiver of a 1-arg `@InlineOnly` function (`"...".toRegex()`,
    // `greet().uppercase()`) loaded once in the body is pushed in-place at its `aload` instead of being stored in a
    // temporary local.
    // So is any argument without inline calls (`error("..$x..")`: kotlinc evaluates the template after
    // the body's `new; dup`, as `canInlineArgumentsInPlace` allows instructions before the load).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/inlineArgumentsInPlace.kt:canInlineArgumentsInPlace
    let mut const_receiver: Option<&Expr<'a>> = if library.inline_only
        && passed.len() == 1
        && let Passed::Value(value) = &passed[0]
        && (matches!(value, Expr::Const { .. })
            || movable_argument(facades, value) == Some(false)
                && !matches!(value, Expr::GetLocal { id, .. } if *id == code::STACKED))
        && receiver.is_none()
        // A platform value checked for a non-null parameter is stored, as below (`in_place`):
        // `String(Character.toChars(c))` is `toChars; dup; checkNotNullExpressionValue; astore`.
        && (code::is_nullable(&types[0]) || code::platform_text(value).is_none())
        && !stored.contains(&slot_of[0])
        && loads.get(&slot_of[0]) == Some(&1)
        && let Passed::Value(expr) = &passed[0]
        && first_load(&library.code) == Some(slot_of[0])
        && !library
            .code
            .insns
            .iter()
            .any(|i| matches!(i, Insn::Var(op::ASTORE, _)))
    {
        Some(expr)
    } else if library.inline_only
        && receiver.is_some()
        && passed.len() == 1
        && !stored.contains(&slot_of[0])
        && loads.get(&slot_of[0]) == Some(&1)
        && let Passed::Value(expr @ (Expr::Const { .. } | Expr::Call { .. })) = &passed[0]
        && !matches!(expr, Expr::Call { function, .. } if function.flags.inline)
        // A platform receiver checked for a non-null receiver is stored (`body.payload.array()
        // .inputStream()`: `array; dup; checkNotNullExpressionValue; astore`), as above.
        && (code::is_nullable(&types[0]) || code::platform_text(expr).is_none())
    {
        Some(expr)
    } else {
        None
    };
    // A 2-arg `@InlineOnly` function whose default 2nd argument is loaded once right after the 1st
    // (`String.toByteArray(Charsets.UTF_8)` -> `aload_0; aload_1; invokevirtual getBytes`) leaves
    // the 2nd argument on the stack and emits `aload receiver; swap` instead of a temporary local.
    let mut swap_second = library.inline_only
        && passed.len() == 2
        && matches!(passed[1], Passed::Default(_))
        && !aliases.contains_key(&slot_of[0])
        && !stored.contains(&slot_of[1])
        && loads.get(&slot_of[1]) == Some(&1)
        && {
            let insns = &library.code.insns;
            let mut i = 0;
            let mut found = Vec::new();
            while i < insns.len() && found.len() < 2 {
                if matches!(insns[i], Insn::Var(op::ALOAD, _)) && is_parameter_check(insns, i) {
                    i += 3;
                    continue;
                }
                if matches!(insns[i], Insn::Label(_)) {
                    i += 1;
                    continue;
                }
                found.push(&insns[i]);
                i += 1;
            }
            matches!(
                found.as_slice(),
                [Insn::Var(op::ALOAD, s0), Insn::Var(op::ALOAD, s1)]
                    if *s0 as u32 == slot_of[0] && *s1 as u32 == slot_of[1]
            )
        };
    // kotlinc evaluates the arguments of an `@InlineOnly` function without lambda parameters in
    // place when its body loads them all first, in order, and never again: no argument is stored,
    // and the body's loads of them are left out (`received += p1` is `getfield; aload_1; add`).
    // Only a body that starts with those loads is handled here (`toRegex`'s `new; dup` first is
    // `const_receiver`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:canInlineArgumentsInPlace
    let in_place = library.inline_only
        && lambda_slots.is_empty()
        && !passed.is_empty()
        && const_receiver.is_none()
        && !swap_second
        && passed.iter().all(|parameter| {
            matches!(parameter, Passed::Value(value)
                if !matches!(value, Expr::GetLocal { id, .. } if *id == code::STACKED))
        })
        && passed.iter().all(|parameter| {
            matches!(parameter, Passed::Value(value) if movable_argument(facades, value).is_some())
        })
        // A platform value checked for a non-null parameter has its check after the argument's
        // end marker, which kotlinc's parser of in-place arguments rejects
        // (`InplaceArgumentsMethodTransformer.parseArg`): the arguments are stored.
        && passed.iter().zip(&types).all(|(parameter, ty)| {
            !matches!(parameter, Passed::Value(value)
                if !code::is_nullable(ty) && code::platform_text(value).is_some())
        })
        && can_inline_arguments_in_place(&library.code, &descriptors)
        // A single argument is an alias or a constant receiver (`pattern.toRegex()`), not moved here.
        && starts_with_argument_loads(&library.code, &slot_of, passed.len() > 1)
        && !requires_empty_stack(&library.code)
        // A method with a `print` of a local keeps none of its inline calls in place (`note_orphan_print`).
        && !code::inplace_blocked(code);
    if in_place {
        code::note_inplace_used(code);
    }
    let mut pushed_receiver: Option<String> = None;
    let mut deferred_call_line = false;
    let mut inline_only_receiver = false;
    if const_receiver.is_none()
        && !in_place
        && let (Some(Passed::Value(value)), true) = (
            passed.first(),
            // A first value argument that is an inline call is evaluated before the body's slots
            // are taken too: kotlinc takes a parameter's slot when it stores it (`require(s.none
            // { .. })` puts `none`'s locals first).
            receiver.is_some()
                || matches!(passed.first(), Some(Passed::Value(Expr::Call { function, .. }))
                    if function.flags.inline && function.flags.body_class.is_some())
                // So is an `@InlineOnly` function's first argument with a `vararg` array
                // (`with(line.split(" ")) { }`: the array keeps its slot below the parameter;
                // derived from kotlinc output, `ParserKt.parseRequestLine`).
                || library.inline_only && keeps_vararg_array(passed.first()),
        )
        && !aliases.contains_key(&slot_of[0])
        && !matches!(value, Expr::GetLocal { id, .. } if *id == code::STACKED)
    {
        // A field initializer keeps its line at the start of the receiver's expansion, whose
        // receiver load marks the receiver's line (`"..".toRegex()\n.let { }`, derived from
        // kotlinc output: `ServerFilters$ValidateRequestTracingHeaders`).
        let field_receiver = field_store_line
            && matches!(value, Expr::Call { function, .. }
                if function.flags.inline && is_inline_only(facades, function));
        if field_receiver && value.line() != 0 && value.line() != call_line {
            // The call's line follows the receiver's value, as below.
            deferred_call_line = true;
        } else if value.line() != 0 && value.line() != call_line && code.take_line_at_end(call_line)
        {
            code.line(value.line());
            deferred_call_line = true;
        } else if library.inline_only
            && !code.in_reference
            && value.line() != 0
            && value.line() < call_line
            && code.last_line() == Some(code.map_line(value.line()))
        {
            // A receiver on the line already marked (a `when` branch's, `1 -> send(s)\n.run { }`)
            // leaves the call's line to follow it too (derived from kotlinc output).
            deferred_call_line = true;
        } else if !library.inline_only
            && !code.in_reference
            && matches!(value, Expr::GetLocal { id, .. } if *id != code::STACKED)
            && value.line() != 0
            && value.line() < call_line
        {
            // A local read marks its line, as kotlinc's `visitGetValue` does (`xs\n.map { }\n.map { }`
            // in an initializer: the local's line comes before the first call's).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitGetValue
            code.line(value.line());
        }
        code.defer_call_line = receiver_is_inline_call;
        // An `@InlineOnly` receiver of an `@InlineOnly` body with a lambda leaves no line: the
        // body's first line entry, after the receiver's store, is the next one
        // (`mutableListOf().apply { }`, derived from kotlinc output).
        inline_only_receiver = library.inline_only
            && loads.get(&slot_of[0]).copied().unwrap_or(0) > 1
            && matches!(value, Expr::Call { function, .. }
                if function.flags.inline && is_inline_only(facades, function));
        code.no_return_line = inline_only_receiver;
        code.direct_inline_value = true;
        code.keep_vararg_array = library.inline_only && keeps_vararg_array(passed.first());
        // A field initializer's line stays at the start of the receiver's expansion too
        // (`"..".toRegex()\n.let { }`: kotlinc marks the line at the `new`).
        code.field_receiver_line = field_receiver.then_some(call_line);
        code.inline_only_argument = library.inline_only
            && !receiver_like_argument(receiver)
            && feeds_lambda(&library.code, slot_of[0]);
        // A platform `Int!` receiver of an inline `let`/`also` keeps its wrapper: kotlinc stores the call's
        // `Integer` in the lambda's parameter, read with `intValue` at each use (derived from kotlinc output,
        // fixture platlet15r35aq12).
        let platform_wrapper_receiver = index0_receiver_is_platform_wrapper(function, value);
        if platform_wrapper_receiver {
            code.keep_generic_wrapper = Some(std::ptr::from_ref(value) as usize);
        }
        let pushed = expression(code, facades, value);
        code.keep_generic_wrapper = None;
        code.no_return_line = false;
        code.defer_call_line = false;
        let mut pushed = pushed?;
        // An `Array<IntArray>` receiver of an `Array<out T>` extension is cast to its erasure, `Object[]`, first
        // (derived from kotlinc output, `sweep y08`: `cells.any { row -> v in row }` reads `checkcast [Object;`, while
        // `Array<String>.any` reads the field with no cast).
        if receiver.is_some()
            && pushed.starts_with("[[")
            && function
                .receiver
                .as_ref()
                .is_some_and(|ty| code::descriptor(ty).is_ok_and(|d| d == "[Ljava/lang/Object;"))
        {
            code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Object;".to_owned()));
            pushed = "[Ljava/lang/Object;".to_owned();
        }
        // A platform-typed local given for a non-null receiver that is stored is checked with
        // `checkNotNull` (`(k, v) -> v.map { }` with `v: (Mutable)List<String!>!`, derived from
        // kotlinc output, `HttpExchangeHandler.toRequest`).
        if receiver.is_some()
            && let Some(receiver_type) = &function.receiver
        {
            code::check_platform_local(code, value, receiver_type);
        }
        // An `arrayOf(...)` receiver is a fresh array: its vararg temporary is freed once the array is on the
        // stack, so the receiver's own temporary takes the same slot (`aload_0; astore_0` in kotlinc's
        // `arrayOf("a").first { }`). Derived from kotlinc output (`firstarr15g6cw`, `f3`), upstream path not checked.
        if receiver.is_some()
            && !code.in_reference
            && matches!(value, Expr::Call { function, .. }
                if function.name == "arrayOf" && matches!(function.origin, kt_front::symbols::Origin::Builtin))
        {
            code.free_temporaries(saved_slots);
        }
        pushed_receiver = Some(pushed);
        // A receiver that is an inline call is stored first: the call's line is on the `nop` that
        // starts the body (below).
        // A receiver of a function with a body of its own keeps its store (its parameter has a local),
        // so the line follows the store (`filterNotNull()\n.flatMap { }`).
        // A function value that is not a lambda (`.let(modifier)`) is loaded before the receiver,
        // which keeps its store: the line follows it (derived from kotlinc output).
        let function_value = passed.iter().zip(&types).any(|(parameter, ty)| {
            matches!(parameter, Passed::Value(_)) && lambda::is_function_type(ty)
        });
        if deferred_call_line
            && !receiver_is_inline_call
            && !function_value
            && library.inline_only
            && loads.get(&slot_of[0]).copied().unwrap_or(0) <= 1
        {
            code.line(call_line);
            deferred_call_line = false;
        }
    }
    // The statement's line is at the start of the expansion; an aliased or inlined-constant receiver
    // takes it at its first load, as kotlinc puts the line on the argument's load/ldc.
    let mut alias_line = (field_receiver_line.is_none()
        // Only a receiver: a value argument that is an aliased local leaves the call's line at the
        // body's start (`String(cs)`: `line; new; dup; aload cs`, derived from kotlinc output).
        && (receiver.is_some() && slot_of
        .first()
        .is_some_and(|slot| aliases.contains_key(slot))
        // A local given as the argument is reused rather than moved: the call's line stays at the
        // body's start (`error(n)`).
        || const_receiver.is_some_and(|expr| {
            receiver.is_some() || !matches!(expr, Expr::GetLocal { .. } | Expr::This { .. })
        }))
        // An expansion that is an argument moved in place keeps the line its call wrote before it.
        && !in_place_argument
        // A field initializer's line stays at the expansion's start (`code.field_store_line`).
        && !field_store_line
        // A call receiver on an earlier line keeps the call's line at the expansion's start: kotlinc
        // writes the call's line at its `new` and the receiver's own line at its first load
        // (`s.replace(\n..\n).toRegex()`, pending repro `toregexline15g6ew`).
        && !(library.inline_only
            && const_receiver.is_some_and(|expr| {
                matches!(expr, Expr::Call { .. }) && expr.line() != 0 && expr.line() < call_line
            }))
        // An entry that repeats the line before it (the line written again after an inline call's
        // cast) stays where it is: moved, it would be the last line again and not be written
        // (`C(it.elementAt(0), it.elementAt(1))`, `eltcast15s4e`).
        && !code.end_line_repeats()
        && code.take_line_at_end(call_line))
    .then_some(call_line)
    .or(field_receiver_line.map(|_| call_line));
    // A receiver-less argument moved into the body on the call's line leaves kotlinc's line entry of
    // the call behind its label, which the argument's move puts after it: the entry has offset 0
    // (derived from kotlinc output: `s ?: error("..$n..")` has `line 3: 6`, `line 3: 0`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/InplaceArgumentsMethodTransformer.kt:transformCall
    let mut moved_template_line = None;
    if receiver.is_none()
        && !code.in_reference
        // Inside an expansion of a source inline function the entry is at the expansion's start,
        // which already has the call's line, so kotlinc's inliner has none (`loadMetaResource`
        // expanded in `MimeTypes$Companion.loadStandard`; derived from kotlinc output).
        && code.callee.is_empty()
        // An elvis over a local, or over a call with a template message (`s ?: error("..$n..")`; a constant
        // message over a call has none).
        && (code.at_local_elvis_null_branch()
            || code.at_elvis_null_branch()
                && matches!(const_receiver, Some(Expr::Template { .. } | Expr::Const { .. })))
        // Inside a branch of an `if` or a `when`, the entry is not left behind (derived from
        // kotlinc output: `if (b) { val x = s ?: error("c") }` has none).
        && !code.inside_open_branch()
        && let Some(argument) = const_receiver
        && (argument.line() == call_line || argument.line() == 0)
    {
        let mapped = code.map_line(call_line);
        // The moved template of an elvis over a call keeps its own entry, at its `new StringBuilder`
        // after the body's `new; dup` (derived from kotlinc output: `getResourceAsStream(..) ?:
        // error("..$n..")` has `line 6: 43`).
        if code.at_elvis_null_branch()
            && !code.at_local_elvis_null_branch()
            && matches!(argument, Expr::Template { .. })
        {
            moved_template_line = Some(mapped);
        } else {
            code.line_at_method_start(mapped);
        }
    }
    // The body's line (the call's) is before the arguments, which kotlinc moves into the body. An
    // argument with an inline call in it leaves a `nop` on the line where it was.
    if in_place && code.in_reference {
        // A reference has no lines but the one that an aliased receiver takes at its load.
        if let Some(line) = alias_line.take() {
            code.line(line);
        }
    }
    if in_place && !code.in_reference {
        // The call's line that the alias took from the end is written back: an in-place argument's
        // expansion keeps it (`s ?: error(..)`, the right side's line before the body).
        if alias_line.take().is_some() {
            // A line entry left at the body's start keeps an instruction of its own: the
            // expansion's `nop`, which kotlinc's cleanup keeps for the debugger (derived from
            // kotlinc output: a safe-call chain's lines over `value.trim()`,
            // `StringBiDiMappings.basicCredentials`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantNopsCleanupMethodTransformer.kt:recordNopsRequiredForDebugger
            if code.line_is_at_end() && code.last_line() != Some(code.map_line(call_line)) {
                code.op(op::NOP);
            }
            code.line(call_line);
        }
        // A safe call's inline access is in its not-null branch, which leaves no `nop` (derived
        // from kotlinc output: `header(..)?.uppercase().orEmpty()`).
        let movable_inline = passed.iter().any(|parameter| {
            matches!(parameter, Passed::Value(value) if movable_argument(facades, value) == Some(true)
                && !matches!(value, Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }))
        });
        // An operation with a value already on the stack (`1 + s.substring(1).toInt()`) writes no such `nop`:
        // the call's line starts at the body's first instruction (derived from kotlinc output, probes q3, q6
        // of row 15u41i5c).
        // The same holds for an operand lowered on the call's line with nothing pushed (`s.substring(1).toInt() + 1`,
        // a constructor's argument: `code.operand_line`).
        if movable_inline && (!code.operands.is_empty() || code.left_pushed) {
            code.line_again(call_line);
        } else if movable_inline && code.operand_line == Some(call_line) {
            code.line_again(call_line);
            code.keep_last_line();
        } else if movable_inline {
            code.line(call_line);
            code.op(op::NOP);
            code.line_again(call_line);
        } else {
            code.line(call_line);
        }
    }
    let skipped_slots = u32::from(const_receiver.is_some()) + u32::from(swap_second);
    // Arguments evaluated in place take no slot of the body either (`require(c)`'s message is in the
    // slot after the caller's locals).
    if in_place {
        for (index, parameter) in passed.iter().enumerate() {
            if let Passed::Value(_) = parameter
                && !aliases.contains_key(&slot_of[index])
            {
                remapped
                    .entry(slot_of[index])
                    .or_insert_with(|| Kind::width(&descriptors[index]));
            }
        }
    }
    // A `this` receiver that the body reads once, first, is stored and then dropped by kotlinc's temporary
    // elimination (`find` on `Expr::This`, `compslot15s4`): the dropped argument takes no slot of the body
    // either, so the body's locals after it start one slot lower. Derived from kotlinc output.
    if library.inline_only
        && !in_place
        && !code.in_reference
        && matches!(passed.first(), Some(Passed::Value(Expr::This { .. })))
        && passed
            .iter()
            .skip(1)
            .all(|parameter| matches!(parameter, Passed::Lambda(_)))
        && !aliases.contains_key(&slot_of[0])
        && !stored.contains(&slot_of[0])
        && loads.get(&slot_of[0]) == Some(&1)
        && first_load(&library.code) == Some(slot_of[0])
    {
        remapped.entry(slot_of[0]).or_insert(1);
    }
    // A `vararg` parameter's array is made before the parameter's slot is taken (kotlinc stores it in the
    // first free slot, then the parameter), so the slot is not reserved for it.
    let vararg_width: u32 = passed
        .iter()
        .filter(|parameter| matches!(parameter, Passed::Vararg(_)))
        .count() as u32;
    // An inline `let` on a primitive value: its receiver goes straight into the lambda's parameter, so the
    // library's receiver slot is not taken (kotlinc stores `dup; ifnull; checkcast Number; longValue; lstore`).
    // A platform `Int!` receiver of `let` is kept as its wrapper by kotlinc (`astore`, read with `intValue`
    // at each use); rmt unboxes it into the lambda's parameter. Refused until lowered (row 15r35aq12).
    if function.flags.inline
        && receiver.is_some_and(|value| matches!(value.ty(), Type::Flexible(..)))
        && receiver
            .is_some_and(|value| code::descriptor(&value.ty()).is_ok_and(|d| d == "I" || d == "J"))
        && !platform_wrapper_shape_is_identical(function, receiver, passed.last(), call_discarded)
    {
        return Err(format!(
            "a platform `Int!` receiver of `{}` is not lowered yet (row 15r35aq12)",
            function.name
        ));
    }
    // `also` on a primitive is lowered like `let` and `run` here: its receiver is not boxed, and its `it` copy and its
    // result read the receiver's primitive slot (`retyped` below). Derived from kotlinc output (`also15u36o2a`).
    let primitive_let_receiver = matches!(function.name.as_str(), "let" | "run" | "also")
        && receiver.is_some()
        && matches!(passed.last(), Some(Passed::Lambda(lambda))
            if lambda::function_types(&lambda.ty)
                .ok()
                .and_then(|(params, _)| params.first().cloned())
                .and_then(|ty| code::descriptor(&ty).ok())
                .is_some_and(|d| !d.starts_with(['L', '['])));
    // A `let` on a primitive `also` (`5.also { }.let { it + 1L }`) is identical with kotlinc only as a statement or a
    // `val` initializer, and only for an `Int` or `Char` receiver (probe grid of 138 shapes, `target/probe/grid`:
    // `li`/`vi`/`lc`/`vc` stmt and val identical; `Long` and `Double` differ in slots; arguments, returns, chains
    // differ, the `Long` and `Double` operand is BAD). Derived from kotlinc output (probe `p1`). Other positions are
    // refused (row 15u36o2c1; the operand also row 15u36o2d). An `Int` or `Char` receiver is lowered in every position
    // (row 15u36o2c1a, sweep `s15u36o2`: ok-run, the slots differ from kotlinc's).
    if primitive_let_receiver
        && function.name == "let"
        && let Some(Expr::Call { function: also, .. }) = receiver
        && also.name == "also"
        && also.flags.inline
        && !(receiver
            .is_some_and(|r| matches!(code::descriptor(&r.ty()).as_deref(), Ok("I" | "C"))))
    {
        return Err(
            "a primitive `also` as the receiver of `let` in this position is not lowered yet (row 15u36o2c1)".to_owned(),
        );
    }
    // `apply` on a `Long` or `Double` receiver: the receiver is stored unboxed in its wide slot, as `let` and `also`
    // store theirs (derived from kotlinc output, probes `t19`, `t21`: a later `Int` local reuses the slot of a boxed
    // receiver, and the box removal then fails). The body's receiver copy is then loaded as `lload`/`dload`.
    let receiver_is_long =
        matches!(receiver, Some(r) if code::descriptor(&r.ty()).as_deref() == Ok("J"));
    let wide_apply_receiver = function.name == "apply"
        && function.flags.inline
        && matches!(receiver, Some(r) if matches!(code::descriptor(&r.ty()).as_deref(), Ok("J" | "D")));
    // A `run` on a primitive lowered in place (the receiver goes into the lambda's slot). Byte-identical with
    // kotlinc only in a statement or a `val` initializer, measured on a grid of receiver x body x position
    // (row 15u22c5): a `Unit` result in a `val` differs, and so does a bare `this` as a statement, which kotlinc
    // drops. Any other position is refused (row 15u22c7).
    if primitive_let_receiver
        && function.name == "run"
        && let Some(Passed::Lambda(lambda)) = passed.last()
    {
        fn ends_with_this(expr: &Expr) -> bool {
            match expr {
                Expr::This { .. } => true,
                Expr::Block { statements, .. } => {
                    matches!(statements.last(), Some(Statement::Expr(value)) if ends_with_this(value))
                }
                _ => false,
            }
        }
        let unit_result = matches!(&lambda.return_type, Type::Class { id, .. } if id.internal_name() == "kotlin/Unit");
        // A `println` argument is identical only for an `Int` or `Char` receiver with an `Int` result and a body whose
        // last value is not a branch or a short-circuit (probes `target/probe-15u22c7/k`: `Long`, `Double`, `Boolean`,
        // `String` results and an `if` body differ). Derived from kotlinc output.
        fn last_value<'a, 'b>(expr: &'a Expr<'b>) -> &'a Expr<'b> {
            match expr {
                Expr::Block { statements, .. } => match statements.last() {
                    Some(Statement::Expr(value)) => last_value(value),
                    _ => expr,
                },
                _ => expr,
            }
        }
        let println_int = println_argument
            && matches!(receiver, Some(r) if matches!(code::descriptor(&r.ty()).as_deref(), Ok("I" | "C")))
            && code::descriptor(&lambda.return_type).as_deref() == Ok("I")
            && !matches!(
                last_value(&lambda.body),
                Expr::If { .. }
                    | Expr::When { .. }
                    | Expr::And { .. }
                    | Expr::Or { .. }
                    | Expr::Elvis { .. }
            );
        let identical = if call_discarded {
            // A bare `this` as a statement stays refused: kotlinc's receiver slot depends on later code (a later
            // slot use keeps slot 1 taken), so `a.run { this }` before a statement with a slot differs (fixture probes
            // `t1`, `s1`, `h/p3`, `h/p4`: identical alone, not before a `println` temporary or a later slot).
            !ends_with_this(&lambda.body)
        } else {
            (local_initializer || returned_expansion || println_int) && !unit_result
        };
        if !identical {
            return Err(
                "a primitive receiver of `run` in this position is not lowered yet (row 15u22c7)"
                    .to_owned(),
            );
        }
    }
    // A primitive receiver of `with` is lowered for a constant, an arithmetic argument (probes `target/probe-15u22c6/g3`:
    // identical), or a plain local or parameter (row 15u22c6b: the line of the inlined parameter's store, see
    // `with_local_argument` in `expand_call`'s argument loop). Other arguments are not measured.
    let with_plain_argument = function.name == "with"
        && matches!(passed.first(), Some(Passed::Value(value))
            if code::descriptor(&value.ty()).is_ok_and(|d| !d.starts_with(['L', '['])))
        && !matches!(passed.first(), Some(Passed::Value(value))
            if matches!(value, Expr::Const { .. } | Expr::GetLocal { .. })
                || matches!(value, Expr::Call { function: op, .. }
                    if matches!(op.name.as_str(), "plus" | "minus" | "times" | "div" | "rem")));
    if with_plain_argument {
        return Err(
            "a primitive argument of `with` other than a constant or arithmetic is not lowered yet (row 15u22c6b)".to_owned(),
        );
    }
    // A `Long` or `Double` argument of `with` keeps its second slot after the call: the next inline call's marker
    // is one slot further than kotlinc's (probes `target/probe-15u22c6/bis3`, `m1`-`m3`; `let` does not). Not lowered
    // (row 15u22c6d).
    if function.name == "with"
        && matches!(passed.first(), Some(Passed::Value(value))
            if matches!(code::descriptor(&value.ty()).as_deref(), Ok("J" | "D")))
    {
        return Err(
            "a `Long` or `Double` primitive argument of `with` is not lowered yet (row 15u22c6d)"
                .to_owned(),
        );
    }
    // Stored unboxed (not in place), a `Long` or `Double` receiver takes two slots where the library's
    // `Object` takes one (`v.let { it + 1 }` on a `Long`: the marker follows `it` in slots 2 and 3).
    let wide_let_receiver = (primitive_let_receiver || wide_apply_receiver)
        && !in_place
        && matches!(passed.last(), Some(Passed::Lambda(lambda))
            if lambda::function_types(&lambda.ty)
                .ok()
                .and_then(|(params, _)| params.first().cloned())
                .and_then(|ty| code::descriptor(&ty).ok())
                .is_some_and(|d| d == "J" || d == "D"));
    // A safe-call `let` on a primitive whose receiver link reads a local (`header?.toLongOrNull()?.let
    // { length = it }`) has its value on the stack, which kotlinc unboxes straight into the parameter
    // (`dup; ifnull; checkcast Number; longValue; lstore`): the let's frame takes no slots before the
    // parameter. Derived from kotlinc output (`letlongslot15s7`: `it` in slot 5, the marker in 7).
    let stacked_primitive_let = primitive_let_receiver
        && matches!(receiver, Some(Expr::GetLocal { id, .. }) if *id == crate::code::STACKED);
    // An `@InlineOnly` body (`find`, whose `firstOrNull` is inlined in it) keeps no marker of a function
    // inlined inside it: kotlinc's inliner drops the store, so the marker takes no slot and the body's
    // later locals are one slot lower. A body that is not `@InlineOnly` keeps them (`groupBy` keeps
    // `$i$f$groupByTo`). Derived from kotlinc output (`inlslots15u13a1`: `find` has no marker, its
    // iterator is in slot 3).
    // A `this` receiver (`find { }` in a companion extension, `compslot15s4`) already frees the slot that the
    // dropped marker would take: the rule does not apply to it (derived from kotlinc output, both fixtures).
    let this_receiver = matches!(passed.first(), Some(Passed::Value(Expr::This { .. })));
    for local in &library.code.locals {
        if !this_receiver
            && dropped_marker(&library, function, local.index as u32)
            && !passed
                .iter()
                .enumerate()
                .any(|(index, _)| slot_of[index] == local.index as u32)
        {
            remapped.entry(local.index as u32).or_insert(1);
        }
    }
    // A stacked inline-call receiver of `maxOfOrNull`/`maxByOrNull` takes no slot of the body: kotlinc's body
    // iterator is the slot the stacked call's frame left free (`filter{}.maxOfOrNull{}`: iterator 3, not 4;
    // `map{}.maxOfOrNull{}`: 2). Derived from kotlinc output (probe `v` of row 15u46aa). Other functions
    // (`sumOf`, `count`) keep their slot: the same rule for them broke nine fixtures.
    if library.inline_only
        && matches!(function.name.as_str(), "maxOfOrNull" | "maxByOrNull")
        && matches!(passed.first(), Some(Passed::Value(Expr::Call { function, .. })) if function.flags.inline)
        && !aliases.contains_key(&slot_of[0])
        && !stored.contains(&slot_of[0])
    {
        remapped.entry(slot_of[0]).or_insert(1);
    }
    let block = if stacked_primitive_let && crate::code::STACKED_LOCAL_LINK.with(|flag| flag.get())
    {
        0
    } else {
        (local_count(&library.code) + u32::from(wide_let_receiver))
            .max(next_parameter)
            .saturating_sub(
                lambda_slots.len() as u32
                    + skipped_slots
                    + u32::from(primitive_let_receiver && in_place)
                    + remapped.values().sum::<u32>()
                    + vararg_width
                    + u32::from(null_test_temporary_top(&library.code)),
            )
    };
    // An `@InlineOnly` body whose receiver is an inline call starts one slot after the first free
    // one (derived from kotlinc output: `xs.map { .. }.let { y -> .. }` stores `y` in slot 2 after
    // `xs` in slot 0).
    // So does one at the end of a safe-call chain that starts with an inline call
    // (`cookies().firstOrNull { }?.value\n?.let { }`; derived from kotlinc output).
    let chain_from_inline = std::mem::take(&mut code.chain_from_inline);
    // A discarded `@InlineOnly` call that returns its type parameter `R` (`let`, `run`, `with`) reserves the slot
    // under its first value: kotlinc stores that value in a temporary there, and temporary elimination drops the
    // store, so the slot is freed only when no other local or temporary of the method uses it
    // (`removeUnusedLocalVariables` renumbers unused slots away). `also`, `apply` and `takeIf` return their
    // receiver's `T`, which stays used, so they reserve nothing.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
    let returns_type_param = matches!(
        (&function.return_type, &function.receiver),
        (Type::Param { id: returned, .. }, receiver)
            if !matches!(receiver, Some(Type::Param { id, .. }) if id == returned)
    );
    // The first value argument (the receiver, or `with`'s receiver parameter) is stored in a temporary unless it is
    // a local read in place (`xs.minOf { }`). A body with exception handlers (`use`) keeps that temporary, which its
    // `finally` reads, so it is not eliminated. A statement is covered, and so is a value that is the whole initializer
    // of a local (`val r = with { }`, `local_initializer`). A safe-call link has other slots (row 15u14a3e). Value-used
    // in other places (a spill, a `println` argument) is not covered here: see `result_first` in `code.rs`.
    let temporary_first = matches!(passed.first(), Some(Passed::Value(value)) if !matches!(value, Expr::GetLocal { .. }));
    // A `T`-returning call (`apply`, `also`) that is the receiver of a call in a local's initializer keeps the same
    // gap (`val s = StringBuilder().apply { }.toString()`), which a later local takes. Derived from kotlinc output
    // (fixture `gapapply15u14a3j4`); a `T`-returning call that is the whole initializer has none (`val s = ...apply { }`).
    let returns_receiver_value = matches!(
        (&function.return_type, &function.receiver),
        (Type::Param { id: returned, .. }, Some(Type::Param { id, .. })) if id == returned
    );
    // The receiver of a local's initializer keeps its gap only when the body reads it once (`let`, `with`: the
    // store is removed); a body that reads it twice (`ifEmpty`: `isEmpty()` and `else this`) keeps the temporary
    // as a local, with no gap (derived from kotlinc output, row 15u14a3j1, project `DefaultCookieStorage.retrieve`).
    let receiver_read_once = library
        .code
        .insns
        .iter()
        .filter(|insn| matches!(insn, Insn::Var(opcode, 0) if *opcode == op::ALOAD))
        .count()
        == 1;
    let temporary_let_receiver = ((returns_type_param
        && (call_discarded || (local_initializer && receiver_read_once)))
        || (returns_receiver_value
            && chain_inline_receiver
            && !call_discarded
            && !primitive_let_receiver))
        && function.flags.inline
        && temporary_first
        && library.code.handlers.is_empty();
    // A receiver that is an inline call leaves the gap below its store only for a call that returns its
    // receiver's type (`also`, `let`). `sumOf` on an inline `filterIsInstance` (a `T`-free `Int` result) takes
    // the first free slot, as kotlinc does, with no gap (derived from kotlinc output, probes `p2`, `v` a1 and a4;
    // sweep `a31`, `A31Kt.main` at offset 698). A `T`-returning call (`takeIf`, `also`) on a source inline call takes
    // no gap either: its receiver temporary is the first free slot (derived from kotlinc output, probes `gapA`, `gapAlso`).
    // A local read in place as the receiver of a `T`-returning inline call that is a local's initializer (`val c =
    // b?.let { }`) also leaves its gap: kotlinc's inlined body keeps the receiver's slot, which `finish` drops
    // (`drop_unused_gaps`) unless a later instruction uses it (probes `A`, `B`: `it` at 2 with nothing later, 3 with
    // `listOf(1).map { }` after the let).
    let in_place_let_receiver = returns_type_param
        && (local_initializer || println_argument)
        && receiver_read_once
        && function.flags.inline
        && library.code.handlers.is_empty()
        && !primitive_let_receiver
        && matches!(passed.first(), Some(Passed::Value(Expr::GetLocal { .. })));
    // A safe call's `let` on an inline call (`xs.maxByOrNull { }?.let { }`) reads the stacked receiver, which is the
    // inline call's result: it keeps the gap like a plain `let` on the call (derived from kotlinc output, probes `A`, `E`).
    let stacked_inline_let = stacked_inline
        && !primitive_let_receiver
        && matches!(passed.first(), Some(Passed::Value(Expr::GetLocal { id, .. })) if *id == code::STACKED);
    // A `let` on a primitive `also` keeps the `also`'s receiver slot as the gap below its own receiver (probe
    // `letalso15u46bca`: `also`'s `$this` is slot 1, `let`'s `it` slot 2, its marker 3).
    let primitive_also_let_receiver = primitive_let_receiver
        && function.name == "let"
        && matches!(receiver, Some(Expr::Call { function: also, .. }) if also.name == "also" && also.flags.inline);
    // A stored primitive receiver of `run` (not a `println` argument, whose result takes that slot) keeps a gap for kotlinc's
    // boxed receiver temporary: `val s = a.run { }` boxes `a` into the slot after `s`, and the gap stays when a later
    // instruction uses that slot (probe `bD`: a second `val t = a.run { }` after `println(s)`). Derived from kotlinc output.
    let primitive_run_gap =
        function.name == "run" && primitive_let_receiver && !println_argument && !in_place;
    let mut receiver_gap: Option<u16> = None;
    if (((receiver_is_inline_call || stacked_inline_let || primitive_also_let_receiver)
        && returns_type_param)
        || (chain_from_inline && !primitive_let_receiver)
        || temporary_let_receiver
        || in_place_let_receiver
        || primitive_run_gap)
        && library.inline_only
        && (receiver.is_some() || temporary_let_receiver)
        && !lambda_slots.is_empty()
    {
        // A receiver that is a call with a vararg argument: its array takes this gap (`vararg_gap`).
        let vararg_receiver = matches!(passed.first(), Some(Passed::Value(Expr::Call { function, args, .. }))
            if !function.flags.inline && args.iter().any(|argument| matches!(argument, Argument::Vararg(..))));
        let gap = code.reserve_gap();
        if vararg_receiver {
            receiver_gap = Some(gap as u16);
        }
    }
    let base = code.reserve(block);
    // The frame base as a `u16` slot, saturated: `reserve` returns a slot that the counter holds, so
    // this only differs past 65535, where the overflow is already latched (row 15r44c7e2a).
    let base16 = u16::try_from(base).unwrap_or(u16::MAX);
    // The slot of a local that lies over a freed temporary (`hole_local`: `val split =
    // s.split(",")` in a `let`, whose `vararg` array's slot is reused) is skipped by the frame of an
    // inline call after it: the call's parameters, spilled values and body locals take the next
    // slots that are not holes. Derived from kotlinc output (http4k `Cacheability.invoke`: `split`
    // in slot 5, `$this$map$iv` in the array's slot 4, the spilled `listOf(name)` in slot 6).
    let frame_holes = code.holes_from(base);
    let past_holes = |slot: u32| -> u16 {
        let mut actual = slot;
        for hole in &frame_holes {
            if u32::from(*hole) <= actual {
                actual += 1;
            }
        }
        // Saturated: a slot past 65535 is past the frame's `reserve`, which latched `slot_overflow` (row 15r44c7e2a).
        u16::try_from(actual).unwrap_or(u16::MAX)
    };
    if block > 0 {
        let last = u32::from(past_holes(base + block - 1));
        let holes_in_block = frame_holes
            .iter()
            .filter(|hole| u32::from(**hole) < last)
            .count();
        code.reserve_more(holes_in_block);
    }
    // The width of the values spilled under a call inside an inlined lambda, which take the slots
    // right after the arguments: the body's own locals follow them.
    let spill_shift = std::cell::Cell::new(0u32);
    // Without an inlined lambda, the body's own locals are numbered as kotlinc's `LocalVariablesSorter` meets them in
    // the body's code, not by their index: `runningFold`'s `result` (index 5) is first stored after the `apply`
    // temporaries (indices 6..8), so it takes the slot after them (derived from kotlinc output, `tests/pending/runfold15u47cb`).
    let first_visit: HashMap<u32, u32> = if remapped.is_empty() {
        let mut ranks = HashMap::new();
        let mut cursor = 0u32;
        for insn in &library.code.insns {
            if let Insn::Var(opcode, slot) = insn {
                let slot = *slot as u32;
                if slot >= next_parameter && !ranks.contains_key(&slot) {
                    ranks.insert(slot, cursor);
                    cursor += if matches!(*opcode, op::LLOAD | op::LSTORE | op::DLOAD | op::DSTORE)
                    {
                        2
                    } else {
                        1
                    };
                }
            }
        }
        // A local the code never stores or loads keeps its index order, after the others.
        for slot in next_parameter..local_count(&library.code) {
            if let std::collections::hash_map::Entry::Vacant(entry) = ranks.entry(slot) {
                entry.insert(cursor);
                cursor += 1;
            }
        }
        ranks
    } else {
        HashMap::new()
    };
    let new_slot_base = |old: u32| -> u16 {
        if let Some(rank) = first_visit.get(&old) {
            let shift = if old >= next_parameter {
                spill_shift.get()
            } else {
                0
            };
            let param_offset = next_parameter
                - lambda_slots
                    .keys()
                    .filter(|slot| **slot < next_parameter)
                    .count() as u32
                - remapped
                    .iter()
                    .filter(|(slot, _)| **slot < next_parameter)
                    .map(|(_, width)| *width)
                    .sum::<u32>();
            return past_holes(base + param_offset + rank + shift);
        }
        let lambdas_below = lambda_slots.keys().filter(|slot| **slot < old).count() as u32;
        let remapped_below: u32 = remapped
            .iter()
            .filter(|(slot, _)| **slot < old)
            .map(|(_, width)| *width)
            .sum();
        let shift = if old >= next_parameter {
            spill_shift.get()
        } else {
            0
        };
        past_holes(base + old - lambdas_below - remapped_below + shift)
    };
    // A local of a (not `@InlineOnly`) body that it meets first after an inlined lambda: kotlinc's
    // `LocalVariablesSorter` numbers the locals as it meets them, keyed by their index in the body,
    // and the lambda's locals are keyed from `max(next local, marker shift)` (the index after the
    // body's last `$i$f$`/`$i$a$` marker). A body local whose key is one of the lambda's shares its
    // slot (`flatMap`'s `list`); another one takes the next new slot after the lambda's frame
    // (`mapNotNull { m[it] }`: the `let`'s `it` follows the lambda's `it` and marker).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/inlineCodegenUtils.kt:calcMarkerShift
    let late_slots: std::cell::RefCell<HashMap<u32, u16>> = std::cell::RefCell::new(HashMap::new());
    // The last inlined lambda's frame: its start, its width, the first key of its locals as a slot,
    // and the next new slot after it.
    let lambda_frame: std::cell::Cell<Option<(u16, u16, u16, u16)>> = std::cell::Cell::new(None);
    // The parameter slots of the last inlined lambda and whether each is wide: a body local of the other
    // width with the same key is a new local (`maxOf`'s `maxValue` double after the `it` of `Int`).
    let lambda_kinds: std::cell::RefCell<Vec<(u16, bool)>> = std::cell::RefCell::new(Vec::new());
    // The sorter's keys of the inlined lambdas' parameters, by the library index they have and their width:
    // a body local with the same index and width is the parameter's slot (`minOf`'s `v` shares the `it`).
    // The index of a lambda's parameters is the inliner's next local index in the body (`max(nextLocalIndex,
    // markerShift)`), and it is the index of the body's next local too.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/InlineAdapter.java:setLambdaInlining
    let lambda_keys: std::cell::RefCell<HashMap<(u32, bool), u16>> =
        std::cell::RefCell::new(HashMap::new());
    // The inliner's next local index after the last lambda's parameters (in the body's own indexes).
    let orig_end: std::cell::Cell<u32> = std::cell::Cell::new(0);
    // The key after the last inlined lambda's stored parameters: the inliner's next local, from which
    // the next lambda's parameters are keyed (`valueParamShift = max(nextLocalIndex, markerShift)`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
    let lambda_store_end: std::cell::Cell<Option<u16>> = std::cell::Cell::new(None);
    // The body index of the last inlined lambda's call: a jump between it and the next call means the next
    // call is in another branch of the body (`fold`'s `onFailure` after `onSuccess`), whose parameters are
    // keyed from the body's own locals only.
    let last_lambda_index: std::cell::Cell<Option<usize>> = std::cell::Cell::new(None);
    let marker_end: u32 = library
        .code
        .locals
        .iter()
        .filter(|local| {
            local.name.starts_with("$i$a$")
                || (local.name.starts_with("$i$f$")
                    && !dropped_marker(&library, function, local.index as u32))
        })
        .map(|local| local.index as u32 + 1)
        .max()
        .unwrap_or(0);
    // The marker shift counts the inlined lambdas' captured values twice: `calcMarkerShift` reads
    // the markers of the body whose locals are already shifted past the captured parameters, and
    // adds `argsSizeOnStack`, which counts them again. With three captured slots or more, the
    // lambda's parameters are keyed past the body's locals: `flatMap`'s `list` no longer shares the
    // parameter's slot but takes the next new slot after the lambda's frame (derived from kotlinc
    // output: `flatMap { (s, n) -> f(x, y, z) }`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/inlineCodegenUtils.kt:calcMarkerShift
    let captured_width: u16 = passed
        .iter()
        .filter_map(|parameter| match parameter {
            Passed::Lambda(lambda) => Some(lambda),
            _ => None,
        })
        .flat_map(|lambda| captured_values(lambda, facades))
        .map(|capture| match &capture {
            kt_front::fir::Capture::Local { ty, .. } => match code::descriptor(ty).as_deref() {
                Ok("J" | "D") => 2,
                _ => 1,
            },
            _ => 1,
        })
        .sum();
    // The captured locals that a copy's constructor call reads, by the library slot that names them.
    let capture_aliases: std::cell::RefCell<HashMap<u32, u16>> =
        std::cell::RefCell::new(HashMap::new());
    let new_slot = |old: u32| -> u16 {
        aliases
            .get(&old)
            .copied()
            .or_else(|| capture_aliases.borrow().get(&old).copied())
            .or_else(|| late_slots.borrow().get(&old).copied())
            .unwrap_or_else(|| new_slot_base(old))
    };
    let meet_late = |code: &mut Code<'_>, insns: &[Insn], index: usize, old: u32, wide: bool| {
        if lambda_keys.borrow().contains_key(&(old, wide)) {
            return;
        }
        let Some((start, width, key, next)) = lambda_frame.get() else {
            return;
        };
        if old < next_parameter
            || aliases.contains_key(&old)
            || lambda_slots.contains_key(&old)
            || late_slots.borrow().contains_key(&old)
            || insns[..index]
                .iter()
                .any(|insn| matches!(insn, Insn::Var(_, s) | Insn::Iinc(s, _) if *s as u32 == old))
        {
            return;
        }
        let identity = new_slot_base(old);
        let kind_mismatch = lambda_kinds
            .borrow()
            .iter()
            .any(|(slot, parameter_wide)| *slot == identity && *parameter_wide != wide);
        let slot = if !kind_mismatch && identity >= key && identity < key + width {
            start + (identity - key)
        } else {
            let size = if wide { 2 } else { 1 };
            lambda_frame.set(Some((start, width, key, next + size)));
            next
        };
        if slot != identity {
            late_slots.borrow_mut().insert(old, slot);
        }
        let end = slot + if wide { 2 } else { 1 };
        if code.next_slot() < end {
            code.set_next_slot(end);
        }
    };

    // A value for a type parameter is stored with its own type, which the lambdas of the expansion
    // read without a cast.
    let mut source_of: HashMap<u32, String> = HashMap::new();
    // The library locals that hold an element of an array whose class is known (`aload a; iload i;
    // aaload; astore e` of `fold` over a `vararg`): the element's class, which a lambda parameter
    // given that local needs no cast to. Only casts read it; the receiver is not read in place.
    let mut element_of: HashMap<u32, String> = HashMap::new();
    // The library locals that ever hold an erased value (an `Object` call result given for a type
    // parameter, or a copy of such a local): a value returned from one of them is cast by its use.
    let mut erased_slots: HashSet<u32> = HashSet::new();
    // A receiver that is already on the stack (of a safe call), and that the body reads first and
    // only once, stays there: its load in the body is left out, as kotlinc does.
    let mut skip_loads: HashSet<u32> = HashSet::new();
    let mut stacked_slots: Vec<u32> = Vec::new();
    // The store of the last argument that was stored, which kotlinc's temporary-value elimination
    // drops with the body's first load of it (`@InlineOnly`, whose arguments have no table entry).
    let mut last_parameter_store: Option<usize> = None;
    let mut last_store_is_receiver = false;
    // The descriptor of the value stored in each parameter's local, which a cast of the body to
    // the same class after its load leaves redundant.
    let mut stored_parameter_types: HashMap<u32, String> = HashMap::new();
    // The temporary and descriptor of a receiver that is stored (not a caller's local), for the copy an outer
    // `this` hoist makes below.
    let mut receiver_temp: Option<(u16, String)> = None;
    // An in-place body's leading `new; dup` (a constructor's) is written before the arguments, which
    // are evaluated after it (`String(bytes, Charsets.UTF_8)`: `new; dup; aload_0; getstatic;
    // invokespecial`). The body starts after it.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
    let in_place_prefix_end = if in_place {
        in_place_prefix_len(&library.code.insns)
    } else {
        0
    };
    for insn in library.code.insns[..in_place_prefix_end]
        .iter()
        .filter(|insn| matches!(insn, Insn::Type(..) | Insn::Op(_)))
    {
        code.insn(insn.clone());
    }
    // The code of the first argument (after the receiver's): the box scan (`unbox_erased_locals`) starts
    // here, so an inline call in the receiver (`xs.apply { add("x" to 2) }.fold(0) { }`) that boxes a value
    // for its own call does not stop the rewrite of this call's boxes.
    let mut arg_start: Option<usize> = None;
    code.vararg_gap = receiver_gap;
    for (index, parameter) in passed.iter().enumerate() {
        if index == 1 {
            code.vararg_gap = None;
        }
        if index == usize::from(receiver.is_some()) && arg_start.is_none() {
            arg_start = Some(code.insn_count());
        }
        if index == 0 && const_receiver.is_some() {
            continue;
        }
        if let Passed::Value(value) = parameter {
            if aliases.contains_key(&slot_of[index]) && !in_place {
                continue;
            }
            if let Expr::GetLocal { id, .. } = value
                && *id == code::STACKED
                && passed.len() == 1
                && first_load(&library.code) == Some(slot_of[index])
                && loads.get(&slot_of[index]) == Some(&1)
            {
                let stacked = code
                    .stacked
                    .take()
                    .ok_or_else(|| "a receiver on the stack is missing".to_owned())?;
                // The stacked receiver is cast to the body's receiver class as a value pushed
                // for it would be (`s?.isEmpty()` of a `String`: `checkcast CharSequence` after
                // the `ifnull`; derived from kotlinc output).
                if index == 0
                    && stacked.starts_with('L')
                    && let Ok(wanted) = code::descriptor(&types[index])
                    && wanted.starts_with('L')
                    && wanted != OBJECT
                    && wanted != stacked
                {
                    code.insn(Insn::Type(
                        op::CHECKCAST,
                        wanted[1..wanted.len() - 1].to_owned(),
                    ));
                }
                skip_loads.insert(slot_of[index]);
                stacked_slots.push(slot_of[index]);
                continue;
            }
            let pushed = match pushed_receiver.take() {
                Some(pushed) if index == 0 => pushed,
                _ => {
                    // A stored argument starts with its own line mark (`plusElement(toHeaderValue())`:
                    // the implicit `this` load marks it).
                    if !in_place
                        && !code.in_reference
                        && index > 0
                        && matches!(value, Expr::Call { dispatch: Some(receiver), .. } if matches!(**receiver, Expr::This { .. }))
                        && value.line() != 0
                    {
                        code.line(value.line());
                    } else if !in_place
                        && !code.in_reference
                        && index > 0
                        && code::expr_start_line(value) != 0
                    {
                        // Each stored argument is generated by
                        // `genValueAndPut` with `codegen.gen`, whose visit marks the argument's
                        // start line (`s.replaceFirst(\nRegex(..),\n"x")`: `line 3` at the `new`,
                        // `line 4` at the `ldc`).
                        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
                        code.line(code::expr_start_line(value));
                    }
                    // An in-place receiver of an `@InlineOnly` call on another line than the call: the
                    // expansion's `nop` stays before the receiver's own line, which its load marks
                    // (derived from kotlinc output: `allnop15s8a`, `line 4: 90` at the `nop`, `line 3: 91`
                    // at the `aload_1` of `requestHeaders\n.trim()`).
                    if in_place
                        && index == 0
                        && !code.in_reference
                        && library.inline_only
                        && inline_right_after_inline
                        && matches!(value, Expr::GetLocal { id, .. } if *id != code::STACKED)
                        && value.line() != 0
                        && value.line() != call_line
                    {
                        code.op(op::NOP);
                        code.line(value.line());
                    }
                    code.in_place_argument = in_place;
                    code.direct_inline_value = true;
                    // An inline call given for an erased parameter leaves its erased value uncast
                    // (`m[k] = v.ifEmpty { null }`: `set`'s `value`; derived from kotlinc output).
                    code.erased_inline_argument = index > 0
                        && matches!(types[index], Type::Param { .. })
                        && descriptors[index] == OBJECT
                        && matches!(value, Expr::Call { function, safe: false, .. }
                            if function.flags.inline && function.flags.body_class.is_some());
                    code.inline_only_argument = library.inline_only
                        && !receiver_like_argument(receiver)
                        && feeds_lambda(&library.code, slot_of[index]);
                    // An inline call given for a later parameter is lowered before that parameter's
                    // temporary is taken: its expansion's locals start at that slot, which its value
                    // then takes (`m[k] = v.ifEmpty { null }`: `$this$ifEmpty` and `value` share it).
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
                    // A `&&` / `||` argument of an `@InlineOnly` call (`require(n == h && cells.all { .. })`) is
                    // lowered before the body's frame too: an inline call in it takes the slots from the
                    // call's entry, as kotlinc's `all` does (derived from kotlinc output, probes of
                    // `Grid.<init>` in sweep `e21`, row 15u41i3: the temps of `all` were at slot 5 instead of 3).
                    // An array literal given for a later parameter (`observable(intArrayOf(1, 2)) { .. }`) keeps its
                    // temporary in the parameter's slot too: kotlinc stores the array in that slot, then copies it
                    // into the body's local (`astore_2; aload_2; astore_2`), derived from kotlinc output (probe `b3`
                    // of row 15r44a1a2f).
                    let late_call = (index > 0
                        && !in_place
                        && matches!(value, Expr::Call { function, safe: false, .. }
                            if function.flags.inline && function.flags.body_class.is_some()))
                        || (index > 0 && !in_place && is_array_literal(value))
                        || (!in_place
                            && library.inline_only
                            && (matches!(value, Expr::And { .. } | Expr::Or { .. })
                                || is_long_range_in(value)));
                    let late_frame = late_call.then(|| {
                        let saved = code.save_slots();
                        let own = new_slot(slot_of[index]);
                        if own < saved {
                            code.set_next_slot(own);
                        }
                        saved
                    });
                    // kotlinc marks the call's line before the first argument that is not a plain
                    // parameter load (`maxOf(x, 0)`: before the constant), so the body's start entry
                    // moves there.
                    // An in-place argument after plain parameter loads is the first that is not one
                    // (`String(this, Charsets.UTF_8)`: before the `getstatic`, derived from kotlinc output).
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
                    let first_non_plain_in_place = in_place
                        && in_place_prefix_end > 0
                        && !matches!(value, Expr::GetLocal { .. } | Expr::This { .. })
                        && passed[..index].iter().all(|earlier| {
                            matches!(
                                earlier,
                                Passed::Value(Expr::GetLocal { .. } | Expr::This { .. })
                            )
                        });
                    if library.inline_only
                        && !code.in_reference
                        && !defer_call_line
                        && index > 0
                        && (matches!(value, Expr::Const { .. }) || first_non_plain_in_place)
                        && !code.inside_condition
                    {
                        let moved = if first_non_plain_in_place {
                            code.line_before_in_place_argument(call_line)
                        } else {
                            code.line_before_non_load(call_line)
                        };
                        // A `Char.code` receiver reset the last line and left no entry to move, so the call's
                        // line is written before the constant (`sb.append(ch.code.toString(16))` has `line 2: 8`
                        // at the `bipush 16`, derived from kotlinc output: probe `p4` of 15u45b4).
                        if !moved && code.char_code_reset_at == Some(code.line_count()) {
                            let mapped = code.map_line(call_line);
                            code.line_mark(mapped);
                        }
                    }
                    let pushed = expression(code, facades, value);
                    if let Some(saved) = late_frame {
                        let now = code.save_slots();
                        code.free_temporaries(saved.max(now));
                    }
                    code.in_place_argument = false;
                    code.erased_inline_argument = false;
                    let pushed = pushed?;
                    // A platform receiver that the body takes in place is checked where it is pushed; one
                    // that is stored in a local is not (`payload.array().inputStream(..)` of `MemoryBody`).
                    if let (0, Some(receiver_type), Some(_), true) =
                        (index, &function.receiver, receiver, in_place)
                    {
                        code::check_platform_receiver(code, value, &pushed, receiver_type);
                    }
                    pushed
                }
            };
            // An `@InlineOnly` receiver that the body never reads (`String.Companion.format`, whose body is
            // `java.lang.String.format(format, *args)`) is evaluated and dropped, not stored: kotlinc's
            // inliner pops it (`getstatic StringCompanionObject.INSTANCE; pop`), and the slot it would take
            // stays reserved for the body's locals. Derived from kotlinc output (fixture `unusedrecv15u14b`).
            if index == 0
                && receiver.is_some()
                && library.inline_only
                && !in_place
                && !stored.contains(&slot_of[0])
                && !loads.contains_key(&slot_of[0])
            {
                code.op(if Kind::width(&descriptors[0]) == 2 {
                    op::POP2
                } else {
                    op::POP
                });
                continue;
            }
            let erasure = &descriptors[index];
            let stored = if matches!(types[index], Type::Param { .. })
                && pushed.starts_with('L')
                && erasure.starts_with('L')
                && erasure != &pushed
                && erasure != OBJECT
            {
                // A value of a bounded type parameter is cast to its erasure (the first bound), as kotlinc's
                // inliner casts it where the body reads it.
                let internal = erasure[1..erasure.len() - 1].to_owned();
                code.insn(Insn::Type(op::CHECKCAST, internal));
                source_of.insert(slot_of[index], erasure.clone());
                erasure.clone()
            } else if matches!(types[index], Type::Param { .. }) {
                // The erased result of a generic call (`last()` is `Object`) is cast to the call's
                // type first, as kotlinc materializes a call at its type.
                let pushed = match value {
                    // The class's `this` given for a type parameter is cast to its class where it is stored
                    // (`with(this) { }`, derived from kotlinc output).
                    Expr::This {
                        target: kt_front::fir::ThisTarget::Class(_),
                        ..
                    } if pushed.starts_with('L')
                        && pushed != OBJECT
                        && erasure == OBJECT
                        && function.receiver.is_none()
                        && !lambda_hoists_captured(code, &lambda_slots) =>
                    {
                        code.insn(Insn::Type(
                            op::CHECKCAST,
                            pushed[1..pushed.len() - 1].to_owned(),
                        ));
                        pushed
                    }
                    // A class `this` given as the extension receiver of an inline lambda's function that
                    // reads its receiver once (`run { }`, `let { }`, `this.run { }`) is cast where it is
                    // stored into the lambda's receiver. A body that returns its receiver (`apply`, `also`)
                    // stores it uncast and casts the copy into the lambda (the `stored_erased` path).
                    // Derived from kotlinc output: `aload_0; checkcast A; astore_2` for `run { f + 1 }`.
                    Expr::This {
                        target: kt_front::fir::ThisTarget::Class(_),
                        ..
                    } if pushed.starts_with('L')
                        && pushed != OBJECT
                        && erasure == OBJECT
                        && function.receiver.is_some()
                        && !lambda_slots.is_empty()
                        && loads.get(&slot_of[index]) == Some(&1)
                        && !returns_receiver(&library.code, Some(slot_of[index]))
                        && !lambda_hoists_captured(code, &lambda_slots) =>
                    {
                        code.insn(Insn::Type(
                            op::CHECKCAST,
                            pushed[1..pushed.len() - 1].to_owned(),
                        ));
                        pushed
                    }
                    // An inline call's value is left as its expansion leaves it: the erased value
                    // given for an erased parameter is not cast (`m[k] = v.ifEmpty { null }`,
                    // derived from kotlinc output).
                    Expr::Call { function, .. }
                        if pushed == OBJECT
                            && !(function.flags.inline && erasure == OBJECT)
                            // A body with a local of its own for the parameter stores the erased
                            // value as it is; its uses cast it (`fold(next(request)) { }`), as an
                            // `@InlineOnly` body that loads it twice does (`next(r).apply { }`).
                            && library.inline_only
                            && loads.get(&slot_of[index]).copied().unwrap_or(0) <= 1
                            && matches!(function.return_type, Type::Param { .. })
                            && matches!(value.ty(), Type::Class { .. })
                            && code::descriptor(&value.ty())
                                .is_ok_and(|d| d.starts_with('L') && d != OBJECT) =>
                    {
                        let wanted = code::descriptor(&value.ty())?;
                        code.insn(Insn::Type(
                            op::CHECKCAST,
                            wanted[1..wanted.len() - 1].to_owned(),
                        ));
                        wanted
                    }
                    // A function value's `invoke` casts its own result, which a body with a local of
                    // its own stores erased all the same.
                    _ if (!library.inline_only
                        || loads.get(&slot_of[index]).copied().unwrap_or(0) > 1)
                        && pushed.starts_with('L')
                        && pushed != OBJECT
                        && code::is_function_invoke(value)
                        && code.drop_checkcast() =>
                    {
                        OBJECT.to_owned()
                    }
                    _ => pushed,
                };
                // A class `this` given as an extension receiver of a type parameter is stored erased
                // (`Object`); its lambda's receiver copy is cast to the class (derived from kotlinc output).
                let stored_erased = function.receiver.is_some()
                    && erasure == OBJECT
                    && matches!(
                        value,
                        Expr::This {
                            target: kt_front::fir::ThisTarget::Class(_),
                            ..
                        }
                    );
                // The receiver of a generic inline call that is a non-null `kotlin.Result` is stored boxed
                // (row 15u39c8a): its slot holds a `Result`, not an erased `Object`.
                let boxed_result_receiver = index == 0
                    && receiver.is_some()
                    && erasure == OBJECT
                    && pushed == OBJECT
                    && code::is_non_null_result(&value.ty());
                source_of.insert(
                    slot_of[index],
                    if stored_erased {
                        ERASED_THIS.to_owned()
                    } else if boxed_result_receiver {
                        "Lkotlin/Result;".to_owned()
                    } else {
                        pushed.clone()
                    },
                );
                if pushed == OBJECT && !boxed_result_receiver {
                    erased_slots.insert(slot_of[index]);
                }
                // A primitive value given for an erased type parameter (`fold(0)`) is boxed into the
                // library's `Object` local, which the body loads as a reference.
                // The primitive receiver of an inline `let` is not boxed: it goes straight into the
                // lambda's parameter (kotlinc's `x.let { it * 2 }` on an `Int` is `iload_0; istore_1`;
                // derived from kotlinc output).
                if (primitive_let_receiver || wide_apply_receiver)
                    && index == 0
                    && !pushed.starts_with(['L', '['])
                {
                    pushed
                } else if erasure == OBJECT
                    && (index > 0 || receiver.is_none() && function.name != "with")
                    && matches!(
                        value.ty(),
                        Type::Class {
                            nullable: false,
                            ..
                        }
                    )
                    && code::is_module_value_class(&value.ty())
                {
                    // A module value class given for an erased local is boxed by its `box-impl` (`fold(Qty(0))`:
                    // `constructor-impl; box-impl; astore`, derived from kotlinc output, probe `e10a`).
                    code::box_for(code, &pushed, &value.ty());
                    OBJECT.to_owned()
                } else if boxed_result_receiver {
                    // The receiver of a generic inline call that is a non-null `kotlin.Result` is boxed by its
                    // `box-impl` where it is stored (`r.takeIf { }`: `aload; box-impl; astore`; derived from
                    // kotlinc output, probe q4 of row 15u39c8a).
                    code::box_for(code, &pushed, &value.ty());
                    OBJECT.to_owned()
                } else if !pushed.starts_with('L') && !pushed.starts_with('[') && erasure == OBJECT
                {
                    // The box of an `Int`, `Long` or `Double` (`box_value`) that an erased local takes.
                    let kind = match pushed.as_str() {
                        "I" => Some('I'),
                        "J" => Some('J'),
                        "D" => Some('D'),
                        "Z" => Some('Z'),
                        "S" => Some('S'),
                        "B" => Some('B'),
                        "F" => Some('F'),
                        "C" => Some('C'),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        boxed_slots.push((u32::from(new_slot(slot_of[index])), kind));
                    }
                    crate::lambda::box_value(code, &pushed);
                    OBJECT.to_owned()
                } else {
                    pushed
                }
            } else {
                // An array argument is the source of its elements (`forEach` of a `String[]`).
                if pushed.starts_with('[') {
                    source_of.insert(slot_of[index], pushed.clone());
                }
                // A platform value (`body.payload.array()`) given for a non-null parameter is
                // checked before it is stored, as kotlinc does.
                if (pushed.starts_with('L') || pushed.starts_with('['))
                    && !code::is_nullable(&types[index])
                    && let Some(text) = code::platform_text(value)
                {
                    code.op(op::DUP);
                    code.insn(Insn::Ldc(Constant::String(text)));
                    code.insn(Insn::Method(
                        op::INVOKESTATIC,
                        "kotlin/jvm/internal/Intrinsics".to_owned(),
                        "checkNotNullExpressionValue".to_owned(),
                        "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                        false,
                    ));
                }
                // A platform `Int!` call given for a primitive parameter is unboxed after its check, as kotlinc
                // does (`dup; ldc "ai(...)"; checkNotNullExpressionValue; checkcast Number; intValue`; derived
                // from kotlinc output, fixture platop15r35aq9). A platform wrapper without its check text is
                // an error, not wrong bytes (row 15r35aq9).
                let pushed = match code::descriptor(&types[index]) {
                    Ok(wanted)
                        // A primitive only: a platform array (`int[]!` of `Arrays.copyOfRange`) is not unboxed.
                        if !wanted.starts_with('L')
                            && !wanted.starts_with('[')
                            && pushed == crate::lambda::boxed(&wanted)
                            && matches!(value.ty(), kt_front::types::Type::Flexible(..)) =>
                    {
                        if code::platform_text(value).is_none() {
                            return Err(
                                "a platform value of this shape is not lowered yet (row 15r35aq17)"
                                    .to_owned(),
                            );
                        }
                        crate::lambda::unbox_result(code, &wanted)?
                    }
                    _ => pushed,
                };
                checkcast_parameter(code, value, &pushed, &types[index])?;
                descriptors[index].clone()
            };
            if in_place {
                skip_loads.insert(slot_of[index]);
                stacked_slots.push(slot_of[index]);
                continue;
            }
            // An `@InlineOnly` body's receiver store is the store of its lambda's parameter, which
            // is on the call's line.
            if index == 0
                && receiver_is_inline_call
                && library.inline_only
                && !lambda_slots.is_empty()
            {
                code.line(call_line);
            }
            // kotlinc writes the receiver's line again at the store of a `let` parameter whose receiver is an inlined
            // `also` on a primitive (`5.also { }.let { it + 1L }`: `line 2` at the `iload` and at the `istore`; derived
            // from kotlinc output, probe `p1`, row 15u36o2c1).
            if index == 0
                && primitive_let_receiver
                && function.name == "let"
                && library.inline_only
                && !lambda_slots.is_empty()
                && matches!(receiver, Some(Expr::Call { function: f, .. }) if f.name == "also" && f.flags.inline)
            {
                code.line_again(call_line);
            }
            // An argument that is an `@InlineOnly` expansion ends with its line entry; kotlinc resets
            // the last line after inlining and writes it again at the next expression's mark, past the
            // store of the parameter's temporary, which has no mark of its own (derived from kotlinc
            // output: `replaceFirst("^x".toRegex(), "")` has `line 4` at the `ldc ""`).
            // The same holds for a source inline body (`xs.fold(listOf()) { }`: the `nop` after the stored
            // `listOf()` carries the call's line, derived from kotlinc output).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:markLineNumberAfterInlineIfNeeded
            // The receiver of an `@InlineOnly` body that is an inline call ending on the call's line (the line
            // written again after the inner lambda, `xs.filter { }.sumOf { }`) moves past its store too: the
            // body's first instruction carries the line (derived from kotlinc output, probe `q1` of row 15u43f2a1).
            // Only a receiver that the parameter's cast reaches (`checkcast Iterable` of `sumOf`): a `let` receiver
            // of a generic type has no cast after the `nop`, and its mark stays before the store.
            let receiver_moved = index == 0
                && library.inline_only
                && receiver_is_inline_call
                && !code.in_reference
                && code.line_is_at_end()
                && code.last_line() == Some(code.map_line(call_line))
                && matches!(
                    code.insns()
                        .iter()
                        .rev()
                        .find(|insn| !matches!(insn, Insn::Label(_))),
                    Some(Insn::Type(op::CHECKCAST, _))
                );
            // The primitive argument of `with` that is a plain local or parameter: kotlinc's line entry of the
            // call sits on the store of the inlined parameter, not on the load (derived from kotlinc output,
            // probes `target/probe-15u22c6b/k1`: `paramStmt` has `line 13: 1` at the `istore`, rmt had `0`).
            let with_local_argument = index == 0
                && function.name == "with"
                && library.inline_only
                && !lambda_slots.is_empty()
                && !code.in_reference
                && !in_place
                && matches!(value, Expr::GetLocal { .. })
                && code::descriptor(&value.ty()).is_ok_and(|d| !d.starts_with(['L', '[']));
            let moved_line = if (index > 0
                && !code.in_reference
                && matches!(value, Expr::Call { function, .. }
                    if function.flags.inline && is_inline_only(facades, function))
                && code.line_is_at_end())
                || receiver_moved
            {
                let line = code.last_line();
                if let Some(line) = line {
                    code.drop_line_at_end(line);
                }
                line
            } else {
                None
            };
            // A receiver that is an `@InlineOnly` expansion feeding an `@InlineOnly` body: the line
            // the expansion ended on (after its value's `checkcast`) is written at the next
            // expression's mark, past the receiver's store and a constructor's `new; dup`
            // (derived from kotlinc output: `a.replaceFirst(..).replaceFirst("x".toRegex(), "")`
            // has the entry at the inlined `toRegex` receiver's `ldc`).
            if index == 0
                && library.inline_only
                && lambda_slots.is_empty()
                && !code.in_reference
                && std::mem::take(&mut code.line_after_expansion)
                && matches!(value, Expr::Call { function, .. }
                    if function.flags.inline && is_inline_only(facades, function))
            {
                code.carry_line_at_end();
            }
            // A receiver that is a source-or-library inline call (not `@InlineOnly`) feeding an `@InlineOnly` body
            // with a lambda: its line entry moves past the receiver's store, to the body's first load (`$this$takeIf`).
            // Derived from kotlinc output: `xs.indexOfFirst { }.takeIf { }` has `line 1` at the `aload` after `astore`.
            if index == 0
                && receiver_is_inline_call
                && library.inline_only
                && !lambda_slots.is_empty()
                && !code.in_reference
                && loads.get(&slot_of[index]).copied().unwrap_or(0) > 1
                && code.line_is_at_end()
            {
                code.carry_line_at_end();
            }
            last_parameter_store = Some(code.insn_count());
            last_store_is_receiver = index == 0;
            stored_parameter_types.insert(slot_of[index], stored.clone());
            // A safe access's receiver stored by the body: the call's line follows the store
            // (`code.stacked_call_line`).
            let stacked_line = index == 0
                && stacked_call_line
                && matches!(value, Expr::GetLocal { id, .. } if *id == code::STACKED)
                // A receiver loaded once goes on to the lambda's parameter (`let`): no store of its own.
                && loads.get(&slot_of[index]).copied().unwrap_or(0) > 1
                && code.last_line() == Some(code.map_line(call_line));
            if stacked_line {
                code.pop_line();
            }
            // An `@InlineOnly` body with a lambda, given a receiver that is an `@InlineOnly` expansion on its own
            // line: kotlinc marks the receiver's line again at its store, after the expansion reset the line
            // (`?.takeIf { }` of `value.trim()`, `objext15s5e`). Derived from kotlinc output.
            if index == 0
                && library.inline_only
                && !lambda_slots.is_empty()
                && !code.in_reference
                && matches!(value, Expr::Call { function, extension, .. }
                    if function.flags.inline
                        && is_inline_only(facades, function)
                        // A constant receiver is pushed in place (`"..".toRegex().let { }`), no mark.
                        && !matches!(extension.as_deref(), Some(Expr::Const { .. })))
                && value.line() != 0
                && value.line() != call_line
            {
                let mapped = code.map_line(value.line());
                code.line_forced(mapped);
            }
            let call_mapped = code.map_line(call_line);
            if with_local_argument && let Some(line) = code.take_line_before_value(call_mapped) {
                code.raw_line(line);
            }
            code.store(&stored, new_slot(slot_of[index]));
            if index == 0 && !matches!(value, Expr::GetLocal { .. }) {
                receiver_temp = Some((new_slot(slot_of[index]), stored.clone()));
            }
            if stacked_line {
                code.line(call_line);
            }
            if let Some(line) = moved_line {
                code.raw_line(line);
            }
            if index == 0 && keep_receiver_copy && receiver.is_some() {
                receiver_copy_end = Some(new_slot(slot_of[index]));
            }
            // A link of a chain that is not an elvis's keeps only its receiver copy after it, and frees its
            // parameters (derived from kotlinc output, `takeletslot15s8s` `v1`: `takeIf`'s `$this$takeIf` in
            // slot 3, its `p0` and marker in 4 and 5 are free for the `let`'s `it`).
            if index == 0 && keep_chain_statement && !keep_receiver_copy && receiver.is_some() {
                receiver_copy_end = Some(new_slot(slot_of[index]) + 1);
            }
            parameters_end = parameters_end.max(
                new_slot(slot_of[index])
                    + if matches!(stored.as_str(), "J" | "D") {
                        2
                    } else {
                        1
                    },
            );
            // The call's line follows the receiver's store (kotlinc marks a call after its
            // arguments); a receiver on an earlier line of a body with locals of its own has it
            // even when the call's line was not written before (`a +\n xs\n.map { }`).
            let receiver_before = index == 0
                && !library.inline_only
                && !code.in_reference
                && !receiver_is_inline_call
                && receiver.is_some()
                && matches!(parameter, Passed::Value(value) if value.line() != 0 && value.line() < call_line);
            if index == 0 && (std::mem::take(&mut deferred_call_line) || receiver_before) {
                code.line(call_line);
            }
            // A receiver that is itself an inline call ends with a `nop`, and the expansion that it feeds
            // starts with one too, as kotlinc marks the boundary.
            // An `@InlineOnly` body has no locals for its parameters, so it keeps no `nop`
            // (`RedundantNopsCleanupMethodTransformer`).
            // The cleanup drops it when another argument follows before the body's locals start
            // (`map { }.fold(this) { }`).
            if index == 0 && receiver_is_inline_call && !library.inline_only {
                code.line(call_line);
                code.optional_nop();
            }
            if index == 0 && receiver_is_inline_only_call && !library.inline_only {
                code.drop_repeated_last_line();
                code.line_again(call_line);
                code.optional_nop();
            }
            // A source inline function's expansion as the receiver of an `@InlineOnly` body without
            // lambdas left the call's line to this body (`code.defer_call_line`): it follows the
            // receiver's store (`loadMetaResource<T>(..).reader()`; derived from kotlinc output).
            if index == 0
                && receiver_is_inline_call
                && library.inline_only
                && lambda_slots.is_empty()
                && matches!(parameter, Passed::Value(Expr::Call { function, .. })
                    if matches!(function.origin, kt_front::symbols::Origin::Source { .. }))
            {
                code.line(call_line);
            }
        }
        if let Passed::Vararg(elements) = parameter {
            code::vararg_array(code, facades, function, elements, None)?;
            last_parameter_store = Some(code.insn_count());
            source_of.insert(slot_of[index], descriptors[index].clone());
            // An element that is an inlined expansion (`"%02x".format(s[0].code)`, `Char.code`) leaves the
            // call's line before the array is stored: kotlinc writes the line again (derived from kotlinc output).
            if library.inline_only
                && !code.in_reference
                && call_line != 0
                && elements.iter().any(|(_, element)| {
                    matches!(element, Expr::Call { function, .. } if function.flags.inline)
                        || matches!(element, Expr::GetProperty {
                            property: kt_front::fir::PropertyTarget::Property(property),
                            extension: Some(receiver),
                            ..
                        } if property.name == "code" && code::descriptor(&receiver.ty()).is_ok_and(|d| d == "C"))
                })
            {
                // The line is written before the array's final load, as kotlinc writes it.
                let last = match code.insns().last() {
                    Some(Insn::Var(op::ALOAD, _)) => code.pop_insn(),
                    _ => None,
                };
                code.line_again(call_line);
                if let Some(insn) = last {
                    code.insn(insn);
                }
            }
            code.store(&descriptors[index], new_slot(slot_of[index]));
            parameters_end = parameters_end.max(
                new_slot(slot_of[index])
                    + if matches!(descriptors[index].as_str(), "J" | "D") {
                        2
                    } else {
                        1
                    },
            );
        }
        if let Passed::Default(_) = parameter {
            for insn in &defaults[&index] {
                code.insn(insn.clone());
            }
            if !(index == 1 && swap_second) {
                last_parameter_store = Some(code.insn_count());
                code.store(&descriptors[index], new_slot(slot_of[index]));
                parameters_end = parameters_end.max(
                    new_slot(slot_of[index])
                        + if matches!(descriptors[index].as_str(), "J" | "D") {
                            2
                        } else {
                            1
                        },
                );
            } else {
                last_parameter_store = None;
            }
        }
    }
    // The receiver's gap is taken by its first array, if any (see `vararg_array`); a later one takes a slot as usual.
    code.vararg_gap = None;
    // The body of an `@InlineOnly` function is on the call's line, which starts after the
    // arguments (a receiver on an earlier line, `x\n.apply { }`, keeps its own line).
    // An aliased receiver takes the line at its first load instead (`alias_line`).
    // A safe access that marked the call's line before the receiver's load has it already
    // (`code.call_line_marked`).
    if library.inline_only
        && !code.in_reference
        && !defer_call_line
        && alias_line.is_none()
        && !in_place
        && !call_line_marked
    {
        // In a condition, the receiver's expansion wrote the line already (`markLineNumberAfterInlineIfNeeded`).
        if inline_only_receiver && !code.inside_condition {
            code.line_again(call_line);
        } else {
            code.line(call_line);
        }
    }

    // A body with a loop (a backward jump) or exception handlers runs on an empty stack: the values
    // under the call are stored in spill slots after the arguments, the top first, and reloaded
    // after the body, under its value.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:inlineCall
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/FixStackMethodTransformer.kt:transform
    let spill_top_level = code.marker_scope.is_empty();
    let mut stack_spills: Vec<(u16, Kind)> = Vec::new();
    if requires_empty_stack(&library.code)
        && !code.in_reference
        && skip_loads.is_empty()
        && !swap_second
        && let Some(stack) = caller_stack(code)
    {
        let mut offset = code.spill_depth;
        // Inside an inlined lambda, the spilled values take the slots after the arguments, and the
        // body's locals come after them (derived from kotlinc output: `run { act(flatMap { }) }`
        // spills `act` in the slot after `$this$flatMap$iv`, before `$i$f$flatMap`).
        let mut nested = 0;
        // A constructor's `new; dup` under the arguments are at the bottom: their slots are
        // reserved, and their stores go with them (`code.uninitialized_below`).
        if !spill_top_level && uninitialized_below > 0 {
            code.reserve(uninitialized_below);
            nested += uninitialized_below;
        }
        for kind in stack {
            let width: u16 = if kind.wide() { 2 } else { 1 };
            let slot = if spill_top_level {
                offset
            } else {
                code.reserve(width as u32);
                nested += u32::from(width);
                new_slot_base(next_parameter + nested - u32::from(width))
            };
            offset += width;
            stack_spills.push((slot, kind));
        }
        if !spill_top_level {
            spill_shift.set(
                stack_spills
                    .iter()
                    .map(|(_, kind)| if kind.wide() { 2 } else { 1 })
                    .sum::<u32>()
                    + uninitialized_below,
            );
        }
        // In an inlined lambda's body entered on an empty stack, the values are spilled by the
        // lambda node's FixStack: above the node's `maxLocals` and the spills still live in it, so a
        // later call's spill takes an earlier one's slot again once that is restored, which the
        // lambda's sorter then numbers alike (derived from kotlinc output, `flatspill15s7c`: `Req`
        // in the slot of the inner `let`'s `Companion`). Their own slots stay reserved here, for a
        // body that keeps its numbers (`EXPAND_SPILL`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/LocalVariablesManager.kt:allocateVariablesForBeforeInlineMarker
        let node_spill =
            !spill_top_level && code.body_depth > 0 && code.body_stack_bases.last() == Some(&0);
        let live = code.node_spills_live.last().copied().unwrap_or(0);
        let offsets: Vec<u16> = spill_offsets_of(&stack_spills)
            .into_iter()
            .map(|offset| offset + live)
            .collect();
        if node_spill && let Some(last) = code.node_spills_live.last_mut() {
            *last += stack_spills
                .iter()
                .map(|(_, kind)| if kind.wide() { 2 } else { 1 })
                .sum::<u16>();
        }
        for (at, (slot, kind)) in stack_spills.iter().enumerate().rev() {
            if spill_top_level {
                let index = code.insn_count();
                code.store(kind.descriptor(), 0);
                code.spill_sites.push((index, *slot));
            } else {
                let index = code.insn_count();
                code.store(kind.descriptor(), *slot);
                if node_spill {
                    code.inner_spills
                        .push((index, offsets[at] | crate::code::EXPAND_SPILL));
                }
            }
        }
    }
    let spill_width: u16 = stack_spills
        .iter()
        .map(|(_, kind)| if kind.wide() { 2 } else { 1 })
        .sum();
    if spill_top_level {
        code.spill_depth += spill_width;
    }
    // In a member of an anonymous object, a lambda's captured local that the object holds in a field
    // is a bound value of the lambda: kotlinc reads the field into a temporary after the arguments,
    // before the body's locals, and the lambda reads the temporary.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
    let mut bound_values: Vec<LocalId> = Vec::new();
    // The hoisted `Ref` cells that the body marks as shared locals, unmarked when the body ends (row 15r44g3b2).
    let mut hoisted_cells: Vec<LocalId> = Vec::new();
    // The slot after the bound values, where an inlined lambda's frame starts at the earliest.
    let mut bound_end: u16 = 0;
    // A bound reference's receiver field is read into a temporary first (`aload_0; getfield; astore`), before
    // the lambda's parameters are copied. Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
    for (id, receiver) in &bound_receivers {
        let descriptor = crate::code::expression(code, facades, receiver)?;
        let width = Kind::width(&descriptor);
        let slot = new_slot_base(next_parameter);
        code.reserve(width);
        spill_shift.set(spill_shift.get() + width);
        code.store(&descriptor, slot);
        code.slots.insert(*id, (slot, descriptor));
        bound_values.push(*id);
        bound_end = bound_end.max(slot.saturating_add(width as u16));
    }
    // The captured hoists are written here; a line entry at their start moves past them.
    let hoist_from = code.insns().len();
    if !code.in_reference
        && let (Some(this_class), Some(this_slot)) = (code.this_class.clone(), code.this_slot)
    {
        for parameter in &passed {
            let Passed::Lambda(lambda) = parameter else {
                continue;
            };
            for capture in &lambda.captures {
                // A captured extension receiver of the anonymous object (`this@wrap` read in the body) is
                // hoisted from its field as a captured local is (derived from kotlinc output).
                if let kt_front::fir::Capture::Receiver { key, .. } = capture {
                    if code.inline_receivers.contains_key(key)
                        || code.receiver_hoists.contains_key(key)
                        || code.receiver_key == Some(*key)
                    {
                        continue;
                    }
                    let Some((field, field_descriptor)) = code.receiver_fields.get(key).cloned()
                    else {
                        continue;
                    };
                    let width = Kind::width(&field_descriptor);
                    let slot = new_slot_base(next_parameter);
                    code.reserve(width);
                    spill_shift.set(spill_shift.get() + width);
                    code.load(&format!("L{this_class};"), this_slot);
                    code.insn(Insn::Field(
                        op::GETFIELD,
                        this_class.clone(),
                        field,
                        field_descriptor.clone(),
                    ));
                    code.store(&field_descriptor, slot);
                    code.receiver_hoists.insert(*key, (slot, field_descriptor));
                    bound_end = bound_end.max(slot.saturating_add(width as u16));
                    continue;
                }
                let kt_front::fir::Capture::Local { id, .. } = capture else {
                    continue;
                };
                if code.slots.contains_key(id) || bound_values.contains(id) {
                    continue;
                }
                let Some((field, descriptor)) = code.captured_fields.get(id).cloned() else {
                    continue;
                };
                let width = Kind::width(&descriptor);
                let slot = new_slot_base(next_parameter);
                code.reserve(width);
                spill_shift.set(spill_shift.get() + width);
                code.load(&format!("L{this_class};"), this_slot);
                code.insn(Insn::Field(
                    op::GETFIELD,
                    this_class.clone(),
                    field,
                    descriptor.clone(),
                ));
                code.store(&descriptor, slot);
                // A hoisted `Ref` cell is a shared local of the body: its reads and writes go through `element`
                // (derived from kotlinc output, probe `sharedinc15r44g3b`). Row 15r44g3b2.
                if code::is_cell(&descriptor) && !code.shared_locals.contains(id) {
                    code.shared_locals.insert(*id);
                    hoisted_cells.push(*id);
                }
                code.slots.insert(*id, (slot, descriptor));
                bound_values.push(*id);
                bound_end = bound_end.max(slot.saturating_add(width as u16));
            }
        }
    }
    let previous_outer_hoist = code.outer_hoist.clone();
    // A lambda that reads the enclosing class's `this` through the `this$0` field of an inner class (`apply { f() }`
    // with `f` a member of the outer class) gets that instance copied into a local before the lambda's receiver:
    // kotlinc stores `aload_0; getfield this$0` in a temporary, then the receiver, and the body reads the
    // temporary. Derived from kotlinc output (probes p1, p3, p4 of row 15u42a3: `astore_3` before the receiver's `astore 4`).
    if !code.in_reference
        && let (Some(this_class), Some(this_slot)) = (code.this_class.clone(), code.this_slot)
        && let Some((outer, field, outer_descriptor)) = code.outer_field.clone()
        && passed.iter().any(|parameter| {
            matches!(parameter, Passed::Lambda(lambda) if lambda.this_classes.iter().any(|class| {
                class.as_ref().is_some_and(|class| class.internal_name() == outer)
            }))
        })
    {
        let slot = new_slot_base(next_parameter);
        code.reserve(1);
        spill_shift.set(spill_shift.get() + 1);
        code.load(&format!("L{this_class};"), this_slot);
        code.insn(Insn::Field(
            op::GETFIELD,
            this_class,
            field,
            outer_descriptor.clone(),
        ));
        code.store(&outer_descriptor, slot);
        code.outer_hoist = Some((outer, slot, outer_descriptor));
        bound_end = bound_end.max(slot.saturating_add(1));
        // A receiver stored in a temporary and read once by the body (`let`, `run`, `with`) is copied into the
        // parameter's own local after the hoist, as kotlinc does (`aload_2; astore 4` with the hoist in slot 3;
        // probes p1, p2, p5, p7 of row 15u42a3b). A receiver read twice (`apply`, `also`) is copied already.
        if let Some((temp, temp_descriptor)) = receiver_temp.clone()
            && loads.get(&slot_of[0]) == Some(&1)
            && !aliases.contains_key(&slot_of[0])
        {
            let copy = new_slot_base(next_parameter);
            code.reserve(1);
            spill_shift.set(spill_shift.get() + 1);
            code.load(&temp_descriptor, temp);
            code.store(&temp_descriptor, copy);
            late_slots.borrow_mut().insert(slot_of[0], copy);
            bound_end = bound_end.max(copy.saturating_add(1));
            // The receiver's temporary stays allocated after the expansion (kotlinc keeps its slot): a hole, as
            // `hole_local` keeps a local's slot, so the next expansion's frame skips it.
            code.hole_local(temp);
        }
    }
    let hoist_to = code.insns().len();
    // The inlined body starts with a `nop`, which kotlinc keeps when it is the only instruction
    // between a line number (the call's, written after the arguments) and the start of the
    // parameters' locals (`$this$map$iv`), so that the line keeps an instruction.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:inlineCall
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantNopsCleanupMethodTransformer.kt:recordNopsRequiredForDebugger
    if !library.inline_only
        && !code.in_reference
        && code.line_is_at_end()
        && library.code.locals.iter().any(|local| {
            (local.index as u32) < next_parameter
                && !lambda_slots.contains_key(&(local.index as u32))
                && !aliases.contains_key(&(local.index as u32))
        })
    {
        code.op(op::NOP);
    }
    // kotlinc writes no line entry at a captured field's hoist: a line that starts at the hoist's first
    // instruction is written at the first instruction after the hoist.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
    code.move_lines_past(hoist_from, hoist_to);
    // kotlinc maps the body's lines as it copies them, so the lines after a lambda's `invoke` come after
    // the lines that the lambda's body maps (`fold { x?.let { } }`: `15555,2:472`, `1:474`,
    // `15557:475`). The lines up to the first lambda are mapped now, the others after each lambda.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/SMAP.kt:mapNewLineNumber
    let lambda_invokes: Vec<usize> = library
        .code
        .insns
        .iter()
        .enumerate()
        .filter(|(_, insn)| {
            matches!(insn, Insn::Method(op::INVOKEINTERFACE, owner, name, _, _)
                if name == "invoke" && owner.starts_with("kotlin/jvm/functions/Function"))
        })
        .map(|(index, _)| index)
        .collect();
    let mapped_lines = !(code.in_reference || library.inline_only);
    // The first label after each lambda's `invoke`, where the next part of the body is mapped.
    let phase_labels: Vec<Option<usize>> = lambda_invokes
        .iter()
        .map(|at| {
            library.code.insns[*at..]
                .iter()
                .find_map(|insn| match insn {
                    Insn::Label(label) => Some(*label),
                    _ => None,
                })
        })
        .collect();
    let source_call = code
        .frames
        .first()
        .map_or(call_line, |frame| frame.call_line);
    let LineMap {
        lines_by_label: lines,
        mut virt_of_line,
    } = if code.in_reference || library.inline_only {
        // The body of a reference, or of an `@InlineOnly` function, has no lines of its own, and no
        // source of the library is recorded.
        LineMap {
            lines_by_label: HashMap::new(),
            virt_of_line: HashMap::new(),
        }
    } else {
        // The lines of an expansion inside an inline function's expansion are mapped at the outermost call, as the
        // source map of kotlinc has them (`6#1:12,2`).
        let start = *code
            .smap_start
            .get_or_insert_with(|| facades.ranges(code.file).len());
        line_runs(
            facades,
            code.file,
            source_call,
            &library,
            lambda_invokes.first().copied(),
            &HashMap::new(),
            start,
        )?
    };
    let labels: Vec<usize> = (0..library.code.label_count)
        .map(|_| code.new_label())
        .collect();
    let end = code.new_label();
    // kotlinc drops the table entries of an `@InlineOnly` body's own locals (`require`'s
    // `message`), derived from kotlinc output.
    let drop_inline_only_locals = library.inline_only;
    let mut locals: Vec<&LocalVariableNode> = library
        .code
        .locals
        .iter()
        .filter(|local| !lambda_slots.contains_key(&(local.index as u32)))
        // An `@InlineOnly` function's parameters have no entries in the caller's table (kotlinc,
        // `reader` in `kotlin/io/ByteStreamsKt`); an inline function's do (`$this$map$iv`).
        .filter(|local| {
            !library.inline_only
                || (local.index as u32) >= next_parameter && !drop_inline_only_locals
        })
        .collect();
    let mut body_closed: Vec<LocalVariableNode> = Vec::new();
    refuse_lambda_objects(facades, function, &library.code.insns)?;
    let body = copy_singleton_objects(
        facades,
        function,
        &code.owner,
        &code.function_name,
        &code.function_descriptor,
        &library.code.insns,
        type_args,
    )?;
    let rewritten = copy_captured_lambdas(
        code,
        facades,
        function,
        reified_markers(facades, function, &body, type_args)?,
        &lambda_slots,
        type_args,
        &capture_aliases,
        platform_keys_receiver(receiver) || platform_argument,
    )?;
    // An `@InlineOnly` body keeps no locals, so the marker of a lambda inlined into it (`require`'s
    // `$i$a$-require-..`, overwritten by its message before any load) is a dead store that kotlinc's
    // optimizations drop with its `iconst_0`.
    let rewritten = if library.inline_only && !code.in_reference {
        let markers: HashSet<i32> = library
            .code
            .locals
            .iter()
            .filter(|local| local.name.starts_with("$i$"))
            .map(|local| local.index)
            .collect();
        let mut out = Vec::with_capacity(rewritten.len());
        let mut index = 0;
        while index < rewritten.len() {
            if let (Insn::Op(op::ICONST_0), Some(Insn::Var(op::ISTORE, slot))) =
                (&rewritten[index], rewritten.get(index + 1))
                && markers.contains(slot)
            {
                index += 2;
                continue;
            }
            out.push(rewritten[index].clone());
            index += 1;
        }
        out
    } else {
        rewritten
    };
    // The parameters given an `Int` literal that the body never stores to again hold constants.
    let constants: HashMap<u32, i32> = passed
        .iter()
        .enumerate()
        .filter_map(|(index, parameter)| match parameter {
            Passed::Value(value)
                if descriptors.get(index).is_some_and(|d| d == "I")
                    && !stored.contains(&slot_of[index]) =>
            {
                crate::code::constant_int(value).map(|n| (slot_of[index], n))
            }
            _ => None,
        })
        .collect();
    let rewritten = eliminate_body_temporaries(rewritten);
    let rewritten = fold_constant_conditions(rewritten, &constants, &library.code.handlers);
    let insns = &rewritten;
    let last_real = insns
        .iter()
        .rposition(|insn| !matches!(insn, Insn::Label(_)))
        .unwrap_or(0);
    let has_jumps = insns.iter().any(|insn| matches!(insn, Insn::Jump(..)));
    let calls_function = insns.iter().any(|insn| {
        matches!(
            insn,
            Insn::Method(op::INVOKEINTERFACE, owner, name, _, _)
                if name == "invoke" && owner.starts_with("kotlin/jvm/functions/Function")
        )
    });
    // A call of a function value that stays a call in the caller: not one of the lambdas the expansion
    // inlines (the `invoke` of a lambda parameter is its body, which leaves no call).
    let original = &library.code.insns;
    // A lambda whose value is the result of a call (or a constructor) ends the expansion with a `nop`, as
    // the call's value is returned, as kotlinc writes it.
    // A lambda that the body hands to an object it makes (`sortedBy`'s comparator) is not inlined
    // here and adds no `nop` (derived from kotlinc output).
    // The body's value is the lambda's: its last `return` follows an `invoke` (`let`, not
    // `firstOrNull`'s `return null`; derived from kotlinc output).
    let returns_invoke = library
        .code
        .insns
        .iter()
        .rposition(|insn| matches!(insn, Insn::Op(op::ARETURN)))
        .and_then(|at| {
            library.code.insns[..at]
                .iter()
                .rev()
                .find(|insn| !matches!(insn, Insn::Label(_) | Insn::Type(op::CHECKCAST, _)))
        })
        .is_none_or(|insn| !matches!(insn, Insn::Op(op::ACONST_NULL)));
    let value_call = returns_invoke
        && lambda_slots.iter().any(|(slot, lambda)| {
            lambda_ends_with_call(lambda) && !handed_to_object(&library.code, *slot)
        });
    let remaining_call = original.iter().enumerate().any(|(index, insn)| {
        matches!(
            insn,
            Insn::Method(op::INVOKEINTERFACE, owner, name, _, _)
                if name == "invoke" && owner.starts_with("kotlin/jvm/functions/Function")
        ) && !matches!(
            original[..index].iter().rev().find(|insn| !matches!(insn, Insn::Label(_))),
            Some(Insn::Var(op::ALOAD, slot)) if lambda_slots.contains_key(&(*slot as u32))
        )
    });
    let mut aliased: HashSet<u32> = aliases.keys().copied().chain(stacked_slots).collect();
    let mut current: Option<u32> = None;
    let mut last_virt: Option<u32> = None;
    let mut after_lambda = false;
    let mut dead_after_lambda = false;
    let inline_only_lines: HashSet<usize> = if library.inline_only && !code.in_reference {
        library.code.lines.iter().map(|(label, _)| *label).collect()
    } else {
        HashSet::new()
    };
    let mut lambda_since_line = false;
    // The primitive result of the lambda that the next `astore` of the body stores: the body's
    // `Object` local holds the lambda's `Int` (or other primitive) value, which kotlinc stores as that
    // primitive, and the slot is loaded as it (`use { it.read() }`).
    let mut primitive_result: Option<String> = None;
    let mut retyped: HashMap<u32, String> = HashMap::new();
    // A primitive `also` keeps its receiver in its primitive slot: the body's loads of the receiver (the `it` copy,
    // and the value it returns) are `iload`/`lload`, as kotlinc writes them (derived from kotlinc output, fixtures
    // `also15u36o2a` and `also15u36o2b`; no inline source read yet).
    if ((function.name == "also" && primitive_let_receiver) || wide_apply_receiver)
        && let Some(Passed::Value(value)) = passed.first()
        && !index0_receiver_is_platform_wrapper(function, value)
        && let Ok(prim) = code::descriptor(&value.ty())
    {
        retyped.insert(0, prim);
    }
    let mut line_after_lambda_written = false;
    let mut pending: Option<Rc<Lambda<'a>>> = None;
    // A body that returns its receiver (`else this` of `ifEmpty`) has the erasure of the receiver's type
    // parameter as one of its values, which the call's own type replaces with a cast.
    // A function that returns its receiver's own type parameter (`T.apply(): T`) has the receiver's type
    // as its value, so kotlinc does not cast it.
    let returns_own_receiver_type = matches!(
        (&function.receiver, &function.return_type),
        (Some(Type::Param { id: receiver, .. }), Type::Param { id: returned, .. }) if receiver == returned
    );
    // The receiver keeps the class it was stored with; a value of another class (the erasure of a
    // generic call's result, `ZipkinTraces(t, r).apply { }` stores an `HttpMessage`) is cast to the
    // call's class (derived from kotlinc output).
    let receiver_stored_as_expected = slot_of
        .first()
        .and_then(|slot| source_of.get(slot))
        .is_none_or(|stored| stored == ERASED_THIS || Some(stored.as_str()) == expected.as_deref());
    let own_receiver_return = returns_own_receiver_type
        && receiver_stored_as_expected
        && returns_receiver(&library.code, slot_of.first().copied());
    // A class `this` stored erased stays an `Object` on the stack: its use casts it to the type it
    // needs (`= apply { }` returning the class itself, a supertype, or nothing for `Any`).
    // Derived from kotlinc output (`fun f() = apply { }` in a class: `checkcast A` at the return).
    let receiver_erased_this = slot_of
        .first()
        .and_then(|slot| source_of.get(slot))
        .is_some_and(|stored| stored == ERASED_THIS);
    let receiver_cast: Option<String> = match expected.as_deref() {
        Some(expected)
            if result == OBJECT
                && expected.starts_with('L')
                && expected != OBJECT
                && function
                    .receiver
                    .as_ref()
                    .is_some_and(|ty| matches!(ty, Type::Param { .. }))
                && !(returns_own_receiver_type && receiver_stored_as_expected)
                && !code.in_reference
                && !erased_argument
                && returns_receiver(&library.code, slot_of.first().copied()) =>
        {
            Some(expected.to_owned())
        }
        _ => None,
    };
    // A lambda that returns the function's result (`run`'s `block: T.() -> R`) gives the value, which has the
    // call's type already.
    // A body that also returns another value (`getOrPut` returns the map's value or the lambda's)
    // merges an erased value, which kotlinc casts (derived from kotlinc output: `Node.at`). So does a
    // body that returns an erased call's value on another path (`getOrElse` returns `get(index)`).
    let merges_values = library.code.insns.iter().any(|insn| {
        matches!(insn, Insn::Jump(opcode, _) if matches!(*opcode, op::IFNULL | op::IFNONNULL))
    }) || erased_call_returned(&library.code.insns);
    let lambda_returns_result = !merges_values
        && function.params.iter().any(|param| {
            crate::lambda::is_function_type(&param.ty)
                && crate::lambda::function_types(&param.ty)
                    .is_ok_and(|(_, ret)| ret == function.return_type)
        });
    // A generic result of the body (`first` returns `T`) is cast to the call's class, which is the erasure of the
    // call's type, as kotlinc casts it.
    let generic_result = receiver_cast.is_none()
        && result == OBJECT
        && expected
            .as_deref()
            .is_some_and(|expected| expected.starts_with('L') && expected != OBJECT)
        && !code.in_reference
        && !lambda_returns_result
        && !own_receiver_return
        && !erased_argument;
    // Given to an erased parameter (`to(A, B)`), the value stays an `Object`: no cast, but the
    // call's line is written again after the expansion all the same (kotlinc resets its last line).
    // An erased array result (`toTypedArray`'s `Object[]`) is cast to the call's array type.
    let array_result = receiver_cast.is_none()
        && result == "[Ljava/lang/Object;"
        && expected
            .as_deref()
            .is_some_and(|expected| expected.starts_with("[L") && expected != result)
        && !code.in_reference
        && !object_spread;
    let result_cast: Option<String> = expected
        .as_deref()
        .filter(|_| (generic_result && !erased_result) || array_result)
        .map(str::to_owned);
    let erased_line = generic_result && erased_result && !erased_println;
    let mut value_dropped = false;
    // A discarded call's value that is dropped by its expansion (`discarded_result`): nothing is left to cast.
    let mut discarded_generic = false;
    // The receiver the body returns as a discarded `Unit` expansion's value: its load is written, then
    // becomes a `nop` after the expansion (`discarded_unit_receiver`).
    let mut discarded_receiver_load = false;
    let mut boxed_result_slot: Option<u32> = None;
    let mut line_after_reload = false;
    // The line the expansion's return wrote on its call's line, kept as the store's mark (see `line_reset_at`).
    let mut value_line_marked = false;
    let mut pending_nop = false;
    // Whether the `nop` that a lambda's call value ends the expansion with was written, which an
    // `@InlineOnly` expansion's return does not drop.
    let mut value_nop = false;
    // A call on a receiver of an earlier line starts its body with the call's line again, even when
    // the statement already has it (`}).toRegex()` after a `replace(..)` over lines 7-14: kotlinc
    // writes `14: 9` and `14: 10`, at the body's `new`).
    if library.inline_only
        && !code.in_reference
        && const_receiver.as_ref().is_some_and(|expr| {
            matches!(expr, Expr::Call { .. }) && expr.line() != 0 && expr.line() < call_line
        })
    {
        code.line_again(call_line);
    }
    let mut index = if in_place {
        in_place_prefix_len(insns)
    } else {
        0
    };
    while index < insns.len() {
        // kotlinc drops the `InlineMarker.finallyStart(1)` and `finallyEnd(1)` calls of a body's
        // `finally` when it splices the body (they only mark the copies of the `finally` block).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genInlineCall
        if is_finally_marker(insns, index) {
            index += 2;
            continue;
        }
        let insn = &insns[index];
        // Past a lambda's `invoke`, the body's lines up to the next lambda are mapped.
        if mapped_lines
            && let Insn::Label(label) = insn
            && let Some(phase) = phase_labels.iter().position(|first| *first == Some(*label))
        {
            let start = *code
                .smap_start
                .get_or_insert_with(|| facades.ranges(code.file).len());
            let more = line_runs(
                facades,
                code.file,
                source_call,
                &library,
                lambda_invokes.get(phase + 1).copied(),
                &virt_of_line,
                start,
            )?;
            virt_of_line.extend(more.virt_of_line);
        }
        if !matches!(insn, Insn::Label(_) | Insn::Var(op::ASTORE, _)) {
            primitive_result = None;
        }
        let after_inline = std::mem::take(&mut after_lambda);
        if dead_after_lambda {
            if !matches!(insn, Insn::Label(_)) {
                index += 1;
                continue;
            }
            // The end label of a `try` whose body is dead keeps the code dead, and so does the `goto` after it: kotlinc
            // writes neither (derived from kotlinc output, `runCatching<Nothing>`: the library's `goto` past its handler).
            let try_end_goto = matches!(insn, Insn::Label(label)
                    if library.code.handlers.iter().any(|handler| handler.end == *label))
                && matches!(
                    insns[index + 1..]
                        .iter()
                        .find(|next| !matches!(next, Insn::Label(_))),
                    Some(Insn::Jump(op::GOTO, _))
                );
            if !try_end_goto {
                dead_after_lambda = false;
            }
        }
        if let Insn::Label(label) = insn {
            // The lambda's own end `nop` is written before the library's label that follows it, so the
            // locals of the library end after it.
            if std::mem::take(&mut pending_nop) && !code.in_reference {
                // The line of the next instruction: the last line that a label before it starts.
                let mut next_line = current;
                for insn in &insns[index..] {
                    match insn {
                        Insn::Label(next) => {
                            if let Some(line) = lines.get(next) {
                                next_line = Some(*line);
                            }
                        }
                        _ => break,
                    }
                }
                if let Some(virt) = next_line.and_then(|line| virt_of_line.get(&line)) {
                    code.raw_line(*virt);
                    last_virt = Some(*virt);
                }
                code.op(op::NOP);
            }
            // An `@InlineOnly` body's line entries are all the call's line (kotlinc's
            // `SourceMapper` maps them to the call site); one after a lambda's body is written
            // again, as the lambda's lines are between them (`return this` of `apply`).
            if inline_only_lines.contains(label)
                && std::mem::take(&mut lambda_since_line)
                && !code.stored_unit_pushed
            {
                code.line_again(call_line);
            }
            if let Some(line) = lines.get(label) {
                current = Some(*line);
                // Each line entry of the library is kept, as kotlinc keeps them, even when its line
                // repeats the last one.
                if let Some(virt) = virt_of_line.get(line)
                    && !code.in_reference
                    && last_virt == Some(*virt)
                {
                    code.raw_line(*virt);
                }
            }
            let mut next = 0;
            while next < locals.len() {
                if locals[next].end == *label {
                    let local = locals.remove(next);
                    if !aliased.contains(&(local.index as u32)) {
                        let closed = inlined_local(
                            local,
                            labels[local.start],
                            labels[*label],
                            &new_slot,
                            code.frames.len() + 1,
                        );
                        code.close_library_local(closed.index, closed.start);
                        body_closed.push(closed);
                    }
                } else {
                    next += 1;
                }
            }
            // A local is in scope from its start label: a `finally` copied inside its scope splits it.
            for local in &locals {
                if local.start == *label && !aliased.contains(&(local.index as u32)) {
                    code.open_library_local(inlined_local(
                        local,
                        labels[*label],
                        end,
                        &new_slot,
                        code.frames.len() + 1,
                    ));
                }
            }
            code.mark(labels[*label]);
            index += 1;
            continue;
        }
        if let Insn::Var(opcode, _) = insn
            && *opcode == op::ALOAD
            && let (
                Some(Insn::Ldc(Constant::String(_))),
                Some(Insn::Method(op::INVOKESTATIC, owner, name, _, _)),
            ) = (insns.get(index + 1), insns.get(index + 2))
            && owner == INTRINSICS
            && name == "checkNotNullParameter"
        {
            index += 3;
            continue;
        }
        if let Insn::Var(opcode, slot) = insn
            && *opcode == op::ALOAD
            && let Some(lambda) = lambda_slots.get(&(*slot as u32)).cloned()
            && !calls_function
        {
            // A body that never calls a lambda parameter passes it on as the function object it stands
            // for: a constructor of an anonymous class takes the selector of `sortedByDescending`.
            let descriptor = lambda::lambda(code, facades, &lambda)?;
            debug_assert!(descriptor.starts_with('L'));
            index += 1;
            continue;
        }
        if let Insn::Var(opcode, slot) = insn
            && *opcode == op::ALOAD
            && let Some(lambda) = lambda_slots.get(&(*slot as u32))
        {
            if pending.is_some() {
                return Err(format!(
                    "{}: two lambda parameters are loaded at once",
                    function.name
                ));
            }
            pending = Some(Rc::clone(lambda));
            index += 1;
            continue;
        }
        // A primitive `Int` argument of an inlined lambda is boxed by the library's copy as the lambda's
        // argument: `mapIndexed`'s index is `iload; valueOf` before the element's `aload`, and an `IntArray`'s
        // element is `valueOf` before the index's `iload`. kotlinc passes the `int` as it is: the box is left
        // out, and the parameter store takes the primitive raw (derived from kotlinc output, probes `p1`, `p2`).
        if let Insn::Method(op::INVOKESTATIC, owner, name, descriptor, _) = insn
            && owner == "java/lang/Integer"
            && name == "valueOf"
            && descriptor == "(I)Ljava/lang/Integer;"
            && let Some(lambda) = pending.as_ref()
            && lambda.receiver.is_none()
            && boxed_lambda_argument(insns, index, lambda)
        {
            index += 1;
            continue;
        }
        if let Insn::Method(opcode, owner, name, _, _) = insn
            && *opcode == op::INVOKEINTERFACE
            && name == "invoke"
            && owner.starts_with("kotlin/jvm/functions/Function")
            && let Some(lambda) = pending.take()
        {
            let mut below = stack_under_call(insns, index)?;
            // kotlinc spills the whole stack under an inlined lambda, the caller's values too
            // (`d(x, m.let { it })` stores `x` while the lambda runs), as `FixStackMethodTransformer`
            // saves the stack at inline lambda markers.
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/FixStackMethodTransformer.kt:transform
            let arguments = if lambda.receiver.is_some() {
                1
            } else {
                lambda.parameters.len()
            };
            if !code.in_reference
                && let Some(stack) = caller_stack(code)
                && stack.len() >= arguments
                && stack.len() - arguments > below.len()
                && stack[stack.len() - arguments - below.len()..stack.len() - arguments]
                    == below[..]
            {
                below = stack[..stack.len() - arguments].to_vec();
            }
            let source = match insns.get(index.wrapping_sub(1)) {
                Some(Insn::Var(op::ALOAD, slot)) => source_of.get(&(*slot as u32)).cloned(),
                _ => None,
            };
            // The receiver (or single parameter of `let`) is read in place from the library's
            // parameter slot when the library does not read it again after `invoke`.
            // A primitive parameter (`Long` of `Long?.let`) is not read in place: the library's slot holds
            // the boxed value, which is unboxed into the parameter's own slot (kotlinc's `checkcast Number;
            // longValue; lstore`).
            let primitive_parameter = lambda::function_types(&lambda.ty)
                .ok()
                .and_then(|(params, _)| params.first().cloned())
                .and_then(|ty| code::descriptor(&ty).ok())
                .is_some_and(|d| !d.starts_with(['L', '[']));
            // An `invoke` inside a `try` of the body (`T.runCatching`) gets its value copied to the
            // lambda's own slot, not read in place (derived from kotlinc output).
            let label_at = |label: usize| {
                insns
                    .iter()
                    .position(|insn| matches!(insn, Insn::Label(l) if *l == label))
            };
            let in_try = library.code.handlers.iter().any(|handler| {
                matches!((label_at(handler.start), label_at(handler.end)),
                    (Some(start), Some(end)) if start < index && index < end)
            });
            // A destructured parameter (`(k, _) ->`) is copied to its own local, which its components read.
            let destructured = lambda
                .parameters
                .first()
                .and_then(|id| code.names.get(id))
                .is_some_and(|name| name == "<destruct>");
            // A lambda whose body reads a captured value hoists it into a local (`captured_fields`), and
            // kotlinc then copies the receiver into the lambda's own local after the hoists instead of
            // reading the receiver's slot (derived from kotlinc output: `with(storage) { target.execute { } }`
            // in an anonymous object is `aload_2; astore 4` after the hoist of `$target`).
            let hoists_captured = !code.in_reference
                && code.this_class.is_some()
                && lambda.captures.iter().any(|capture| match capture {
                    kt_front::fir::Capture::Local { id, .. } => {
                        code.captured_fields.contains_key(id)
                    }
                    kt_front::fir::Capture::Receiver { key, .. } => {
                        code.receiver_fields.contains_key(key)
                    }
                    _ => false,
                });
            // A lambda with a receiver (`run { }`) that hoists a captured local of a local class's member: kotlinc
            // copies the receiver before the hoist, and rmt copies it after the cast (the same order differs in an
            // anonymous object, probe `p9`). Refused for a local class (row 15u37d3d).
            if hoists_captured
                && lambda.receiver.is_some()
                && facades.is_declared_local(&code.owner)
            {
                return Err(format!(
                    "{}: an inline lambda with a receiver that reads a local captured by a local class is not lowered yet (row 15u37d3d)",
                    code.owner
                ));
            }
            let alias = match insns.get(index.wrapping_sub(1)) {
                Some(Insn::Var(op::ALOAD, slot))
                    if (lambda.receiver.is_some() || lambda.parameters.len() == 1)
                        && !destructured
                        && !in_try
                        && !hoists_captured
                        // A primitive receiver stored unboxed (`x.let { }` on an `Int`) is the
                        // lambda's parameter as it is.
                        && (!primitive_parameter
                            || source.as_deref().is_some_and(|s| !s.starts_with(['L', '['])))
                        && source.is_some()
                        // Only a parameter of the body is read in place; a local of it (`mapTo`'s
                        // `item`, already of the parameter's class) is copied to the lambda's
                        // parameter (derived from kotlinc output: `m.map { e -> e.key }`).
                        && (*slot as u32) < next_parameter
                        && !insns[index + 1..]
                            .iter()
                            .any(|insn| matches!(insn, Insn::Var(op::ALOAD, s) if s == slot)) =>
                {
                    let slot = new_slot(*slot as u32);
                    let dropped = code.drop_last_load(slot).then_some(slot);
                    if dropped.is_some()
                        && let Some(Insn::Var(op::ALOAD, library_slot)) = insns.get(index - 1)
                    {
                        aliased.insert(*library_slot as u32);
                    }
                    dropped
                }
                _ => None,
            };
            let diverges = lambda_diverges(&lambda);
            let same_line_lambda = lambda_first_line(&lambda) == call_line;
            // The lambda's frame starts after the body's locals seen so far, which kotlinc's
            // `LocalVariablesSorter` numbers as it meets them; a local of the body met only after
            // the lambda takes a slot of its frame again (`require`'s `message`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
            // A library `Object` slot that holds an unboxed `Long` or `Double` (`v.let { }` on a `Long`)
            // takes two slots.
            let stored_wide =
                |slot: u32| matches!(source_of.get(&slot).map(String::as_str), Some("J" | "D"));
            let seen_end = insns[..index]
                .iter()
                .filter_map(|insn| match insn {
                    Insn::Var(opcode, slot) => Some((*opcode, *slot as u32)),
                    Insn::Iinc(slot, _) => Some((op::ILOAD, *slot as u32)),
                    _ => None,
                })
                .filter(|(_, slot)| !lambda_slots.contains_key(slot))
                .map(|(opcode, slot)| {
                    let wide = matches!(opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE)
                        || stored_wide(slot);
                    new_slot(slot) + if wide { 2 } else { 1 }
                })
                .chain(
                    (0..next_parameter)
                        .filter(|slot| !lambda_slots.contains_key(slot))
                        .map(|slot| new_slot(slot) + if stored_wide(slot) { 2 } else { 1 }),
                )
                .chain(std::iter::once(bound_end))
                .filter(|end| *end > base16)
                .max()
                .unwrap_or(base16);
            let reserved_next = code.next_slot();
            // An inline-only body's later lambda starts after the previous lambda's frame, which the body's
            // locals do not show (the previous marker and parameters; `minOf` over `Double`, `s15u13b`).
            let seen_end = match lambda_frame.get() {
                Some((_, _, _, prev_next)) if library.inline_only => seen_end.max(prev_next),
                _ => seen_end,
            };
            let frame_start = if !code.in_reference && seen_end < reserved_next {
                Some(seen_end)
            } else {
                None
            };
            if let Some(start) = frame_start {
                code.set_next_slot(start);
            }
            code.lambda_discarded = call_discarded;
            code.lambda_also = function.flags.inline && function.name == "also";
            let lambda_insns_start = code.insn_count();
            let lambda_frame_start = frame_start.unwrap_or(reserved_next);
            let marker_key = if marker_end > 0 {
                new_slot_base(marker_end) + captured_width
            } else {
                0
            };
            let parameter_widths: Vec<u16> = lambda::function_types(&lambda.ty)
                .ok()
                .map(|(params, _)| {
                    params
                        .iter()
                        .map(|ty| match code::descriptor(ty).as_deref() {
                            Ok("J" | "D") => 2,
                            _ => 1,
                        })
                        .collect()
                })
                .unwrap_or_default();
            // A later lambda of the body is keyed after the earlier one's parameters, so its
            // parameters take the slots that the sorter gave those keys in the earlier lambda's
            // frame (`groupBy(k, v)`: `v`'s parameter is in the slot of `k`'s marker).
            let mut lambda_key = lambda_frame_start.max(marker_key);
            let mut reused: Vec<Option<u16>> = Vec::new();
            // Derived from kotlinc output (`Result.fold`, probe p2 of row 15u44b: both `it` at slot 2, both markers
            // at 3): a lambda after a jump is in another branch of the body, so its parameters are keyed from the
            // body's own locals, not past the earlier lambda's marker.
            let other_branch = last_lambda_index.get().is_some_and(|prev| {
                insns[prev..index]
                    .iter()
                    .any(|insn| matches!(insn, Insn::Jump(op::GOTO, _)))
            });
            let key_floor = if other_branch {
                next_parameter
            } else {
                next_parameter.max(orig_end.get())
            };
            if let (Some((start1, width1, key1, _)), Some(store_end)) =
                (lambda_frame.get(), lambda_store_end.get())
                && frame_start.is_none()
                && !library.inline_only
            {
                let identity_end = insns[..index]
                    .iter()
                    .filter_map(|insn| match insn {
                        Insn::Var(opcode, slot) => Some((*opcode, *slot as u32)),
                        Insn::Iinc(slot, _) => Some((op::ILOAD, *slot as u32)),
                        _ => None,
                    })
                    .filter(|(_, slot)| !lambda_slots.contains_key(slot))
                    .map(|(opcode, slot)| {
                        let wide =
                            matches!(opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE);
                        new_slot_base(slot) + if wide { 2 } else { 1 }
                    })
                    .max()
                    .unwrap_or(0);
                lambda_key = if other_branch {
                    identity_end.max(marker_key)
                } else {
                    identity_end.max(store_end).max(marker_key)
                };
                let mut key = lambda_key;
                for width in &parameter_widths {
                    reused.push(
                        (key >= key1 && key + width <= key1 + width1)
                            .then(|| start1 + (key - key1)),
                    );
                    key += width;
                }
                if reused.iter().all(Option::is_none) {
                    reused.clear();
                }
            }
            // The body's line where it calls the lambda is written before the lambda's marker, when
            // nothing of the body was written on it (`getOrPut`'s `defaultValue()`, whose `aload`
            // of the lambda is all its line has before the `invoke`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
            if let Some(line) = current
                && !code.in_reference
                && let Some(virt) = virt_of_line.get(&line)
                && last_virt != Some(*virt)
            {
                let label = code.here();
                code.line_at(label, *virt);
                last_virt = Some(*virt);
            }
            // An inline-only body's later lambda takes the slots its parameters' keys have in the registry.
            if library.inline_only {
                let orig_m = body_end_index(&insns[..index], key_floor);
                let mut offset = 0u32;
                let hits: Vec<Option<u16>> = parameter_widths
                    .iter()
                    .map(|width| {
                        let hit = lambda_keys
                            .borrow()
                            .get(&(orig_m + offset, *width == 2))
                            .copied();
                        offset += u32::from(*width);
                        hit
                    })
                    .collect();
                if hits.iter().any(Option::is_some) {
                    reused = hits;
                } else if other_branch
                    && lambda_keys.borrow().contains_key(&(orig_m, true))
                    && let Some(store_end) = lambda_store_end.get()
                {
                    // A lambda after a jump whose earlier lambda took a wide (`Long`) parameter does not reuse its
                    // slots: its parameters are keyed past the earlier frame's marker, as kotlinc numbers them
                    // (`Result.fold` of a `Long`, fixture `longfold15u44b2baa`: `lstore_2; istore 4` then `astore 5`).
                    // Derived from kotlinc output (the pinned sources are not fetched here).
                    lambda_key = lambda_key.max(store_end + 1);
                    code.set_next_slot(code.next_slot().max(lambda_key));
                }
            }
            let param_slots: Vec<u16> = {
                let mut offset = 0u16;
                parameter_widths
                    .iter()
                    .enumerate()
                    .map(|(j, width)| {
                        let slot = reused
                            .get(j)
                            .copied()
                            .flatten()
                            .unwrap_or(lambda_key + offset);
                        offset += width;
                        slot
                    })
                    .collect()
            };
            // A lambda after a jump that reuses the earlier lambda's parameter slots keeps its marker after them:
            // the slots it reuses are the earlier frame's, and the marker is the next free slot past them (`fold`'s
            // `onFailure` marker is slot 3 as in kotlinc, not the freed slot 2).
            if other_branch && reused.iter().any(Option::is_some) {
                let reused_end = reused
                    .iter()
                    .zip(&parameter_widths)
                    .filter_map(|(slot, width)| slot.map(|slot| slot + width))
                    .max()
                    .unwrap_or(0);
                code.set_next_slot(code.next_slot().max(reused_end));
            }
            // `counts.keys.map { it.raw }`: the `it` of `map` over a `Map.keys` receiver is a platform element, so a value
            // class `it` is checked before its property is read (`box-impl; checkNotNull`), as in the selector copies.
            // Derived from kotlinc output, probe `target/probe-15u39e10a2b2a` (fixture `vcmap15u39e10a2b2a`).
            code.platform_selector = platform_keys_receiver(receiver) || platform_argument;
            code.platform_entry_selector = platform_entries_receiver(receiver);
            let consumed_lambda = inline_lambda(
                code,
                facades,
                &lambda,
                // The marker takes the JVM name (`@JvmName("replaceFirstCharWithChar")`), as kotlinc does.
                function.jvm_name.as_deref().unwrap_or(&function.name),
                &below,
                &insns[index + 1..],
                LambdaHints {
                    source: source.as_deref(),
                    param_sources: (0..arguments)
                        .map(
                            |offset| match insns.get((index + offset).wrapping_sub(arguments)) {
                                Some(Insn::Var(op::ALOAD, slot)) => source_of
                                    .get(&(*slot as u32))
                                    .or_else(|| {
                                        // A parameter of a type parameter's type (a reified `T` of
                                        // `enumValues<T>()`) is cast all the same.
                                        let typed = lambda::function_types(&lambda.ty)
                                            .ok()
                                            .and_then(|(params, _)| params.get(offset).cloned())
                                            .is_some_and(|ty| !matches!(ty, Type::Param { .. }));
                                        typed.then(|| element_of.get(&(*slot as u32))).flatten()
                                    })
                                    .cloned(),
                                _ => None,
                            },
                        )
                        .collect(),
                    // A body that merges the lambda's value with another (`getOrElse`) takes it boxed.
                    expected: expected.as_deref().filter(|_| !merges_values),
                    alias,
                    box_in_scope: false,
                    // A lambda whose library function type returns a type parameter (`minOf`'s `(T) -> R`) is
                    // read as an erased `Object`, so its primitive value is boxed (`minOf { it.p + 1 }`).
                    declared_result: declared_lambda_result(function),
                    erased_return: function.params.iter().any(|param| {
                        crate::lambda::is_function_type(&param.ty)
                            && crate::lambda::function_types(&param.ty)
                                .is_ok_and(|(_, ret)| matches!(ret, Type::Param { .. }))
                    }),
                    // The result is stored in a local that the body reads before the `invoke` (an accumulator of a
                    // loop, `reduce`'s `accumulator`), and the call has no erased parameter of its own (`fold`'s
                    // `initial`): the lambda's primitive result is boxed for that `Object` local.
                    accumulator: (!function.params.iter().any(|param| {
                        !crate::lambda::is_function_type(&param.ty)
                            && matches!(param.ty, Type::Param { .. })
                    }) || lambda_returns_primitive_value_class(&lambda))
                        && matches!(
                            insns.get(index + 1),
                            Some(Insn::Var(op::ASTORE, slot))
                                if insns[..index]
                                    .iter()
                                    .any(|insn| matches!(insn, Insn::Var(op::ALOAD, read) if read == slot))
                        ),
                    call_line: Some(call_line),
                    invoke_line: last_virt,
                    extension: function.receiver.is_some(),
                    erased_join: fold_function_value,
                    fake_line: (library.inline_only && same_line_lambda)
                        .then(|| fake_line(facades, code.file, call_line)),
                    body_same_line: same_line_lambda,
                    inline_only: library.inline_only,
                    // The library runs nothing before the `invoke` but loads (`run`, not the `nop`
                    // and `Result.Companion` of `runCatching`'s `try`, nor `require`'s test).
                    body_start: !insns[..index].iter().any(|insn| {
                        matches!(
                            insn,
                            Insn::Op(op::NOP)
                                | Insn::Field(..)
                                | Insn::Jump(..)
                                | Insn::TableSwitch { .. }
                                | Insn::LookupSwitch { .. }
                        )
                    }),
                    reused,
                },
            )?;
            let consumed = consumed_lambda;
            lambda_store_end.set(Some(lambda_key + parameter_widths.iter().sum::<u16>()));
            last_lambda_index.set(Some(index));
            if library.inline_only {
                let body_end = body_end_index(&insns[..index], key_floor);
                let mut offset = 0u32;
                let mut keys = lambda_keys.borrow_mut();
                for (j, width) in parameter_widths.iter().enumerate() {
                    keys.insert((body_end + offset, *width == 2), param_slots[j]);
                    offset += u32::from(*width);
                }
                // The marker is the fake local after the parameters (`valueParamShift`): a later local of that index
                // shares its slot (`minOf`'s loop value after the first `it`'s marker, `minofint15g6hs`).
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
                let marker = code.insns()[lambda_insns_start..]
                    .windows(2)
                    .find_map(|pair| match pair {
                        [Insn::Op(op::ICONST_0), Insn::Var(op::ISTORE, slot)] => Some(*slot as u16),
                        _ => None,
                    });
                if let Some(slot) = marker {
                    keys.insert((body_end + offset, false), slot);
                }
                orig_end.set(body_end + offset);
            }
            let lambda_frame_end = code.insns()[lambda_insns_start..]
                .iter()
                .filter_map(|insn| match insn {
                    // Saturated: a slot past 65535 latches `Code::slot_overflow`, and the method is refused.
                    Insn::Var(opcode, slot) => Some((*slot as u16).saturating_add(
                        if matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE) {
                            2
                        } else {
                            1
                        },
                    )),
                    Insn::Iinc(slot, _) => Some((*slot as u16).saturating_add(1)),
                    _ => None,
                })
                .filter(|end| *end > lambda_frame_start)
                .max();
            {
                let mut offset = lambda_key;
                let mut kinds = Vec::new();
                for width in &parameter_widths {
                    kinds.push((offset, *width == 2));
                    offset += width;
                }
                *lambda_kinds.borrow_mut() = kinds;
            }
            if let Some(end) = lambda_frame_end {
                let key = lambda_frame_start.max(marker_key);
                lambda_frame.set(Some((
                    lambda_frame_start,
                    end - lambda_frame_start,
                    key,
                    end,
                )));
            }
            // A discarded `Unit` lambda returned by its `invoke` leaves no value, and the expansion does not
            // either (`let { m[k] = v }` as a statement).
            if std::mem::take(&mut code.lambda_discarded) && is_unit_result(&lambda) && consumed > 0
            {
                value_dropped = true;
            }
            if frame_start.is_some() {
                code.set_next_slot(reserved_next);
            }
            // An `@InlineOnly` body's lambda parameters are in the frame of the expansion, which
            // keeps them with its own parameters (`it` of `takeIf` in a chain).
            if keep_parameter_slots && library.inline_only && alias.is_none() {
                parameters_end = parameters_end.max(code.lambda_parameters_end);
            }
            // A lambda that throws has no value, and the code after its `invoke` is dead, which kotlinc does not write.
            dead_after_lambda = diverges;
            // A lambda ending in a `Nothing` call is followed by `KotlinNothingValueException` (see `lambda_ends_with_nothing`).
            let after_nothing =
                lambda_ends_with_nothing(&lambda) || lambda_ends_with_throw(&lambda);
            last_virt = None;
            index += 1 + consumed;
            after_lambda = true;
            // After a `Nothing` call's `KotlinNothingValueException` the call's line is written again at the next label
            // (derived from kotlinc output, `runCatching<Nothing>`: `line 4` at the handler).
            lambda_since_line = !diverges || after_nothing;
            // A value that the lambda boxed (`Boolean.valueOf` as the erasure of `groupBy`'s `K`) is on
            // the stack as an object: it is stored as the box, and `remove_boxed_locals` unboxes it when
            // every load does (`Insn::Method` `valueOf` at the lambda's end, derived from kotlinc output).
            let boxed_tail = code
                .insns()
                .iter()
                .rev()
                .find(|insn| !matches!(insn, Insn::Label(_)))
                .is_some_and(|insn| {
                    matches!(insn,
                    Insn::Method(op::INVOKESTATIC, _, name, descriptor, _)
                        if name == "valueOf" && descriptor.starts_with('(') && descriptor.len() > 3
                            && descriptor[2..].starts_with(')'))
                });
            primitive_result = (!diverges && !boxed_tail)
                .then(|| crate::code::descriptor(&lambda.return_type).ok())
                .flatten()
                .filter(|d| primitive_var_opcode(d, false).is_some())
                // A value class over a primitive is stored as its box (`box-impl; astore`, `fold`'s accumulator).
                .filter(|_| !code::is_primitive_value_class(&lambda.return_type));
            // The line after the lambda is at its end label, before the body goes on (`require`'s
            // `message` store), when the body has a line entry after it.
            // So is a line before a test of the lambda's value (`takeIf`'s `ifeq`), which kotlinc's
            // `MethodInliner` writes after each inlined lambda.
            let tested = matches!(
                insns[index..].iter().find(|insn| !matches!(insn, Insn::Label(_))),
                Some(Insn::Jump(opcode, _)) if (op::IFEQ..=op::IF_ACMPNE).contains(opcode)
                    || *opcode == op::IFNULL
                    || *opcode == op::IFNONNULL
            );
            if lambda_since_line
                && library.inline_only
                && !code.stored_unit_pushed
                && (tested
                    || insns[index..].iter().any(|insn| {
                        matches!(insn, Insn::Label(label) if inline_only_lines.contains(label))
                    }))
            {
                if after_nothing {
                    code.line_unvisited_kept(call_line);
                } else {
                    code.line_again(call_line);
                }
                lambda_since_line = false;
                line_after_lambda_written = true;
            }
            if std::mem::take(&mut code.unit_nop_pending) {
                pending_nop = true;
            }
            continue;
        }
        if let Some(line) = current
            && !code.in_reference
            && let Some(virt) = virt_of_line.get(&line)
            && last_virt != Some(*virt)
        {
            // A virtual line of the library is not mapped again by an enclosing expansion's line map.
            let label = code.here();
            code.line_at(label, *virt);
            last_virt = Some(*virt);
        }
        // The cleanup keeps it only where its line has no other instruction.
        if std::mem::take(&mut pending_nop) {
            code.optional_nop();
        }
        match insn {
            Insn::Op(opcode) if (op::IRETURN..=op::RETURN).contains(opcode) => {
                if index == last_real {
                    // A value read from a local of the body (`fold`'s accumulator) is erased: the
                    // call's use casts it, as kotlinc's cast elimination keeps that cast.
                    code.expansion_erased_value = *opcode == op::ARETURN
                        && matches!(
                            insns[..index].iter().rev().find(|insn| !matches!(insn, Insn::Label(_))),
                            Some(Insn::Var(op::ALOAD, slot)) if erased_slots.contains(&(*slot as u32))
                                || source_of.get(&(*slot as u32)).is_some_and(|stored| stored == ERASED_THIS)
                        );
                    // A value returned after a call that yields a value ends with a `nop`; a `Unit`
                    // lambda's expansion does not.
                    // An `@InlineOnly` body with a jump ends with the `nop` of `inline_value` instead.
                    // A primitive `return` of an `@InlineOnly` body with jumps, after a lambda's value (`getOrElse`
                    // with a `Long` lambda), has the same `nop` (derived from kotlinc output, probe `Qk`).
                    let primitive_lambda_return = *opcode != op::ARETURN
                        && library.inline_only
                        && has_jumps
                        && !lambda_slots.is_empty()
                        && lambda_invoke_before_return(&insns[..index]);
                    if (*opcode == op::ARETURN && !unit_expansion)
                        || *opcode == op::RETURN
                        || primitive_lambda_return
                    {
                        if code.in_reference {
                        } else if !library.inline_only
                            && result_cast.is_none()
                            && (remaining_call
                                || (lambda_slots.is_empty() && !unit_expansion && !value_call))
                        {
                            // The body's `return` is a `nop` (`processReturns`), which the cleanup
                            // keeps only when a line starts at it, or a local starts after it (row 15u14a10c:
                            // `println(xs.filterIsInstance<String>())`, the value's `astore` after the `nop`; probe `fi`).
                            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
                            code.optional_nop();
                        } else if (value_call
                            || (library.inline_only
                                && function.flags.body_class.is_none()
                                && !lambda_slots.is_empty()
                                && !unit_expansion
                                && !dead_after_lambda))
                            && !(library.inline_only && has_jumps)
                        {
                            // A lambda whose `return` marked its line has its `nop` already, unless
                            // that `nop` ends an inlined call that is the body's value, outside a branch
                            // (`?.let { x.inlineCall() }` has none): kotlinc keeps the lambda's own
                            // `nop` after it, on a line of its own.
                            // Derived from kotlinc output: `letrc15g6gm`, `inl15r25`.
                            let marked =
                                library.inline_only && std::mem::take(&mut code.lambda_value_nop);
                            let ends_in_nop = matches!(
                                code.insns()
                                    .iter()
                                    .rev()
                                    .find(|insn| !matches!(insn, Insn::Label(_))),
                                Some(Insn::Op(op::NOP | code::OPTIONAL_NOP))
                            );
                            if !(marked && !(ends_in_nop && !code.inside_open_branch())) {
                                // A body with a line of its own at its `return` keeps it on the
                                // `nop` (`getOrPut`'s `line 461`, derived from kotlinc output).
                                if library.inline_only || last_virt.is_none() {
                                    raw_line(code, call_line);
                                    if library.inline_only {
                                        code.keep_inline_end_line();
                                    }
                                }
                                // The value is cast after a branch that merged a `null` (an inline call with jumps
                                // whose else path is `null`, as `pick` returns). Its return gets a second `nop` on the
                                // call's line, with the lambda's scope ending after the first one (derived from kotlinc
                                // output: `runinl15s1i`, `b` and `v3`).
                                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
                                let cast_before = code.cast_of_null_merge();
                                let nop_idx = code.insn_count();
                                // A library body's `return` nop is optional (cleaned up as kotlinc's
                                // `RedundantNopsCleanupMethodTransformer` does, derived from kotlinc output:
                                // `maxByOrNull { it.area() }`, fixture `maxdouble15u44c1`, has `goto` straight to the cast).
                                // A `let` that is the argument of `println` has no `nop` before its result's store
                                // (derived from kotlinc output: fixture `letalso15u46bcaa`, `a` and `d`).
                                if library.inline_only && !println_inline {
                                    code.op(op::NOP);
                                } else if !library.inline_only {
                                    code.optional_nop();
                                }
                                if library.inline_only {
                                    if !println_inline {
                                        code.trailing_inline_only_nop = Some(nop_idx);
                                    }
                                    if cast_before {
                                        // The lambda's scope ends after its `return` `nop` (its `$i$a$` entry
                                        // covers it), so the labels that closed it move past it.
                                        let after = code.here();
                                        code.extend_scope_ends_to(nop_idx, after);
                                        // The cast of the value has no line of its own (the line written before it is
                                        // dropped), as kotlinc's `checkcast` of `run { p.pick(bindings) }` has none.
                                        code.drop_lines_before_last_cast();
                                        raw_line(code, call_line);
                                        code.optional_nop();
                                    }
                                }
                            }
                            value_nop = true;
                        } else if library.inline_only
                            && !lambda_slots.is_empty()
                            && calls_function
                            && !unit_expansion
                            && !dead_after_lambda
                            && (!has_jumps
                                || !(merges_values
                                    && (result_cast.is_some()
                                        || (result == OBJECT
                                            && expected.as_ref().is_some_and(|e| e.len() == 1))))
                                    && lambda_invoke_before_return(&insns[..index]))
                        {
                            // The line after the lambda (`MethodInliner`'s end label) and the
                            // `nop` of the body's `return`, which the cleanup keeps only when the
                            // next instruction has a line of its own.
                            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
                            raw_line(code, call_line);
                            if has_jumps {
                                // The line is the lambda's end, before the body's own labels at its
                                // `return`; the `return` is `nop; goto end` (`processReturns`), so a jump
                                // to it goes past the `nop` (`RedundantGotoMethodTransformer`).
                                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
                                code.move_line_before_labels();
                            }
                            code.expansion_end_nop = Some(code.insn_count());
                            code.optional_nop();
                            if has_jumps {
                                code.insn(Insn::Jump(op::GOTO, end));
                            }
                            value_nop = true;
                        } else if library.inline_only
                            && has_jumps
                            && initializer_expansion
                            && merges_values
                            && result == OBJECT
                            && expected
                                .as_ref()
                                .is_some_and(|e| e.len() == 1 || e.starts_with('L'))
                            && !lambda_slots.is_empty()
                            && calls_function
                            && !unit_expansion
                            && !dead_after_lambda
                            && lambda_invoke_before_return(&insns[..index])
                        {
                            // A variable's initializer whose merged value is cast or unboxed (`val c = xs.getOrElse(3) { 7 }`,
                            // `val s = ..getOrElse(4) { "z" }`) keeps the `nop` of the lambda's `return`, marked with the
                            // call's line before the cast; the other branch's `goto` lands after it (derived from kotlinc
                            // output, probe `tests/pending/getorelse15u41k1b`: `line 4: 46`, `nop`, `checkcast`). The argument
                            // form (`println(xs.getOrElse(3) { 8 })`) has no `nop`.
                            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
                            code.optional_nop_before_labels_at(call_line);
                            value_nop = true;
                        } else if library.inline_only
                            && *opcode == op::ARETURN
                            && returned_expansion
                            && has_jumps
                            && merges_values
                            && result == OBJECT
                            && expected.as_ref().is_some_and(|e| e.starts_with('L'))
                            && lambda_slots.len() > 1
                            && calls_function
                            && !unit_expansion
                            && !dead_after_lambda
                            && lambda_invoke_before_return(&insns[..index])
                        {
                            // A `return` of a merged value (`Result.fold`'s `describe`): the last lambda's `return` keeps its
                            // `nop` before the join's label, marked with the call's line, and the other branch's `goto`
                            // lands after it (derived from kotlinc output, fixture `fold15u44b2b`: `78: nop`, `79: areturn`).
                            // Only with two lambdas (the sibling branches of `fold`): `getOrElse { this }` of one lambda has no `nop`
                            // (`Level.next`, sweep `b10`).
                            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
                            code.optional_nop_before_labels_at(call_line);
                            value_nop = true;
                        } else if library.inline_only
                            && (*opcode == op::IRETURN || *opcode == op::ARETURN)
                            && returned_expansion
                            && has_jumps
                            && merges_values
                            && result == OBJECT
                            && expected.as_ref().is_some_and(|e| e.len() == 1)
                            && lambda_slots.len() > 1
                            && calls_function
                            && !unit_expansion
                            && !dead_after_lambda
                            && lambda_invoke_before_return(&insns[..index])
                        {
                            // The same `nop` for a primitive value of a merged value (`Result.fold` of an `Int`, fixture
                            // `intfold15u44b2ba`: `iconst_m1; nop; ireturn`; the body's `areturn` of the erased `R`, the other lambda's `goto` lands after it).
                            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
                            code.optional_nop_before_labels_at(call_line);
                            value_nop = true;
                        } else if !library.inline_only
                            && *opcode == op::ARETURN
                            && !lambda_slots.is_empty()
                            && last_virt.is_some()
                        {
                            // The body's `return` is a `nop` (`processReturns`) on the body's own
                            // line, which the cleanup keeps when nothing else has that line
                            // (`getOrPut { "b" }`'s `line 461`, derived from kotlinc output).
                            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
                            code.optional_nop();
                        }
                    }
                    // An `@InlineOnly` value ends with a `nop` on the call's line, which a `return` of it drops.
                    // Only a body with a jump (`isEmpty`, which tests its length) ends with it.
                    let inline_value = (*opcode == op::ARETURN || *opcode == op::IRETURN)
                        && library.inline_only
                        && has_jumps
                        && lambda_slots.is_empty()
                        && !unit_expansion
                        && !code.in_reference
                        && receiver_cast.is_none()
                        && result_cast.is_none();
                    // In a condition, kotlinc writes the call's line again after the expansion
                    // and the `nop` goes (`markLineNumberAfterInlineIfNeeded(isInsideCondition)`).
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genInlineCall
                    // An argument moved in place has no line of its own after it.
                    // A `while` condition is not inside a `when`: neither the line nor the `nop`.
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
                    if inline_value && !in_place_argument && !in_loop_condition {
                        raw_line(code, call_line);
                        if !in_condition {
                            code.optional_nop();
                        }
                    }
                    // The return of the expansion is on the call's line; a reference has no lines.
                    if !code.in_reference
                        && !defer_call_line
                        && !inline_value
                        && !(value_nop && library.inline_only && !stored_expansion)
                        && receiver_cast.is_none()
                        && result_cast.is_none()
                        && !(merges_values
                            && !library.inline_only
                            && expected.as_ref().is_some_and(|e| e.len() == 1)
                            && result == OBJECT)
                        && !(*opcode == op::RETURN && (unit_expansion || void_with_lambda))
                        && !(*opcode == op::RETURN
                            && library.inline_only
                            && lambda_slots.is_empty())
                        && !(line_after_lambda_written && !stored_expansion)
                        && !(value_nop && stored_expansion && after_null_test)
                        && !code.stored_unit_pushed
                    {
                        // After spilled values, the line follows their reload.
                        // So has a body whose call's line is before its moved receiver
                        // (`code.call_line_marked`).
                        // A library `@InlineOnly` function of an array constructor's `init` writes no line at its return
                        // (`Array(3, ::abs)`, derived from kotlinc output, probe `e1`).
                        if in_place_argument
                            || no_return_line
                            || call_line_marked
                            || array_init_library
                        {
                        } else if code.lambda_erased_box {
                            // A lambda's erased value that the caller unboxes is written with no line before the
                            // unboxing (derived from kotlinc output: `xs.reduce { a, b -> a * b }` has its line
                            // after the caller's `checkcast`/`intValue`, fixture `reduce15u17`).
                        } else if stack_spills.is_empty() {
                            // A field initializer's receiver expansion ends on the outer call's line.
                            code.line_again(field_receiver_line.unwrap_or(call_line));
                            value_line_marked = true;
                        } else {
                            line_after_reload = true;
                        }
                    }
                } else {
                    code.insn(Insn::Jump(op::GOTO, end));
                }
            }
            // A `nop` of the body goes when kotlinc's cleanup finds it redundant in the caller
            // (`getOrNull`'s first `nop`, whose line is the call's in an `@InlineOnly` body).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantNopsCleanupMethodTransformer.kt:transform
            Insn::Op(op::NOP) if !code.in_reference => code.optional_nop(),
            Insn::Op(opcode) => code.op(*opcode),
            Insn::Var(opcode, slot) => {
                meet_late(
                    code,
                    insns,
                    index,
                    *slot as u32,
                    matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE),
                );
                // A library local stored from an `Iterator.next()` is an erased `Object` (`reduce`'s accumulator is
                // `iterator.next()` with no cast, since its type is the type parameter `S`). Its use casts it to the
                // call's class, as kotlinc does (derived from kotlinc output, probe `p1` of row 15u49c:
                // `m.values.reduce { a, b -> a intersect b }` is `checkcast Set` after the loop). `fold`'s accumulator
                // starts from its `initial` argument, which is not erased, so it keeps no cast.
                if *opcode == op::ASTORE
                    && matches!(
                        index.checked_sub(1).and_then(|i| insns.get(i)),
                        Some(Insn::Method(_, owner, name, desc, _))
                            if owner == "java/util/Iterator" && name == "next" && desc == "()Ljava/lang/Object;"
                    )
                {
                    erased_slots.insert(*slot as u32);
                }
                // A library local stored from another local keeps that local's source (`acc = initial`).
                if *opcode == op::ASTORE {
                    let element = match index.checked_sub(3).and_then(|i| insns.get(i..index)) {
                        Some(
                            [
                                Insn::Var(op::ALOAD, array),
                                Insn::Var(op::ILOAD, _),
                                Insn::Op(op::AALOAD),
                            ],
                        ) => source_of
                            .get(&(*array as u32))
                            .and_then(|source| source.strip_prefix('['))
                            .filter(|element| element.starts_with(['L', '[']))
                            .map(str::to_owned),
                        _ => None,
                    };
                    match element {
                        Some(element) => {
                            element_of.insert(*slot as u32, element);
                        }
                        None => {
                            element_of.remove(&(*slot as u32));
                        }
                    }
                    if let Some(Insn::Var(op::ALOAD, from)) =
                        index.checked_sub(1).and_then(|i| insns.get(i))
                        && erased_slots.contains(&(*from as u32))
                    {
                        erased_slots.insert(*slot as u32);
                    }
                    let copied = match index.checked_sub(1).and_then(|i| insns.get(i)) {
                        Some(Insn::Var(op::ALOAD, from)) => source_of.get(&(*from as u32)).cloned(),
                        // A value cast to a class as it is stored (`next()` of a `Map.entries` iterator) has
                        // that class as its source.
                        Some(Insn::Type(op::CHECKCAST, class)) if !class.starts_with('[') => {
                            Some(format!("L{class};"))
                        }
                        _ => None,
                    };
                    match copied {
                        Some(source) => {
                            source_of.insert(*slot as u32, source);
                        }
                        None => {
                            source_of.remove(&(*slot as u32));
                        }
                    }
                }
                // A library local stored from another local keeps that local's source (`acc = initial`).
                // A `Unit` expansion's result is not loaded to be returned: the call is the value of a
                // statement, which kotlinc does not load (`use { it.write(b) }`).
                let unit_result_dropped = *opcode == op::ALOAD
                    && unit_expansion
                    && matches!(expected.as_deref(), Some("V" | "Lkotlin/Unit;"))
                    && matches!(
                        insns[index + 1..]
                            .iter()
                            .find(|insn| !matches!(insn, Insn::Label(_))),
                        Some(Insn::Op(op::ARETURN))
                    );
                // A value of any type that is the value of a statement is not loaded either, and the
                // expansion leaves no value (`use { it.read() }` as a statement, `Int` result).
                // A wide primitive result is loaded even then: kotlinc pops it after the expansion (`lload`, `goto`,
                // `pop2`, derived from kotlinc output: `use { it.available().toLong() }` as a statement).
                let wide_result = matches!(
                    retyped.get(&(*slot as u32)).map(String::as_str),
                    Some("J" | "D")
                );
                let discarded_return = (op::ILOAD..=op::ALOAD).contains(opcode)
                    && !unit_expansion
                    && !wide_result
                    && call_discarded
                    && !code.in_reference
                    && matches!(
                        insns[index + 1..]
                            .iter()
                            .find(|insn| !matches!(insn, Insn::Label(_))),
                        Some(Insn::Op(op::IRETURN | op::ARETURN))
                    );
                let discarded_jump = *opcode == op::ALOAD
                    && !unit_expansion
                    && !wide_result
                    && call_discarded
                    && !code.in_reference
                    && !discarded_return
                    && jumps_to_return(insns, index);
                let discarded_result = discarded_return || discarded_jump;
                if discarded_result {
                    value_dropped = true;
                    discarded_generic = result_cast.is_some();
                }
                // The receiver that a `Unit` expansion (`apply { println(n) }`) returns as a statement is loaded,
                // then popped: a pure push under a pop becomes `nop`. Kotlin:
                // compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/PopBackwardPropagationTransformer.kt:combineWithPop
                // (`isPurePush` -> REPLACE_WITH_NOP); derived from kotlinc output: `stmtapply15g6hw` at pc 28.
                let discarded_unit_receiver = *opcode == op::ALOAD
                    && unit_expansion
                    && call_discarded
                    && !code.in_reference
                    && matches!(
                        insns[index + 1..]
                            .iter()
                            .find(|insn| !matches!(insn, Insn::Label(_))),
                        Some(Insn::Op(op::ARETURN))
                    );
                // The boxed result of a branch's inline call is stored and not loaded (`boxed_result_slot`).
                let boxed_result_loaded =
                    *opcode == op::ALOAD && boxed_result_slot == Some(*slot as u32);
                if discarded_unit_receiver {
                    value_dropped = true;
                    discarded_receiver_load = true;
                }
                if discarded_jump || (discarded_return && *opcode == op::ALOAD && has_jumps) {
                    code.op(op::NOP);
                } else if ((op::ILOAD..=op::ALOAD).contains(opcode)
                    && skip_loads.remove(&(*slot as u32)))
                    || unit_result_dropped
                    || (discarded_result && !(discarded_unit_receiver && wide_apply_receiver))
                    || boxed_result_loaded
                {
                } else if (op::ILOAD..=op::ALOAD).contains(opcode)
                    && *slot as u32 == slot_of[0]
                    && let Some(expr) = const_receiver.take()
                {
                    if let Some(line) = alias_line.take() {
                        code.line(line);
                    }
                    // The offset-0 entry of the call follows it in the table.
                    if let Some(line) = moved_template_line.take() {
                        code.line_forced(line);
                        code.line_at_method_start(line);
                    }
                    let mut pushed = expression(code, facades, expr)?;
                    // The receiver of a `Collection` parameter is cast to it, as the receiver is pushed (`isNotEmpty`).
                    if pushed.starts_with('L')
                        && library.inline_only
                        && descriptors
                            .first()
                            .is_some_and(|d| d == "Ljava/util/Collection;")
                        && pushed != "Ljava/util/Collection;"
                    {
                        code.insn(Insn::Type(op::CHECKCAST, "java/util/Collection".to_owned()));
                        pushed = "Ljava/util/Collection;".to_owned();
                    }
                    // A `String` value that is no local, given for a `CharSequence` receiver (`w().isEmpty()`, `(w() + "y").isEmpty()`,
                    // `"lit".isEmpty()`), is cast to it where the body reads it; a local `String` is not (derived from kotlinc
                    // output: probes `qa`, `qc`, `qi` of row 15u37q).
                    if pushed == "Ljava/lang/String;"
                        && library.inline_only
                        && !matches!(expr, Expr::GetLocal { .. })
                        && descriptors
                            .first()
                            .is_some_and(|d| d == "Ljava/lang/CharSequence;")
                    {
                        code.insn(Insn::Type(
                            op::CHECKCAST,
                            "java/lang/CharSequence".to_owned(),
                        ));
                        pushed = "Ljava/lang/CharSequence;".to_owned();
                    }
                    // An erased generic result (`l.first()`) is cast to its type first, as kotlinc
                    // materializes the call at its type.
                    if pushed == OBJECT
                        && let Ok(wanted) = code::descriptor(&expr.ty())
                        && wanted.starts_with('L')
                        && wanted != OBJECT
                    {
                        // An erased result given for a `CharSequence` receiver is cast to it, not to its own
                        // `String` (`x[0].isEmpty()`, `x.ifEmpty { "z" }.isEmpty()`; derived from kotlinc output).
                        let wanted = if library.inline_only
                            && !matches!(expr, Expr::GetLocal { .. })
                            && descriptors
                                .first()
                                .is_some_and(|d| d == "Ljava/lang/CharSequence;")
                        {
                            "Ljava/lang/CharSequence;".to_owned()
                        } else {
                            wanted
                        };
                        code.insn(Insn::Type(
                            op::CHECKCAST,
                            wanted[1..wanted.len() - 1].to_owned(),
                        ));
                        pushed = wanted;
                    }
                    if let Some(receiver_type) = &function.receiver {
                        code::check_platform_receiver(code, expr, &pushed, receiver_type);
                    }
                    // A primitive given for a reference parameter (`error(n)` of an `Int`) is boxed.
                    if !pushed.starts_with(['L', '['])
                        && descriptors
                            .first()
                            .is_some_and(|d| d.starts_with(['L', '[']))
                    {
                        crate::lambda::box_value(code, &pushed);
                    }
                } else if *opcode == op::ALOAD && swap_second && *slot as u32 == slot_of[1] {
                    swap_second = false;
                    code.op(op::SWAP);
                } else {
                    if let Some(line) = alias_line
                        && *opcode == op::ALOAD
                        && *slot as u32 == slot_of[0]
                    {
                        code.line(line);
                        alias_line = None;
                    }
                    // A lambda's primitive result is stored as its primitive, and loaded so.
                    let mut opcode = *opcode;
                    if opcode == op::ASTORE
                        && boxed_branch
                        && let Some(prim) =
                            primitive_result.take_if(|prim| matches!(prim.as_str(), "J" | "D"))
                    {
                        code.box_wide_result(&prim);
                        boxed_result_slot = Some(*slot as u32);
                        value_dropped = true;
                    } else if opcode == op::ASTORE
                        && let Some(prim) = primitive_result.take()
                    {
                        opcode = primitive_var_opcode(&prim, false).unwrap_or(opcode);
                        if matches!(prim.as_str(), "J" | "D") {
                            code.wide_boxes.push(new_slot(*slot as u32));
                        }
                        retyped.insert(*slot as u32, prim);
                    } else if opcode == op::ASTORE {
                        retyped.remove(&(*slot as u32));
                    } else if opcode == op::ALOAD
                        && let Some(prim) = retyped.get(&(*slot as u32))
                    {
                        opcode = primitive_var_opcode(prim, true).unwrap_or(opcode);
                    }
                    let keyed = lambda_keys
                        .borrow()
                        .get(&(
                            *slot as u32,
                            matches!(opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE),
                        ))
                        .copied();
                    let target = i32::from(keyed.unwrap_or_else(|| new_slot(*slot as u32)));
                    // A receiver read in place that the body reads again right after its first read is `dup`ed, as
                    // kotlinc has it (`aload_0; dup; arraylength` for `s.copyOf()` of a `DoubleArray` parameter).
                    if opcode == op::ALOAD
                        && aliases.contains_key(&(*slot as u32))
                        && !pending_casts.contains_key(&(*slot as u32))
                        && matches!(code.insns().iter().rev().find(|insn| !matches!(insn, Insn::Label(_))), Some(Insn::Var(op::ALOAD, last)) if *last == target)
                    {
                        code.op(op::DUP);
                    } else {
                        code.insn(Insn::Var(opcode, target));
                        if opcode == op::ALOAD
                            && let Some(class) = pending_casts.remove(&(*slot as u32))
                        {
                            code.insn(Insn::Type(op::CHECKCAST, class));
                        }
                    }
                }
            }
            Insn::Iinc(slot, increment) => {
                meet_late(code, insns, index, *slot as u32, false);
                code.insn(Insn::Iinc(i32::from(new_slot(*slot as u32)), *increment))
            }
            Insn::Jump(opcode, label) => {
                if *opcode == op::GOTO && after_inline && !code.in_reference {
                    code.line_again(call_line);
                }
                code.insn(Insn::Jump(*opcode, labels[*label]))
            }
            Insn::TableSwitch {
                min,
                max,
                default,
                labels: targets,
            } => code.insn(Insn::TableSwitch {
                min: *min,
                max: *max,
                default: labels[*default],
                labels: targets.iter().map(|label| labels[*label]).collect(),
            }),
            Insn::LookupSwitch {
                default,
                keys,
                labels: targets,
            } => code.insn(Insn::LookupSwitch {
                default: labels[*default],
                keys: keys.clone(),
                labels: targets.iter().map(|label| labels[*label]).collect(),
            }),
            // A cast of a parameter's value, loaded just before, to the class it was stored as goes:
            // kotlinc's redundant-cast elimination sees the stored value's type (`toTypedArray`'s
            // `checkcast Collection` of a receiver stored as a `Collection`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantCheckCastElimination.kt:transform
            Insn::Type(op::CHECKCAST, class)
                if !code.in_reference
                    && let Some(Insn::Var(op::ALOAD, slot)) =
                        index.checked_sub(1).and_then(|i| insns.get(i))
                    && !stored.contains(&(*slot as u32))
                    && stored_parameter_types
                        .get(&(*slot as u32))
                        .is_some_and(|stored| {
                            stored.len() > 2 && &stored[1..stored.len() - 1] == class.as_str()
                        })
                    && matches!(code.insns().last(), Some(Insn::Var(op::ALOAD, _))) => {}
            other => {
                // kotlinc lists no `InnerClasses` entry for a class that only the inlined
                // bytecode of a library refers to (`Map$Entry` in `filterKeys`).
                // Inside a source expansion, `Code::insn` notes them.
                for name in crate::referenced_names(other) {
                    if name.contains('$') && code.body_lines.is_none() {
                        facades.note_inlined_reference(&code.owner, &name);
                    }
                }
                code.insn(other.clone())
            }
        }
        index += 1;
    }
    // A primitive that the expansion leaves in a local and the caller reads (`iload`, `lload`, `dload`) is no
    // `Number`: the caller's unboxing (`checkcast Number; intValue`, `longValue`, `doubleValue`) after it goes.
    // Derived from kotlinc output (probe `inlpair15u23`, `xs.sumBy { it * 2 }`: the lambda's `Int` result is
    // stored and loaded with no unboxing; `s28`, `xs.sumOf { it.area() }` with a `Double` result: kotlinc
    // reads `dload 8; dload 10; dadd` with no unboxing). The pattern is invalid bytecode whatever the box scan
    // does, so it is removed before the scan.
    {
        let mut removed_flags: Option<Vec<bool>> = None;
        code.rewrite_insns_from(emit_start, |region| {
            let mut removed = vec![false; region.len()];
            let mut out = Vec::with_capacity(region.len());
            // The next instruction after `from` that is not a label (labels stay where they are).
            let next = |from: usize| {
                (from + 1..region.len()).find(|&j| !matches!(region[j], Insn::Label(_)))
            };
            let mut index = 0;
            while index < region.len() {
                if removed[index] {
                    index += 1;
                    continue;
                }
                out.push(region[index].clone());
                // The accessor of a primitive that the instruction leaves on the stack (`iload` reads `intValue`,
                // `i2d` `doubleValue`): the cast of a primitive is invalid bytecode, so the pair goes.
                let produced = match &region[index] {
                    Insn::Var(op::ILOAD, _) => Some('I'),
                    Insn::Var(op::LLOAD, _) => Some('J'),
                    Insn::Var(op::DLOAD, _) => Some('D'),
                    Insn::Op(opcode) => primitive_of_opcode(*opcode),
                    _ => None,
                };
                let accessor = match produced {
                    Some('I') => Some(("intValue", "()I")),
                    Some('J') => Some(("longValue", "()J")),
                    Some('D') => Some(("doubleValue", "()D")),
                    _ => None,
                };
                if let Some((accessor, accessor_desc)) = accessor
                    && let Some(cast) = next(index)
                    && let Some(call) = next(cast)
                    && let Insn::Type(op::CHECKCAST, class) = &region[cast]
                    && let Insn::Method(op::INVOKEVIRTUAL, owner, name, desc, _) = &region[call]
                    && ((class == "java/lang/Number"
                        && owner == "java/lang/Number"
                        && name == accessor
                        && desc == accessor_desc)
                        // A value class read as its underlying `int` (`UInt`'s `unbox-impl()I`, of a lambda's
                        // value that the library body unboxes after its `invoke`): the value is the `int` already.
                        || (owner == class && name == "unbox-impl" && desc == accessor_desc))
                {
                    removed[cast] = true;
                    removed[call] = true;
                }
                index += 1;
            }
            if !removed.iter().any(|&flag| flag) {
                return None;
            }
            removed_flags = Some(removed);
            Some(out)
        });
        if let Some(removed) = removed_flags {
            code.shift_sites_after_removal(emit_start, &removed);
        }
    }
    let mut trailing_unbox: Option<&'static str> = None;
    {
        let mut removed_flags: Option<Vec<usize>> = None;
        // The receiver's code, before the first argument, is kept as it is (see `arg_start`).
        let head = arg_start.map_or(0, |start| start - emit_start);
        // The slot of an `IntRange` or `IntProgression` receiver: its iterator's elements are read as `int`s
        // (`progression_next_calls`).
        let progression_receivers: Vec<(u32, char)> = match receiver {
            Some(receiver) => match code::descriptor(&receiver.ty()).as_deref() {
                Ok("Lkotlin/ranges/IntRange;" | "Lkotlin/ranges/IntProgression;") => {
                    vec![(u32::from(new_slot(slot_of[0])), 'I')]
                }
                Ok("Lkotlin/ranges/LongRange;" | "Lkotlin/ranges/LongProgression;") => {
                    vec![(u32::from(new_slot(slot_of[0])), 'J')]
                }
                Ok("Lkotlin/ranges/CharRange;" | "Lkotlin/ranges/CharProgression;") => {
                    vec![(u32::from(new_slot(slot_of[0])), 'C')]
                }
                _ => Vec::new(),
            },
            None => Vec::new(),
        };
        code.rewrite_insns_from(emit_start, |region| {
            let (prefix, emitted) = region.split_at(head);
            // The receiver's entries are a Java class's when its last `entrySet` call is an `invokevirtual`
            // (`reboxed_int`). The receiver's code is the region's head.
            let platform_entries = region[..head]
                .iter()
                .rev()
                .find(|insn| matches!(insn, Insn::Method(_, _, name, _, _) if name == "entrySet"))
                .is_some_and(|insn| matches!(insn, Insn::Method(op::INVOKEVIRTUAL, _, _, _, _)));
            let (rewritten, slots, removed) = match unbox_erased_locals(
                emitted,
                &boxed_slots,
                &progression_receivers,
                platform_entries,
            ) {
                Some(found) => found,
                None => {
                    // The value of a type parameter's call is an `int` when the expansion's box is the
                    // last thing on the stack: the unboxing the caller would write (`checkcast Number;
                    // intValue`) goes into the expansion, so the box goes with it (`minOf { it.p + 1 }`,
                    // whose body returns its `R` as an erased `Comparable`).
                    // A merged value (`getOrElse`'s) keeps its box, which the caller unboxes; a merged value whose
                    // every path is a box of one kind (`Result.fold` of an `Int`) goes too (`scan_boxes`).
                    if !(matches!(expected.as_deref(), Some("I" | "J" | "Z"))
                        && matches!(function.return_type, Type::Param { .. }))
                    {
                        return None;
                    }
                    let kind = match expected.as_deref() {
                        Some("J") => 'J',
                        Some("Z") => 'Z',
                        _ => 'I',
                    };
                    let (accessor, accessor_desc) = unbox_accessor(kind);
                    let mut with_unbox = emitted.to_vec();
                    // A `Boolean` is unboxed from its own class (`checkcast Boolean; booleanValue`).
                    let box_owner = if kind == 'Z' {
                        "java/lang/Boolean"
                    } else {
                        "java/lang/Number"
                    };
                    with_unbox.push(Insn::Type(op::CHECKCAST, box_owner.to_owned()));
                    with_unbox.push(Insn::Method(
                        op::INVOKEVIRTUAL,
                        box_owner.to_owned(),
                        accessor.to_owned(),
                        accessor_desc.to_owned(),
                        false,
                    ));
                    // A merged value is unboxed here only when every path is a box (a join `scan_boxes` resolved).
                    if merges_values
                        && !scan_boxes(
                            &with_unbox,
                            &boxed_slots,
                            &progression_next_calls(&with_unbox, &progression_receivers),
                            platform_entries,
                        )
                        .is_some_and(|scan| scan.joins > 0)
                    {
                        return None;
                    }
                    let (rewritten, slots, removed) = unbox_erased_locals(
                        &with_unbox,
                        &boxed_slots,
                        &progression_receivers,
                        platform_entries,
                    )?;
                    // Only a box on the stack's top is unboxed here; any other value leaves the expansion as it is.
                    if removed[emitted.len()] != 0 {
                        return None;
                    }
                    trailing_unbox = Some(match kind {
                        'J' => "J",
                        'Z' => "Z",
                        _ => "I",
                    });
                    (rewritten, slots, removed[..emitted.len()].to_vec())
                }
            };
            // The wide locals are recorded for the whole method: `Code::finish` moves every slot above
            // each of them up by one (`wide_box_shift`), as kotlinc's `buildVariablesRemapping` does.
            for (slot, kind) in &slots {
                if matches!(*kind, 'J' | 'D') {
                    wide_slots.push(*slot);
                }
            }
            unboxed_slots.extend(slots);
            let mut counts = vec![1; head];
            counts.extend(removed);
            removed_flags = Some(counts);
            let mut out = prefix.to_vec();
            out.extend(rewritten);
            Some(out)
        });
        if let Some(counts) = removed_flags {
            code.shift_sites_after_rewrite(emit_start, &counts);
        }
        code.wide_boxes
            .extend(wide_slots.iter().map(|slot| *slot as u16));
    }
    // The body's own table entries follow those of the lambdas inlined into it: kotlinc's inliner
    // writes a lambda's entries when the lambda is inlined, and the body's when the body ends.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
    // A local that the unboxing made an `int` is described as one.
    let unboxed_local = |mut node: LocalVariableNode| {
        if let Some(kind) = unboxed_slots.get(&node.index)
            && (node.descriptor == OBJECT || node.descriptor == "Ljava/lang/Comparable;")
        {
            node.descriptor = kind.to_string();
        }
        node
    };
    for local in body_closed {
        code.push_closed(unboxed_local(local));
    }
    for local in locals {
        if !aliased.contains(&(local.index as u32)) {
            let node = inlined_local(
                local,
                labels[local.start],
                end,
                &new_slot,
                code.frames.len() + 1,
            );
            code.close_library_local(node.index, node.start);
            code.push_closed(unboxed_local(node));
        }
    }
    code.mark(end);
    // The exception table of the body is copied with its labels, after the handlers of the caller.
    for handler in &library.code.handlers {
        code.handlers.push(kt_asm::tree::TryCatchNode {
            start: labels[handler.start],
            end: labels[handler.end],
            handler: labels[handler.handler],
            catch_type: handler.catch_type.clone(),
        });
    }
    if spill_top_level {
        code.spill_depth -= spill_width;
    }
    // The result of a trailing unboxing is an `int` (`9 - xs.minOf { it }`): its store and load are `istore`/`iload`.
    reload_spills(
        code,
        &stack_spills,
        trailing_unbox.unwrap_or(&result),
        spill_top_level,
    );
    if line_after_reload {
        code.line_again(call_line);
    }
    // A merged value (`getOrElse`'s `get(index)` or the lambda's) is cast after the line that
    // follows the expansion, as kotlinc's coercion comes after `markLineNumberAfterInline`; the line
    // is written again after the cast (or after the unboxing of a primitive, `unbox_line`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
    let merged_primitive =
        merges_values && result == OBJECT && expected.as_ref().is_some_and(|e| e.len() == 1);
    // A body's erased value (`first { }`'s `T`) that the caller unboxes to a primitive: the call's value is an
    // `Object` (see the result type below), not a lambda's value of the call's type.
    // A predicate lambda (`first { it > 6 }`, `Boolean`) does not give the call's value; any other lambda does
    // (`fold`'s `R`, `also`'s receiver), and its value is the call's value as before.
    let predicate_lambda = function.params.iter().any(|param| {
        lambda::is_function_type(&param.ty)
            && lambda::function_types(&param.ty)
                .is_ok_and(|(_, ret)| code::descriptor(&ret).is_ok_and(|d| d == "Z"))
    });
    let erased_box = std::mem::replace(&mut code.lambda_erased_box, outer_erased_box);
    // `maxBy { }` and `minBy { }` return the element itself (`T`): over a primitive element the call's value is the
    // erased `T` too, which the caller unboxes like `first { }` (derived from kotlinc output, probes `m1`..`m4`:
    // the expansion's `checkcast Number; intValue` is marked on the call's line, after the loop's line).
    let primitive_element_by = matches!(function.name.as_str(), "maxBy" | "minBy")
        && expected.as_ref().is_some_and(|e| e.len() == 1 && e != "V");
    let lambda_value = !predicate_lambda
        && !primitive_element_by
        && passed.iter().any(|p| matches!(p, Passed::Lambda(_)))
        && !erased_box;
    let unboxed_by_caller = receiver_cast.is_none()
        && result_cast.is_none()
        && !merges_values
        && result == OBJECT
        && !own_receiver_return
        && expected.as_ref().is_some_and(|e| e.len() == 1 && e != "V")
        && !lambda_value;
    let mut line_before_cast = false;
    // The line of a lambda's `nop` before the cast (`optional_nop_before_labels_at`) is the one before the cast.
    let nop_line = std::mem::take(&mut code.nop_initializer_line);
    // An `@InlineOnly` body without a lambda whose merged value is cast: its line is written after
    // the cast only, and that entry is kotlinc's next mark (no reset is left behind).
    let cast_line_only = merges_values
        && library.inline_only
        && lambda_invokes.is_empty()
        && result_cast.is_some()
        && receiver_cast.is_none()
        && !merged_primitive;
    // A body with lines of its own (not `@InlineOnly`) ends on its own line: the call's line is
    // written after the cast only, at the next mark (derived from kotlinc output: `= m.getOrPut(k)
    // { N(k) }` has the line at the `areturn`); an `@InlineOnly` body's lines are the call's, so
    // the line after its lambda is before the cast and again after it (`Status(code,
    // values.getOrElse(2) { "" })`). Without a lambda, there is no line before the cast
    // (`C(it.elementAt(0), ..)`, `eltcast15s4e`): kotlinc only resets its last line.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
    if merges_values
        && !defer_call_line
        && !unit_expansion
        && !code.in_reference
        && (result_cast.is_some() || merged_primitive)
        && receiver_cast.is_none()
        && ((library.inline_only && !lambda_invokes.is_empty()) || merged_primitive)
    {
        // A body with lines of its own that is not `@InlineOnly` writes no line before its primitive
        // value is unboxed: only after it (`unbox_line`). Derived from kotlinc output (`localrec15u31`,
        // `fun f(n) = if (..) .. else memo.getOrPut(n) { .. }`: `line 3` at the `lreturn` only).
        // A variable's initializer without a lambda (`val a = l.component1()`) has no line after its unboxing:
        // its declaration's mark is the same line as the one before the cast, which kotlinc's `markLineNumber` skips.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
        let unboxed_initializer = merged_primitive
            && initializer_expansion
            && !passed.iter().any(|p| matches!(p, Passed::Lambda(_)));
        if library.inline_only && !unboxed_initializer {
            code.line_again(call_line);
        }
        // A variable's initializer with a lambda (`val id = m.getOrPut(k) { n + 1 }` of an `Int`) has the line
        // before its unboxing (`checkcast Number`), not after it (derived from kotlinc output, probe `lvt15u41k1`:
        // `line 5: 71` at the `checkcast`, nothing at the `istore`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
        if merged_primitive && initializer_expansion && !library.inline_only && !unboxed_initializer
        {
            code.line_again(call_line);
        } else if merged_primitive && !unboxed_initializer && !nop_line {
            code.unbox_line = Some(call_line);
        }
    } else if (code.inside_condition
        || initializer_value
        || (stored_expansion && !library.inline_only))
        && !defer_call_line
        && !unit_expansion
        && !code.in_reference
        && !no_return_line
        && !in_place_argument
        && (receiver_cast.is_some()
            || result_cast.is_some()
            // A stored erased value (`reduce`'s accumulator) is cast by its use after the mark, as kotlinc does.
            || (stored_expansion && code.expansion_erased_value))
    {
        // Inside a condition (an elvis's left side), the line is written at once after the
        // expansion, before the value is cast to its type (`l.find { } ?: throw ..`: `line 18` at
        // the `checkcast`). So is it for the initializer of a local (`val x = m.getOrPut(k) { .. }`:
        // `visitVariable` marks the initializer before the cast) when the body has lines of its own.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
        code.line_again(call_line);
        line_before_cast = true;
    }
    // A variable's initializer (`val p = xs.first { }`, the receiver of `find { }?.second`) is marked
    // with its line before its value is cast to the variable's type, a cast of the receiver's value
    // too (`val p = uri.path.ifEmpty { "/" }`, `ifemptyline15s4a`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    let initializer_line = initializer_expansion
        && !line_before_cast
        && !merges_values
        && !defer_call_line
        && !unit_expansion
        && !code.in_reference
        && (result_cast.is_some() || receiver_cast.is_some())
        && !((no_return_line || in_place_argument) && !code.inside_condition);
    if initializer_line {
        code.line_again(call_line);
    }
    // A returned value of a platform type is checked before it is cast to its type, on the call's
    // line; the check goes when the value is known not to be null (`= m.getOrPut(k) { N() }` of a
    // `SortedMap`: `nop`, the line, `checkcast`, derived from kotlinc output).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:visitTypeOperator
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt
    if result_cast.is_some() && receiver_cast.is_none() && !code.in_reference {
        match code.check_before_cast.take() {
            Some((depth, text)) if depth == code.library_depth => {
                if !line_before_cast && !initializer_line {
                    code.line_again(call_line);
                    line_before_cast = true;
                }
                if !code.stack_top_not_null() {
                    code.op(op::DUP);
                    code.insn(Insn::Ldc(Constant::String(text)));
                    code.insn(Insn::Method(
                        op::INVOKESTATIC,
                        "kotlin/jvm/internal/Intrinsics".to_owned(),
                        "checkNotNullExpressionValue".to_owned(),
                        "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                        false,
                    ));
                }
                code.checked_before_cast = true;
            }
            other => code.check_before_cast = other,
        }
    }
    // A generic result whose value a discarded call drops is not cast after the expansion: nothing is left to cast
    // (derived from kotlinc output: `adj.getOrPut(b) { mutableListOf() }` as a statement, probes `e9`, `e2`).
    let result_cast_used = if discarded_generic {
        None
    } else {
        result_cast.as_deref()
    };
    if let (Some(class), None, Some(underlying)) =
        (&nullable_value_result, &receiver_cast, result_cast_used)
    {
        // A nullable value class over a reference is cast to its class and unboxed null-safely (kotlinc's
        // `checkcast Email; dup; ifnull; unbox-impl; goto; pop; aconst_null`; derived from kotlinc output, probe `p2`
        // of row 15u39e10i9b).
        crate::class::nullable_unbox(code, class, underlying);
    } else if let (Some((class, underlying)), None, Some(_)) =
        (&unboxed_result, &receiver_cast, result_cast_used)
    {
        // The erased value is cast to the class and unboxed (`checkcast Email; unbox-impl`, derived from kotlinc
        // output, probe `p1` of row 15u39e10i9c).
        code.insn(Insn::Type(op::CHECKCAST, class.clone()));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class.clone(),
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
    } else if let Some(expected) = receiver_cast.as_deref().or(result_cast_used) {
        let class = if expected.starts_with('[') {
            expected.to_owned()
        } else {
            expected[1..expected.len() - 1].to_owned()
        };
        code.insn(Insn::Type(op::CHECKCAST, class));
    }
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
    // An initializer's line, marked before the cast, is kotlinc's last line again: no reset then
    // (derived from kotlinc output: `xs.find { }?.second` has no line on its null path).
    // So is the line written before the cast of a stored expansion (a constructor's argument).
    // A stored expansion whose return line is written here is kotlinc's mark of the store, after its reset: the
    // reset is consumed and no reset is left behind, so the next mark of the same line is not written again
    // (`val fs = mutableListOf<() -> Int>()` then `for (i in 1..3) fs.add { .. }` on one line: the loop's increment
    // has no line, `t17`, derived from kotlinc output).
    code.line_reset_at = (!initializer_line
        && !line_before_cast
        && !cast_line_only
        && !(value_line_marked && stored_expansion && lambda_invokes.is_empty()))
    .then(|| code.line_count());
    let stored_unit_pushed = std::mem::take(&mut code.stored_unit_pushed);
    if !defer_call_line && !unit_expansion && !stored_unit_pushed {
        // Inside a condition (an elvis's left side), kotlinc writes the line at once.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:markLineNumberAfterInlineIfNeeded
        if (no_return_line || in_place_argument) && !code.inside_condition {
            // The value of an expansion that an inline call stores as its receiver has no return line,
            // nor has an argument moved in place (its call marked the line before it).
        } else if array_init_library && !code.inside_condition {
            // A library `@InlineOnly` function called as an array constructor's `init` (`Array(3, ::abs)`): its
            // body has no line entries, so the expansion writes no return line; the loop's increment marks the line
            // instead (derived from kotlinc output, probe `e1`: `line 4: 24` at the `iinc`, none before `aastore`).
        } else if call_line_marked && !code.inside_condition {
            // The body's line is before the receiver's load that it took (`code.call_line_marked`).
        } else if line_before_cast || initializer_line || nop_line {
            // Written before the cast (above).
        } else if discarded_generic {
            // A discarded value that the expansion drops writes no line after it: kotlinc's `getOrPut` statement
            // ends with `nop; goto; nop; nop` and the next line (derived from kotlinc output, probes `e9`, `l3`).
        } else if receiver_cast.is_some()
            || result_cast.is_some()
            || erased_line
            || own_receiver_return
            || code.inside_condition
        {
            code.line_again_after_nop(call_line);
        } else if merged_primitive {
            // Written before the value is unboxed (above), and again after it.
        } else if !library.inline_only
            && !returns_value
            && !unit_expansion
            && call_discarded
            && passed
                .iter()
                .any(|parameter| matches!(parameter, Passed::Lambda(_)))
        {
            // A `Unit` library function whose lambda returns a value, called as a statement (`sortBy { }`,
            // `sortByDescending { }`): kotlinc ends the body's closing line with a `nop`, and the next
            // statement's line follows it; the call's line is not written again (derived from kotlinc output,
            // probes `p1`, sweep `a12`: `line 31: 31`, `nop`, `line 11: 32`; the nop's upstream origin not traced).
            code.nop_keeping_scopes(closed_before);
        } else if unboxed_by_caller
            && initializer_expansion
            && !code.inside_condition
            && passed.iter().any(|p| matches!(p, Passed::Lambda(_)))
        {
            // A variable's initializer (`val v = xs.first { }` on `Int`) has its line before the unboxing
            // (`checkcast Number`), and the store writes none (derived from kotlinc output, probe `lvt15u41k1`, `b`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
            code.line_again(call_line);
        } else if unboxed_by_caller {
            // A body's erased value that the caller unboxes (`first { }` on `Int`): kotlinc writes no line
            // before the unboxing, only the next one after it (derived from kotlinc output, fixture `inlslots15u13a`).
            code.line_after_expansion = true;
        } else {
            code.line(call_line);
            code.line_after_expansion = true;
        }
    }
    // The expansion's slots are free again once its value is on the stack, as kotlinc frees them.
    // kotlinc keeps the temporary of an inline call's receiver that is an inline call (x.also(a).also(b)):
    // the receiver is stored, and the block is loaded before its reload, with no `swap`.
    let receiver_inline_call = matches!(passed.first(), Some(Passed::Value(Expr::Call { function, .. })) if function.flags.inline);
    // A receiver that is an inline call's value keeps its temporary unless its load follows at once
    // (`x.also(a).also(b)` keeps it under the lambda's load).
    if library.inline_only
        && !code.in_reference
        && let Some(store) = last_parameter_store
    {
        code.eliminate_temporary(store, !(receiver_inline_call && last_store_is_receiver));
    }
    if !keep_all_slots {
        code.free_temporaries(if let Some(end) = receiver_copy_end {
            end
        } else if keep_parameter_slots {
            parameters_end
        } else {
            saved_slots
        });
    }
    for id in bound_values {
        code.slots.remove(&id);
    }
    code.outer_hoist = previous_outer_hoist;
    for id in hoisted_cells {
        code.shared_locals.remove(&id);
    }
    code.expansion_inline_only = library.inline_only && !value_nop;
    // The load that ends a discarded `Unit` expansion becomes a `nop`: kotlinc loads it and pops it, and
    // the pop becomes a `nop` (Kotlin: compiler/backend/.../boxing/PopBackwardPropagationTransformer.kt:combineWithPop).
    // Done after the emitted code is final, so the lambda's receiver-copy decisions still read the load.
    // A wide load is not a pure push: it stays and is popped (`pop2`, see below).
    if discarded_receiver_load
        && let Some(index) = code
            .insns()
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        && matches!(
            code.insns()[index],
            Insn::Var(op::ALOAD | op::ILOAD | op::LLOAD | op::DLOAD, _)
        )
    {
        // A wide result is not a pure push: kotlinc keeps the load and pops it (`lload_0; pop2`, a `Long` or `Double`
        // receiver, derived from kotlinc output: `5L.also { println(it) }` as a statement).
        // `apply` on a `Long` or `Double` receiver returns the receiver's slot the same way (`lload_2; pop2`, probe
        // `target/probe-15u22c6a/s1`: the receiver copy is in slot 2, the lambda's receiver in slot 4).
        if let Insn::Var(_, slot) = code.insns()[index]
            && wide_apply_receiver
        {
            let load = if receiver_is_long {
                op::LLOAD
            } else {
                op::DLOAD
            };
            code.replace_insn(index, Insn::Var(load, slot));
            code.op(op::POP2);
        } else if matches!(code.insns()[index], Insn::Var(op::LLOAD | op::DLOAD, _)) {
            code.op(op::POP2);
        } else {
            code.replace_insn(index, Insn::Op(op::NOP));
        }
    }
    // A discarded non-`Unit` expansion whose value is a pure push (`listOf(1, 2).let { it }` or `let { 5 }` as a
    // statement) ends with that push and the statement's pop, and kotlinc writes two `nop`s for them. Derived from
    // kotlinc output (probe `p1` of row 15u45b4e1b: `aload_3; pop` and `iconst_5; pop` become `nop; nop`, the
    // offsets kept). Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/PopBackwardPropagationTransformer.kt:combineWithPop
    // (`isPurePush` -> REPLACE_WITH_NOP, the POP too).
    if call_discarded
        && !unit_expansion
        && !value_dropped
        && !has_jumps
        && !code.in_reference
        && let Some(last) = code
            .insns()
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        && last >= emit_start
    {
        // The expansion's trailing optional `nop` (`Code::optional_nop`) is the statement's pop: it becomes the `nop`.
        let (push, pop_nop) = if code.insns()[last] == Insn::Op(code::OPTIONAL_NOP) {
            (
                code.insns()[..last]
                    .iter()
                    .rposition(|insn| !matches!(insn, Insn::Label(_))),
                Some(last),
            )
        } else {
            (Some(last), None)
        };
        if let Some(push) = push
            && push >= emit_start
            && matches!(
                code.insns()[push],
                Insn::Var(op::ILOAD | op::ALOAD, _) | Insn::Op(op::ICONST_M1..=op::ICONST_5)
            )
        {
            code.replace_insn(push, Insn::Op(op::NOP));
            match pop_nop {
                Some(at) => code.replace_insn(at, Insn::Op(op::NOP)),
                None => code.op(op::NOP),
            }
            value_dropped = true;
        }
    }
    // A jumping expansion whose result is cast (generic) leaves its line to the return (kotlinc writes
    // no line again there); a non-generic one writes its return line (derived from kotlinc output:
    // `cap`/`capLambda` in `replacefirst15s4c` vs `getOrPut` in `sortedmap15s1b`).
    code.last_expansion_jumps = has_jumps && result_cast.is_some();
    if value_dropped {
        return Ok("V".to_owned());
    }
    // The value of a generic result that is kept unboxed has the type the call is expected to have.
    // A merged primitive value of a call inside an inline lambda (`xs.map { it.getOrElse { 9 } }`): the lambda's
    // box and the erased value of the receiver join, and the call's `Int` is unboxed after the join, before the
    // enclosing lambda boxes it again (derived from kotlinc output, probe `inner15u39c8a2`: `valueOf; checkcast
    // Number; intValue; nop; valueOf`). Outside a lambda the caller unboxes it (`top15u39c8a2`).
    if merges_values
        && lambda_value
        && result == OBJECT
        && receiver_cast.is_none()
        && result_cast.is_none()
        && !code.in_reference
        && code.inline_lambda_depth > 0
        && let Some(kind @ ("I" | "J" | "D" | "Z" | "C")) = expected.as_deref()
    {
        let kind_char = kind.chars().next().unwrap_or('I');
        let (accessor, accessor_desc) = unbox_accessor(kind_char);
        let owner = match kind_char {
            'Z' => "java/lang/Boolean",
            'C' => "java/lang/Character",
            _ => "java/lang/Number",
        };
        code.insn(Insn::Type(op::CHECKCAST, owner.to_owned()));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            owner.to_owned(),
            accessor.to_owned(),
            accessor_desc.to_owned(),
            false,
        ));
        return Ok(kind.to_owned());
    }
    if let Some(kind) = trailing_unbox {
        return Ok(kind.to_owned());
    }
    match (receiver_cast, result_cast, expected) {
        (Some(expected), _, _) => Ok(expected),
        (None, Some(expected), _) => Ok(expected),
        // A function value that is called, not inlined (`let(check)`), leaves its erased value,
        // which the call's use unboxes.
        (None, None, Some(expected))
            if result == OBJECT
                && expected.len() == 1
                && !merges_values
                && !(function.name == "let"
                    && !passed.iter().any(|p| matches!(p, Passed::Lambda(_)))) =>
        {
            // An erased `T` result (`Result<Int>.getOrThrow()`) that the call is expected as an `Int` stays an
            // `Object`: the caller reads it from its wrapper (`checkcast Number; intValue`), as kotlinc
            // does, with the line that goes with the unboxing. A lambda's value is left to the call's use.
            if !lambda_value && expected != "V" {
                return Ok(OBJECT.to_owned());
            }
            Ok(expected.to_owned())
        }
        // A function that returns its receiver (`also`) leaves the receiver on the stack, of the class it
        // was stored with, which is the call's own class.
        (None, None, Some(expected))
            if own_receiver_return
                && !receiver_erased_this
                && result == OBJECT
                && expected.starts_with('L') =>
        {
            Ok(expected.to_owned())
        }
        _ => Ok(result),
    }
}

/// Reloads the values spilled under an inline call once its value (`result`) is on the stack: with
/// one value under a one-slot result, the value is loaded and swapped under it; otherwise the result
/// waits in the slot after the spilled values while they are reloaded.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/FixStackMethodTransformer.kt:transformAfterInlineCallMarker
/// The offset of each spilled value from the node's `maxLocals`, bottom first.
fn spill_offsets_of(spills: &[(u16, Kind)]) -> Vec<u16> {
    let mut total = 0u16;
    spills
        .iter()
        .map(|(_, kind)| {
            let at = total;
            total += if kind.wide() { 2 } else { 1 };
            at
        })
        .collect()
}

fn reload_spills(code: &mut Code<'_>, spills: &[(u16, Kind)], result: &str, top_level: bool) {
    if spills.is_empty() {
        return;
    }
    let node_spill = !top_level && code.body_depth > 0 && code.body_stack_bases.last() == Some(&0);
    let width: u16 = spills
        .iter()
        .map(|(_, kind)| if kind.wide() { 2 } else { 1 })
        .sum();
    if node_spill && let Some(last) = code.node_spills_live.last_mut() {
        *last = last.saturating_sub(width);
    }
    let live = code.node_spills_live.last().copied().unwrap_or(0);
    let offsets: Vec<u16> = spill_offsets_of(spills)
        .into_iter()
        .map(|offset| offset + live)
        .collect();
    let load = |code: &mut Code<'_>, descriptor: &str, slot: u16| {
        if top_level {
            let index = code.insn_count();
            code.load(descriptor, 0);
            code.spill_sites.push((index, slot));
        } else {
            let index = code.insn_count();
            code.load(descriptor, slot);
            if node_spill && let Some(at) = spills.iter().position(|(s, _)| *s == slot) {
                code.inner_spills
                    .push((index, offsets[at] | crate::code::EXPAND_SPILL));
            }
        }
    };
    let store = |code: &mut Code<'_>, descriptor: &str, slot: u16| {
        if top_level {
            let index = code.insn_count();
            code.store(descriptor, 0);
            code.spill_sites.push((index, slot));
        } else {
            code.store(descriptor, slot);
        }
    };
    if result == "V" {
        for (slot, kind) in spills {
            load(code, kind.descriptor(), *slot);
        }
        return;
    }
    // kotlinc's temporary-value elimination turns only `astore tmp; aload x; aload tmp` into
    // `aload x; swap`: a reference under a reference result.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:optimizeTemporaryVals
    if let [(slot, kind)] = spills
        && matches!(kind, Kind::A)
        && matches!(result.as_bytes().first(), Some(b'L' | b'['))
    {
        load(code, kind.descriptor(), *slot);
        code.op(op::SWAP);
        return;
    }
    let after = spills
        .iter()
        .map(|(slot, kind)| slot + if kind.wide() { 2 } else { 1 })
        .max()
        .unwrap_or(0);
    let descriptor = Kind::of_descriptor(result).map_or(OBJECT, Kind::descriptor);
    // Inside an inlined lambda body, the result's slot is a slot of the lambda's node, numbered with
    // the body's spills: `createReturnValueVariable` takes the first slot above the live handles.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/LocalVariablesManager.kt:createReturnValueVariable
    let placeholder = !top_level && code.body_depth > 0;
    let result_slot = if top_level {
        after
    } else {
        code.result_temporary(descriptor)
    };
    let index = code.insn_count();
    store(code, descriptor, result_slot);
    // `createReturnValueVariable`: the first slot above the live handles, this spill's included.
    let result_offset = if node_spill { live + width } else { 0 };
    if placeholder {
        code.inner_spills.push((index, result_offset));
    }
    for (slot, kind) in spills {
        load(code, kind.descriptor(), *slot);
    }
    let index = code.insn_count();
    load(code, descriptor, result_slot);
    if placeholder {
        code.inner_spills.push((index, result_offset));
    }
}

/// Whether the value being evaluated is an extension receiver (`x.apply { }`), not a value argument.
/// Whether the body passes the parameter in this slot straight to a lambda (`with`'s receiver), so
/// the lambda's parameter takes the slot of the parameter's temporary. A parameter the body reads
/// itself (`require`'s `value`) keeps its temporary: kotlinc stores it in the first slot after the
/// argument's expansion, whose slots are free again (derived from kotlinc output).
fn feeds_lambda(code: &CodeNode, slot: u32) -> bool {
    code.insns.windows(2).any(|pair| {
        matches!(&pair[0], Insn::Var(op::ALOAD, s) if *s as u32 == slot)
            && matches!(&pair[1], Insn::Method(op::INVOKEINTERFACE, owner, name, _, _)
                if owner.starts_with("kotlin/jvm/functions/Function") && name == "invoke")
    })
}

/// Whether a body hands the function value in `slot` to an anonymous object it makes (`new C; dup;
/// aload slot; invokespecial C.<init>`), whose copy takes the lambda (`copy_captured_lambdas`).
fn handed_to_object(code: &CodeNode, slot: u32) -> bool {
    code.insns.iter().enumerate().any(|(index, insn)| {
        matches!(insn, Insn::Var(op::ALOAD, s) if *s as u32 == slot)
            && code.insns[index + 1..]
                .iter()
                .find(|next| !matches!(next, Insn::Var(..) | Insn::Label(_)))
                .is_some_and(|next| {
                    matches!(next, Insn::Method(op::INVOKESPECIAL, owner, name, _, _)
                        if name == "<init>" && is_anonymous(owner))
                })
    })
}

fn receiver_like_argument(receiver: Option<&Expr<'_>>) -> bool {
    receiver.is_some()
}

/// The load or store instruction of a local of a primitive descriptor, if it is one.
fn primitive_var_opcode(descriptor: &str, load: bool) -> Option<i32> {
    Some(match (descriptor, load) {
        ("I" | "Z" | "C" | "B" | "S", true) => op::ILOAD,
        ("I" | "Z" | "C" | "B" | "S", false) => op::ISTORE,
        ("J", true) => op::LLOAD,
        ("J", false) => op::LSTORE,
        ("F", true) => op::FLOAD,
        ("F", false) => op::FSTORE,
        ("D", true) => op::DLOAD,
        ("D", false) => op::DSTORE,
        _ => return None,
    })
}

/// Whether kotlinc splices the body's `InlineMarker.finallyStart(1)` or `finallyEnd(1)` call at
/// `index` (the `iconst_1` and the call), which is left out of the caller's code.
fn is_finally_marker(insns: &[Insn], index: usize) -> bool {
    matches!(
        (insns.get(index), insns.get(index + 1)),
        (
            Some(Insn::Op(op::ICONST_1)),
            Some(Insn::Method(op::INVOKESTATIC, owner, name, descriptor, _)),
        ) if owner == "kotlin/jvm/internal/InlineMarker"
            && (name == "finallyStart" || name == "finallyEnd")
            && descriptor == "(I)V"
    )
}

/// Whether kotlinc empties the operand stack before inlining a body: the body has exception
/// handlers or a backward jump.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:requiresEmptyStackOnEntry
fn requires_empty_stack(code: &CodeNode) -> bool {
    if !code.handlers.is_empty() {
        return true;
    }
    let mut seen: HashSet<usize> = HashSet::new();
    for insn in &code.insns {
        match insn {
            Insn::Label(label) => {
                seen.insert(*label);
            }
            Insn::Jump(_, target) if seen.contains(target) => return true,
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } if seen.contains(default) || labels.iter().any(|label| seen.contains(label)) => {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// The operand stack of the caller at the end of its code, or `None` when it is not known or holds an
/// object whose constructor has not run yet (a `new` waiting for its arguments).
fn caller_stack(code: &Code<'_>) -> Option<Vec<Kind>> {
    let mut stack: Vec<Kind> = Vec::new();
    // Whether each value is an object that is not initialized yet.
    let mut fresh: Vec<bool> = Vec::new();
    let mut at_label: HashMap<usize, Vec<Kind>> = HashMap::new();
    let mut fresh_at: HashMap<usize, Vec<bool>> = HashMap::new();
    for handler in &code.handlers {
        at_label.insert(handler.handler, vec![Kind::A]);
        fresh_at.insert(handler.handler, vec![false]);
    }
    let mut reachable = true;
    for insn in code.insns() {
        if let Insn::Label(label) = insn {
            // A label that no jump before it reaches stays dead code (after a `goto`): only a
            // recorded jump revives the code after it (derived from kotlinc output, `pvd15s5d`: a
            // dead label after the `goto` of an inlined `mapNotNull` body reset the stack).
            if !reachable && let Some(recorded) = at_label.get(label).cloned() {
                stack = recorded;
                fresh = fresh_at
                    .get(label)
                    .cloned()
                    .unwrap_or_else(|| vec![false; stack.len()]);
                reachable = true;
            }
            continue;
        }
        if !reachable {
            continue;
        }
        // A constructor call initializes the copy of its receiver that `dup` left under it.
        let initializes = match insn {
            Insn::Method(op::INVOKESPECIAL, _, name, descriptor, _) if name == "<init>" => {
                let arguments = signature(descriptor).0.len();
                stack
                    .len()
                    .checked_sub(arguments + 1)
                    .and_then(|index| fresh.get(index).copied())
                    .unwrap_or(false)
            }
            _ => false,
        };
        let duplicated = fresh.last().copied().unwrap_or(false);
        simulate(insn, &mut stack, &mut at_label, &mut reachable).ok()?;
        fresh.truncate(stack.len());
        fresh.resize(stack.len(), false);
        match insn {
            Insn::Type(op::NEW, _) => {
                if let Some(last) = fresh.last_mut() {
                    *last = true;
                }
            }
            Insn::Op(op::DUP) => {
                if let Some(last) = fresh.last_mut() {
                    *last = duplicated;
                }
            }
            _ => {}
        }
        if initializes && let Some(index) = fresh.iter().rposition(|fresh| *fresh) {
            fresh[index] = false;
        }
        match insn {
            Insn::Jump(_, label) => {
                fresh_at.entry(*label).or_insert_with(|| fresh.clone());
            }
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                for label in labels.iter().chain(std::iter::once(default)) {
                    fresh_at.entry(*label).or_insert_with(|| fresh.clone());
                }
            }
            _ => {}
        }
    }
    if fresh.iter().any(|fresh| *fresh) {
        return None;
    }
    Some(stack)
}

/// Whether a library body loads its receiver's slot and returns the value (the receiver is one of the
/// values that the body returns).
fn returns_receiver(code: &CodeNode, receiver_slot: Option<u32>) -> bool {
    let Some(slot) = receiver_slot else {
        return false;
    };
    code.insns.windows(2).any(|pair| {
        matches!(pair[0], Insn::Var(op::ALOAD, loaded) if loaded as u32 == slot)
            && matches!(pair[1], Insn::Op(op::ARETURN))
    }) || code.insns.windows(3).any(|triple| {
        matches!(triple[0], Insn::Var(op::ALOAD, loaded) if loaded as u32 == slot)
            && matches!(triple[1], Insn::Label(_))
            && matches!(triple[2], Insn::Op(op::ARETURN))
    }) || code.insns.windows(2).any(|pair| {
        // `takeIf`: `aload this; goto end` to the `areturn` that the other path's `null` reaches.
        matches!(pair[0], Insn::Var(op::ALOAD, loaded) if loaded as u32 == slot)
            && matches!(&pair[1], Insn::Jump(op::GOTO, target) if returns_at(code, *target))
    })
}

/// Whether the code at a label is the `areturn` of the method (after other labels only).
fn returns_at(code: &CodeNode, label: usize) -> bool {
    code.insns
        .iter()
        .position(|insn| matches!(insn, Insn::Label(found) if *found == label))
        .and_then(|start| {
            code.insns[start..]
                .iter()
                .find(|insn| !matches!(insn, Insn::Label(_)))
        })
        .is_some_and(|insn| matches!(insn, Insn::Op(op::ARETURN)))
}

/// A local of the library method, in the caller: its name, its slot, and its range.
fn inlined_local(
    local: &LocalVariableNode,
    start: usize,
    end: usize,
    new_slot: &impl Fn(u32) -> u16,
    depth: usize,
) -> LocalVariableNode {
    LocalVariableNode {
        name: inlined_name(&local.name, depth),
        descriptor: local.descriptor.clone(),
        signature: local.signature.clone(),
        start,
        end,
        index: i32::from(new_slot(local.index as u32)),
    }
}

/// The lines of a library expansion: the output line of each label of the class's line table, and the
/// virtual line of each output line.
struct LineMap {
    lines_by_label: HashMap<usize, u32>,
    virt_of_line: HashMap<u32, u32>,
}

/// The closing brace of a `Unit` lambda whose body ends with a `try` statement (not a value).
/// Whether a `Unit` lambda's body ends with an assignment (`run { d = 5 }`): kotlinc writes one `nop` after the
/// body and none more before the return of the expansion (experiment, probe `c1m`).
fn lambda_ends_with_assignment(lambda: &Lambda<'_>) -> bool {
    matches!(&*lambda.body, Expr::Block { statements, .. } if matches!(statements.last(), Some(Statement::Expr(Expr::SetLocal { .. }))))
}

fn lambda_unit_end(lambda: &Lambda<'_>) -> Option<u32> {
    if !is_unit_result(lambda) {
        return None;
    }
    match &*lambda.body {
        Expr::Block { end_line, .. } if *end_line != 0 => Some(*end_line),
        _ => None,
    }
}

/// Whether a lambda's value is the result of a call or a constructor call.
/// The closing `}` line of a multi-line braced `if`/`when`/`try` expression at the end of a
/// lambda body (kotlinc emits an inner `nop` on this line inside the lambda's scope).
fn lambda_closing_brace_line(lambda: &Lambda<'_>) -> Option<u32> {
    let last = match &*lambda.body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => return None,
        },
        other => other,
    };
    let inner = match last {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } => operand.as_ref(),
        other => other,
    };
    match inner {
        Expr::When { end_line, .. } | Expr::Try { end_line, .. } => Some(*end_line),
        Expr::If {
            otherwise: Some(otherwise),
            ..
        } => match otherwise.as_ref() {
            Expr::Block { end_line, .. } => Some(*end_line),
            _ => None,
        },
        _ => None,
    }
}

/// The line where a lambda's value ends when the value is a call of an inline function with a
/// lambda (`y.let { .. }`), whose expansion leaves the line to the return.
fn lambda_inline_value_end(lambda: &Lambda<'_>) -> Option<u32> {
    let last = match &*lambda.body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => return None,
        },
        other => other,
    };
    match last {
        // A safe call (`x?.let { }`) writes its line again at its jump over the null path, so the
        // lambda's return has no line of its own (derived from kotlinc output).
        Expr::Call {
            function,
            args,
            line,
            safe: false,
            ..
        } if function.flags.inline => match args.last() {
            Some(Argument::Value(Expr::Lambda(inner))) => match &*inner.body {
                Expr::Block { end_line, .. } if *end_line != 0 => Some(*end_line),
                _ => Some(*line),
            },
            _ => None,
        },
        _ => None,
    }
}

/// The last line of a lambda's value that is a call of an inline function without lambda
/// arguments (`it.trim()`).
fn lambda_inline_call_value_end(lambda: &Lambda<'_>) -> Option<u32> {
    // A callable reference inlined as a lambda has no lines.
    if lambda.from_reference {
        return None;
    }
    let last = match &*lambda.body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => return None,
        },
        other => other,
    };
    match last {
        Expr::Call {
            function,
            args,
            line,
            end_line,
            ..
        } if function.flags.inline
            && !args
                .iter()
                .any(|argument| matches!(argument, Argument::Value(Expr::Lambda(_)))) =>
        {
            Some(if *end_line != 0 { *end_line } else { *line })
        }
        // `Char.code` is an inline getter whose expansion is the receiver alone (`map { it.code }`): kotlinc
        // ends the lambda with the same `nop` as for an inline call without lambdas (derived from kotlinc
        // output, probe `a2` of row 15u43e; the upstream source was not fetched).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            line,
            ..
        } if symbol.name == "code" && code::descriptor(&receiver.ty()).is_ok_and(|d| d == "C") => {
            Some(*line)
        }
        _ => None,
    }
}

/// The last line of a lambda's value that is a call of an inline function with a lambda argument
/// (`x.split(",").filter { }`, `run { }`).
fn lambda_inline_value_end_with_lambdas(lambda: &Lambda<'_>) -> Option<u32> {
    if lambda.from_reference {
        return None;
    }
    let last = match &*lambda.body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => return None,
        },
        other => other,
    };
    match last {
        Expr::Call {
            function,
            args,
            line,
            end_line,
            ..
        } if function.flags.inline
            && args.iter().any(|argument| {
                matches!(
                    argument,
                    Argument::Value(Expr::Lambda(_) | Expr::CallableReference { .. })
                )
            }) =>
        {
            Some(if *end_line != 0 { *end_line } else { *line })
        }
        _ => None,
    }
}

/// The last line of a lambda's value that is a call of a function that is not inline (or a
/// constructor call) spanning lines (`let { xs.joinToString(\n ..) }`).
fn lambda_call_value_end(lambda: &Lambda<'_>) -> Option<u32> {
    let last = match &*lambda.body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => return None,
        },
        other => other,
    };
    match last {
        Expr::Call {
            function,
            line,
            end_line,
            ..
        } if !function.flags.inline && *end_line != 0 && end_line != line => Some(*end_line),
        // An operator call (`listOf(..) +\n child.lines(..)`) ends where its last operand ends
        // (derived from kotlinc output: the `nop` of `flatMap { (k, v) -> .. + .. }` is on it).
        Expr::Call { function, line, .. }
            if !function.flags.inline
                && function.flags.operator
                && code::expr_last_line(last) > *line =>
        {
            Some(code::expr_last_line(last))
        }
        // An infix call (`it.first() to it.map {\n..\n}`) ends where its last operand ends, as an
        // operator call does (derived from kotlinc output, `pvd15s5d`: the `nop` is on the `}` line).
        Expr::Call { function, line, .. }
            if !function.flags.inline
                && function.flags.infix
                && code::expr_last_line(last) > *line =>
        {
            Some(code::expr_last_line(last))
        }
        Expr::New { line, end_line, .. } if *end_line != 0 && end_line != line => Some(*end_line),
        // A SAM constructor (`Callable { .. }`), possibly upcast to the lambda's return type, is an
        // `invokedynamic` that ends where its body's closing brace is, on a `nop` (derived from kotlinc
        // output, `inv15s1a6`: `map { Callable { .. } }`).
        Expr::Lambda(_) | Expr::TypeOp { .. } if sam_constructor_end(last).is_some() => {
            sam_constructor_end(last)
        }
        // A comparison ends where its right operand ends (derived from kotlinc output, `letelvis15s4`).
        Expr::Comparison { left, right, .. } => {
            let last = code::expr_last_line(right);
            (last > code::expr_start_line(left)).then_some(last)
        }
        // An equality ends where its right operand ends, as a comparison does (derived from kotlinc
        // output, `allnop15s8a`: `all { name -> name == other\n.trim() }` has its `nop` on the `.trim()` line).
        Expr::Equality { left, right, .. } => {
            let last = code::expr_last_line(right);
            (last > code::expr_start_line(left)).then_some(last)
        }
        _ => None,
    }
}

/// The closing-brace line of a SAM constructor's lambda (`Callable { .. }`), seen through an upcast
/// of the value; `None` for any other value.
fn sam_constructor_end(value: &Expr<'_>) -> Option<u32> {
    let inner = match value {
        Expr::TypeOp { operand, .. } => operand.as_ref(),
        other => other,
    };
    match inner {
        Expr::Lambda(lambda) if lambda.sam.is_some() => match &*lambda.body {
            Expr::Block { line, end_line, .. } if *end_line != 0 && end_line != line => {
                Some(*end_line)
            }
            _ => None,
        },
        _ => None,
    }
}

/// The first executable source line of a lambda's body (for deciding whether an `@InlineOnly`
/// lambda starts on the same line as its call and therefore gets a fake SMAP line).
fn lambda_first_line(lambda: &Lambda<'_>) -> u32 {
    match &*lambda.body {
        // The components of a destructured parameter (`{ (a, b) -> .. }`, a value of line 0) have
        // no line of their own: the lambda's first line entry is its body's first statement.
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
        // (`firstLine`, the first `LineNumberNode` of the lambda's node).
        Expr::Block {
            statements, line, ..
        } => match statements.iter().find(|statement| {
            !matches!(
                statement,
                Statement::Destructuring {
                    value: Expr::GetLocal { line: 0, .. },
                    ..
                }
            )
        }) {
            Some(Statement::Expr(expr)) => expr.line(),
            Some(Statement::Local { value: Some(v), .. }) => v.line(),
            Some(
                Statement::While { line, .. }
                | Statement::DoWhile { line, .. }
                | Statement::For { line, .. },
            ) => *line,
            _ => *line,
        },
        other => other.line(),
    }
}

fn lambda_ends_with_call(lambda: &Lambda<'_>) -> bool {
    let value = match lambda.body.as_ref() {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(value)) => value,
            _ => return false,
        },
        other => other,
    };
    // A lambda literal is an `invokedynamic` call too (derived from kotlinc output:
    // `ServerFilters$ValidateRequestTracingHeaders`, `.let { { part -> .. } }`).
    matches!(
        value,
        Expr::Call { .. } | Expr::New { .. } | Expr::Lambda { .. }
    )
}

/// Whether a lambda's body throws, so that its value is never pushed.
fn lambda_diverges(lambda: &Lambda<'_>) -> bool {
    code::is_nothing(&lambda.body.ty())
}

/// Whether a lambda's body ends with a call of a function returning `Nothing` (`{ fail("always") }`), which kotlinc
/// follows with `KotlinNothingValueException` (see `code::nothing_value_exception`).
fn lambda_ends_with_nothing(lambda: &Lambda<'_>) -> bool {
    lambda_diverges(lambda)
        && match &*lambda.body {
            Expr::Block { statements, .. } => {
                matches!(statements.last(), Some(Statement::Expr(last)) if code::ends_with_nothing_exception(last))
            }
            body => code::ends_with_nothing_exception(body),
        }
}

/// Whether a lambda's body ends with a `throw` or with an inline call of a function returning `Nothing`
/// (`error("no")`), so that the code after its `invoke` is dead. Such a body gets no `KotlinNothingValueException`;
/// kotlinc writes the call's line again at the handler of the library's `try` (derived from kotlinc output,
/// sweep `s15u22d`: `runCatching { error("no") }`, `line 2: 0` after the lambda's `line 2: 11`).
fn lambda_ends_with_throw(lambda: &Lambda<'_>) -> bool {
    let throws = |last: &Expr<'_>| {
        matches!(last, Expr::Throw { .. })
            || (matches!(last, Expr::Call { .. }) && code::is_nothing(&last.ty()))
    };
    // A `try` whose body ends in a throw (`try { error(..) } finally { .. }` as the lambda's last expression)
    // is the same shape: kotlinc writes the call's line at the library's handler (derived from kotlinc output,
    // sweep `s15u38z`: `runCatching { try { error("inner") } finally { .. } }`, `line 5: 0` after the finally's
    // handler; probe `p2`, `try { error("inner") } catch (e: IllegalStateException) { throw e }`, `line 2: 0`).
    let ends = |last: &Expr<'_>| {
        throws(last)
            || matches!(last, Expr::Try { body, .. } if match &**body {
                Expr::Block { statements, .. } => {
                    matches!(statements.last(), Some(Statement::Expr(inner)) if throws(inner))
                }
                inner => throws(inner),
            })
    };
    lambda_diverges(lambda)
        && match &*lambda.body {
            Expr::Block { statements, .. } => {
                matches!(statements.last(), Some(Statement::Expr(last)) if ends(last))
            }
            body => ends(body),
        }
}

/// The virtual lines of a library expansion: each run of consecutive source lines of the library's
/// file that its code uses gets consecutive virtual lines, from the file's next free line. Returns
/// the virtual line of each line of the class's line table, and the virtual line of each source line.
fn line_runs(
    facades: &Module<'_>,
    file: usize,
    call_line: u32,
    library: &LibraryMethod,
    upto: Option<usize>,
    done: &HashMap<u32, u32>,
    start: usize,
) -> Result<LineMap, String> {
    if library.smap.is_absent() {
        if !done.is_empty() {
            return Ok(LineMap {
                lines_by_label: HashMap::new(),
                virt_of_line: HashMap::new(),
            });
        }
        return fake_lines(facades, file, call_line, library);
    }
    let position: HashMap<usize, usize> = library
        .code
        .insns
        .iter()
        .enumerate()
        .filter_map(|(index, insn)| match insn {
            Insn::Label(label) => Some((*label, index)),
            _ => None,
        })
        .collect();
    let mut lines_by_label = HashMap::new();
    let mut virt_of_line: HashMap<u32, u32> = HashMap::new();
    for (label, output) in &library.code.lines {
        lines_by_label.insert(*label, *output);
        if virt_of_line.contains_key(output) || done.contains_key(output) {
            continue;
        }
        if let (Some(upto), Some(at)) = (upto, position.get(label))
            && *at >= upto
        {
            continue;
        }
        let (file_id, input) = library
            .smap
            .map(*output)
            .ok_or_else(|| format!("line {output} of a library method is not mapped"))?;
        let (name, facade) = library.smap.file(file_id)?;
        let source = facades.source_id(file, name, facade);
        let virt = facades.map_inline_line(file, source, input, call_line, start);
        virt_of_line.insert(*output, virt);
    }
    Ok(LineMap {
        lines_by_label,
        virt_of_line,
    })
}

/// The lines of a library method without a source map: kotlinc maps all of them to one line of its
/// fake file, `kotlin/jvm/internal/FakeKt`, which comes after the file's lines and is the same line
/// for every expansion of the file.
/// The virtual line of the `fake.kt` line 1, which an inlined lambda's marker of an `@InlineOnly` body is on:
/// it is registered in the source map on first use.
fn fake_line(facades: &Module<'_>, file: usize, call_line: u32) -> u32 {
    let source = facades.source_id(file, "fake.kt", "kotlin/jvm/internal/FakeKt");
    // A marker's line is in the source map's own section only: it has no call-site entry (`KotlinDebug`).
    let _ = call_line;
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/SMAPBuilder.kt:SourceMapper.mapSyntheticLineNumber
    facades.map_inline_line(file, source, 1, 0, 0)
}

fn fake_lines(
    facades: &Module<'_>,
    file: usize,
    call_line: u32,
    library: &LibraryMethod,
) -> Result<LineMap, String> {
    let source = facades.source_id(file, "fake.kt", "kotlin/jvm/internal/FakeKt");
    let known = facades
        .ranges(file)
        .iter()
        .find(|range| range.file == source)
        .map(|range| range.virt);
    let (virt, runs) = match known {
        Some(virt) => (virt, Vec::new()),
        None => {
            let virt = facades.next_line(file);
            (
                virt,
                vec![LineRun {
                    source,
                    first: 1,
                    count: 1,
                    virt,
                }],
            )
        }
    };
    facades.commit_runs(file, call_line, &runs);
    Ok(LineMap {
        lines_by_label: library
            .code
            .lines
            .iter()
            .map(|(label, output)| (*label, *output))
            .collect(),
        virt_of_line: library
            .code
            .lines
            .iter()
            .map(|(_, output)| (*output, virt))
            .collect(),
    })
}

/// What the expansion knows about the value a lambda takes: its static type in the caller, the type
/// the call is expected to have, and the library's own slot that holds it, when it is a receiver.
struct LambdaHints<'h> {
    /// The virtual line of the library's `invoke`, which a returning body's `nop` is on.
    invoke_line: Option<u32>,
    source: Option<&'h str>,
    /// The sources of each parameter's value, from the library's loads before `invoke`.
    param_sources: Vec<Option<String>>,
    expected: Option<&'h str>,
    alias: Option<u16>,
    box_in_scope: bool,
    /// Whether the library's function type returns a type parameter, which the library reads as an erased
    /// `Object` (`minOf`'s `selector: (T) -> R`): a primitive value of the lambda is boxed.
    erased_return: bool,
    /// The lambda's erased result is the accumulator of the call (no erased parameter but the lambdas'), which
    /// the library stores in an `Object` local (`reduce`): a primitive result is boxed for that store.
    accumulator: bool,
    /// The line of the call, which a `Unit` body's `nop` is on.
    call_line: Option<u32>,
    /// The virtual line of the `fake.kt` line that an inlined lambda's marker is on, in an `@InlineOnly` body.
    fake_line: Option<u32>,
    /// Whether the enclosing library function is `@InlineOnly`.
    inline_only: bool,
    /// Whether the called library function is an extension (it has a receiver).
    extension: bool,
    /// Whether the lambda's body starts on the call's line (`run { x }` on one line).
    body_same_line: bool,
    /// Whether the library's `invoke` is the first thing its body runs (only loads before it).
    body_start: bool,
    /// For each parameter, a slot of an earlier lambda's frame that kotlinc's `LocalVariablesSorter`
    /// maps its key to again, instead of a new slot.
    reused: Vec<Option<u16>>,
    /// The erasure of the library's declared result of the lambda's function type, when it is a class
    /// (`flatMap`'s `(T) -> Iterable<R>`): the lambda's value is cast to it, not to the lambda's own
    /// result type.
    declared_result: Option<String>,
    /// Whether the call is `Result.fold` with a function value as `onSuccess` (see `fold_of_function_value`): the
    /// lambda's `Result` value is joined with the value of that generic call, so it is boxed (`box-impl`).
    erased_join: bool,
}

/// Whether an inline `let` or `also` receiver is a platform `Int!`/`Long!` value that kotlinc keeps as its wrapper.
fn index0_receiver_is_platform_wrapper(function: &FunctionSymbol, value: &Expr<'_>) -> bool {
    function.flags.inline
        && matches!(function.name.as_str(), "let" | "also")
        && matches!(value.ty(), Type::Flexible(..))
        && code::descriptor(&value.ty()).is_ok_and(|d| d == "I" || d == "J")
}

/// Whether an inline `let`/`also` on a platform `Int!`/`Long!` receiver is one of the shapes measured identical with
/// kotlinc (fixture `platlet15r35aq12`, probes in `target/probe/grid`): a call receiver, with `let` whose body is one
/// `it op const` or a template with one `it`, and `also` with an empty body. Other shapes are refused: kotlinc adds a
/// `checkNotNull` on the parameter when it is read twice or passed as an argument, and returns it bare differently.
fn platform_wrapper_shape_is_identical(
    function: &FunctionSymbol,
    receiver: Option<&Expr<'_>>,
    last: Option<&Passed<'_, '_>>,
    call_discarded: bool,
) -> bool {
    let Some(Expr::Call { .. }) = receiver else {
        return false;
    };
    let Some(Passed::Lambda(lambda)) = last else {
        return false;
    };
    let body: &Expr = match lambda.body.as_ref() {
        Expr::Block { statements, .. } if statements.len() == 1 => match &statements[0] {
            Statement::Expr(value) => value,
            _ => return false,
        },
        other => other,
    };
    match function.name.as_str() {
        "let" => {
            let Some(&parameter) = lambda.parameters.first() else {
                return false;
            };
            let is_it = |expr: &Expr| matches!(expr, Expr::GetLocal { id, .. } if *id == parameter);
            match body {
                Expr::Call {
                    function: operator,
                    dispatch: Some(dispatch),
                    args,
                    ..
                } => {
                    matches!(operator.name.as_str(), "plus" | "minus" | "times")
                        && is_it(dispatch)
                        && matches!(args.as_slice(), [Argument::Value(Expr::Const { .. })])
                }
                Expr::Template { parts, .. } => {
                    parts.iter().filter(|part| is_it(part)).count() == 1
                        && parts
                            .iter()
                            .all(|part| is_it(part) || matches!(part, Expr::Const { .. }))
                }
                _ => false,
            }
        }
        "also" => {
            call_discarded
                && matches!(body, Expr::Block { statements, .. } if statements.is_empty())
        }
        _ => false,
    }
}

/// Inlines a lambda literal whose parameter is on the stack: its parameter is stored in a slot, and
/// the body runs with the marker `$i$a` of the call. The value of the body is boxed unless the
/// library unboxes it right after the call, which is then left out. Returns how many of the following
/// instructions of the library method that unboxing consumed.
fn inline_lambda<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    callee: &str,
    below: &[Kind],
    following: &[Insn],
    hints: LambdaHints<'_>,
) -> Result<usize, String> {
    // The lambda's body is lowered by a codegen of its own, outside the caller's condition.
    let inside_condition = std::mem::take(&mut code.inside_condition);
    let anchor = code.lambda_anchor.take();
    // Its type operators are lowered with a builder of its own, which leaves the caller's position.
    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LowerUtils.kt:IrBuildingTransformer.visitFunction
    let type_op_line = code.type_op_line;
    let also_block = std::mem::take(&mut code.lambda_also);
    // Its classes are created when the call expands it, after the classes of the enclosing body
    // (`InnerClasses` order, `lib.rs:referenced_nested`).
    let consumed = facades.inline_expansion(|| {
        code.lambda_also = also_block;
        inline_lambda_body(code, facades, lambda, callee, below, following, hints)
    });
    code.inside_condition = inside_condition;
    code.lambda_anchor = anchor;
    code.type_op_line = type_op_line;
    code.lambda_also = false;
    consumed
}

#[allow(clippy::too_many_arguments)]
/// A top-level inlined lambda whose body returns from the enclosing function (`?: return null`) keeps its
/// spilled values' slots after it (kotlinc keeps the `map` destination in its slot, so the next top-level
/// spill starts above it, `getorelse15u48dca`): the spill base moves past them for the rest of the method.
/// A body without such a return (`spill15g7b`) frees them. Only inside a library inline (`code.library_depth > 0`).
// Derived from kotlinc output (`getorelse15u48dca`, `spill15g7b`); no upstream rule is cited.
fn keep_top_level_spills(code: &mut Code<'_>, spills: &[(u16, Kind)], spilled_from: usize) {
    if code.library_depth > 0 && code.returns_since(spilled_from) {
        code.spill_depth += spills
            .iter()
            .map(|(_, kind)| if kind.wide() { 2 } else { 1 })
            .sum::<u16>();
    }
}

fn inline_lambda_body<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    callee: &str,
    below: &[Kind],
    following: &[Insn],
    hints: LambdaHints<'_>,
) -> Result<usize, String> {
    let LambdaHints {
        invoke_line,
        source,
        param_sources: hints_param_sources,
        expected,
        alias,
        box_in_scope,
        erased_return,
        accumulator,
        call_line,
        fake_line,
        inline_only,
        extension,
        body_start,
        body_same_line,
        reused,
        declared_result,
        erased_join,
    } = hints;
    // The initializer's own `Unit` inline call is this lambda's expansion when it is the first one lowered
    // (`stored_unit_call`, read here so that the body's lambdas do not take it).
    let stored_unit = std::mem::take(&mut code.stored_unit_call);
    let platform_selector = std::mem::take(&mut code.platform_selector);
    let platform_entry = std::mem::take(&mut code.platform_entry_selector);
    let (parameters, return_type) = lambda::function_types(&lambda.ty)?;
    // The one value of a lambda with a receiver is its receiver, which the body reads as `this`;
    // otherwise each parameter of the lambda is a value of the call.
    let receiver = lambda.receiver.is_some();
    let lambda_parameters: Vec<kt_front::fir::LocalId> = if receiver {
        if !lambda.parameters.is_empty() || parameters.len() != 1 {
            return Err("a lambda with a receiver and other parameters in a library inline function is not lowered yet".to_owned());
        }
        Vec::new()
    } else {
        if lambda.parameters.len() != parameters.len() {
            return Err("a lambda whose parameters do not match its function type in a library inline function is not lowered yet".to_owned());
        }
        lambda.parameters.clone()
    };
    // A platform `Int!`/`Long!` parameter of an inline lambda (the receiver of `let`/`also`, `it` of `compareBy` in a Java
    // generic's argument) is the lambda's wrapper: kotlinc stores it as `Integer` and reads it with `intValue` at each use
    // (derived from kotlinc output, platlet15r35aq12, probe pqjava15u19aa).
    let descriptors = parameters
        .iter()
        .enumerate()
        .map(|(index, ty)| match code::descriptor(ty) {
            Ok(d) if index == 0 && matches!(ty, Type::Flexible(..)) && (d == "I" || d == "J") => {
                Ok(crate::lambda::boxed(&d))
            }
            other => other,
        })
        .collect::<Result<Vec<_>, _>>()?;
    // A primitive receiver is lowered only for `run` (its receiver goes straight into the lambda's slot, see
    // `primitive_let_receiver`); other inline functions with a primitive receiver are refused (row 15u22c6).
    if descriptors.iter().any(|d| !d.starts_with('L'))
        && lambda.receiver.is_some()
        && !matches!(callee, "run" | "with" | "apply")
    {
        return Err(
            "a primitive receiver of an inlined lambda is not lowered yet (row 15u22c6)".to_owned(),
        );
    }
    // A lambda that throws has no value: its result is the call's type when its own type is `Nothing`.
    let diverges = lambda_diverges(lambda);
    let result = match expected {
        Some(expected) if diverges && code::is_nothing(&return_type) => expected.to_owned(),
        _ => code::descriptor(&return_type)?,
    };
    let unit = result == "V"
        || matches!(&return_type, Type::Class { id, .. } if id.internal_name() == "kotlin/Unit");
    let scope = code.open_scope();
    // The slots that the spills of a nested inlined lambda keep end with the outermost inlined lambda.
    let reserved_before = code.reserved.len();
    // The arguments are on the stack in order, so the last one is stored first and takes the lower slot
    // (`fold { acc, s -> }`: `s` is slot 7, `acc` slot 8, as kotlinc numbers them).
    // An unused parameter (`_`) is popped, with no slot nor local (derived from kotlinc output:
    // `fold { acc, _ -> }` numbers `acc` and the marker as if `_` were not there).
    let unused: Vec<bool> = (0..descriptors.len())
        .map(|index| {
            alias.is_none()
                && lambda_parameters
                    .get(index)
                    .is_some_and(|id| code.names.get(id).is_some_and(|name| name == "_"))
        })
        .collect();
    let parameter_slots: Vec<u16> = match alias {
        Some(slot) => vec![slot],
        None => {
            let mut slots: Vec<u16> = descriptors
                .iter()
                .enumerate()
                .rev()
                .map(|(index, descriptor)| {
                    // kotlinc's inliner numbers an unused `_` as a slot too; the method's unused-slot removal
                    // drops it unless a later local uses that number (derived from kotlinc output, probes
                    // `target/probe-15u46bc/p1/P1..P5`: `getOrElse(f()) { _ -> 5L }` is marker slot 3 when a later call stores slot 2).
                    if unused[index] {
                        code.temporary(descriptor)
                    } else if let Some(Some(slot)) = reused.get(index) {
                        *slot
                    } else {
                        code.temporary(descriptor)
                    }
                })
                .collect();
            slots.reverse();
            slots
        }
    };
    code.lambda_parameters_end = parameter_slots
        .iter()
        .zip(&descriptors)
        .filter(|(slot, _)| **slot != u16::MAX)
        .map(|(slot, descriptor)| {
            slot + if matches!(descriptor.as_str(), "J" | "D") {
                2
            } else {
                1
            }
        })
        .max()
        .unwrap_or(0);
    // The values under the lambda are spilled while its body runs, the top first. A top-level lambda's
    // spill slots are set when the method ends, after all its markers (`Code::finish`); in an inlined
    // lambda they take the slots after the parameters, the top first, and the marker comes after
    // them (derived from kotlinc output: `Cookie.attributes`).
    // A lambda in the body of a user inline function is numbered as in the function's copy, which the
    // inliner renumbers by first appearance: a stored value below the lambda takes its slot before the
    // marker (`main`'s `all<Mode>()`, fixture `enumvals15r35ao`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:MethodInliner.doInline
    let top_level = code.marker_scope.is_empty() && code.user_inline_depth == 0;
    // A copy of an inline function's lambda (`$$inlined$`) is regenerated with its marker first;
    // its scope is the function's (`MainKt$parse`), with no lambda number.
    let in_user_lambda = code.marker_scope.last().is_some_and(|scope| {
        scope
            .rsplit('$')
            .next()
            .is_some_and(|tail| !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()))
    });
    // The marker follows the values below the lambda in a user inline body, as in the copy (see above).
    // A lambda passed by name from a user inline function is numbered by its user call, and its marker comes
    // before the values below it (derived from kotlinc output, probe `a`: `$i$a$-pick` in slot 10, the spilled
    // list in slot 11).
    let by_name_lambda = code
        .by_name_lambdas
        .contains_key(&(std::ptr::from_ref(lambda) as usize));
    // A lambda the body calls again (the second selector copy of `sortedBy`'s comparator) keeps its first copy's
    // marker slot, and its spilled values go past that slot, with the marker stored after them. Derived from
    // kotlinc output, row 15u35g2bcaaa: `astore 5` (spill), `iconst_0; istore 4` (marker), LVT `$i$a$-sortedBy` in 4.
    let repeated_marker = if by_name_lambda || top_level || below.is_empty() {
        None
    } else {
        code.lambda_marker_slots
            .get(&(std::ptr::from_ref(lambda) as usize))
            .copied()
    };
    let marker_first = if by_name_lambda {
        true
    } else if repeated_marker.is_some() {
        false
    } else if code.user_inline_depth > 0 && code.marker_scope.is_empty() {
        below.is_empty()
    } else {
        top_level || below.is_empty() || !in_user_lambda
    };
    let mut marker_slot = 0;
    if marker_first {
        marker_slot = code.marker_temporary();
        code.note_marker(marker_slot);
    }
    // The slot of each value under the lambda, from the bottom of the stack up: a top-level lambda's
    // and a marker-first one's are numbered from the bottom up, and in an inlined lambda the top
    // value takes the first free slot.
    // The first copy's marker slot is taken while the values are spilled (the marker itself is stored after them).
    if let Some(slot) = repeated_marker
        && !marker_first
    {
        code.pass_slot(slot);
    }
    let mut slots: Vec<u16> = vec![0; below.len()];
    let placeholder = !top_level && code.body_depth > 0;
    let mut offset = code.spill_depth;
    if top_level {
        for (index, kind) in below.iter().enumerate() {
            slots[index] = offset;
            offset += if kind.wide() { 2 } else { 1 };
        }
    } else if placeholder {
        // Numbered on the lambda's node by `renumber_lambda_bodies`: the slots here take nothing from
        // the frame (the body's locals skip none), and are used only if the body keeps its numbers.
        let mut at = code.next_slot();
        let order: Vec<usize> = if marker_first || repeated_marker.is_some() {
            (0..below.len()).collect()
        } else {
            (0..below.len()).rev().collect()
        };
        for index in order {
            slots[index] = at;
            at += if below[index].wide() { 2 } else { 1 };
        }
    } else if marker_first || repeated_marker.is_some() {
        for (index, kind) in below.iter().enumerate() {
            slots[index] = code.spill_temporary(kind.descriptor());
        }
    } else {
        for (index, kind) in below.iter().enumerate().rev() {
            slots[index] = code.spill_temporary(kind.descriptor());
        }
    }
    // The values from the bottom of the stack up; they are stored top first, and reloaded bottom first.
    let spills: Vec<(u16, Kind)> = slots.into_iter().zip(below.iter().copied()).collect();
    // The offset of each value from the node's `maxLocals`, bottom first, and the width of them all.
    let mut spill_offsets: Vec<u16> = Vec::with_capacity(below.len());
    // Above the spills of `expand` that are live in the node (`LocalVariablesManager`).
    let mut spill_total = code.node_spills_live.last().copied().unwrap_or(0);
    for kind in below.iter() {
        spill_offsets.push(spill_total);
        spill_total += if kind.wide() { 2 } else { 1 };
    }
    if !marker_first {
        marker_slot = match repeated_marker {
            Some(slot) => {
                if let Some(at) = code.reserved.iter().rposition(|&taken| taken == slot) {
                    code.reserved.remove(at);
                }
                slot
            }
            None => code.marker_temporary(),
        };
        code.note_marker(marker_slot);
    }
    if alias.is_none() {
        // The values are on the stack in order, so the last parameter is the top of the stack.
        for (index, descriptor) in descriptors.iter().enumerate().rev() {
            // An unused reference parameter of a copy is not on the stack (its load is left out).
            if code
                .elide_unused_reference
                .get(index)
                .copied()
                .unwrap_or(false)
                && unused[index]
            {
                continue;
            }
            // A primitive parameter arrives boxed, and is unboxed into its slot (an array is a reference).
            if !descriptor.starts_with(['L', '[']) {
                // A primitive that reached the lambda unboxed (the receiver of `x.let { }` on an `Int`)
                // is stored as it is.
                let unboxed = caller_stack(code)
                    .and_then(|stack| stack.last().copied())
                    .is_some_and(|kind| kind != Kind::A);
                if !unboxed {
                    // A boxed value class (`Duration?`) read by a lambda parameter of the class is unboxed with
                    // its `unbox-impl`, not as a `Number` (derived from kotlinc output: `req.maxAge?.let { age > it }`).
                    match parameters.get(index) {
                        Some(kt_front::types::Type::Class {
                            id,
                            nullable: false,
                            ..
                        }) if crate::code::value_class_underlying(id).as_deref()
                            == Some(descriptor.as_str()) =>
                        {
                            // The erased element is cast to the class first (`checkcast ULong; unbox-impl()J`, as
                            // kotlinc reads it from `map { it.toULong() }.sumOf { it.toLong() }`; derived from kotlinc output).
                            code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
                            code.insn(Insn::Method(
                                op::INVOKEVIRTUAL,
                                id.internal_name(),
                                "unbox-impl".to_owned(),
                                format!("(){descriptor}"),
                                false,
                            ));
                        }
                        _ => {
                            crate::lambda::unbox_result(code, descriptor)?;
                        }
                    }
                }
                if unused[index] {
                    // The plain load of the argument goes with it (see below).
                    // The boxing of the argument goes first, then its load; a value that is not a load is popped.
                    code.drop_unused_box();
                    if !code.drop_last_plain_load() {
                        code.op(if matches!(descriptor.as_str(), "J" | "D") {
                            op::POP2
                        } else {
                            op::POP
                        });
                    }
                } else {
                    code.store(descriptor, parameter_slots[index]);
                }
                continue;
            }
            // The element of an array that is the source has its class (`forEach` of a `String[]`).
            let element_of_source = descriptors.len() == 1
                && source
                    .and_then(|source| source.strip_prefix('['))
                    .is_some_and(|element| element == descriptor.as_str());
            let known = (descriptors.len() == 1 && source == Some(descriptor.as_str()))
                || element_of_source
                || hints_param_sources.get(index).and_then(|s| s.as_deref())
                    == Some(descriptor.as_str());
            // A module value class with a reference underlying read by a lambda parameter from an erased element
            // (`xs.forEach { }` over `List<Sku>`): the element is cast to the class and unboxed, as kotlinc does
            // (`checkcast Sku; unbox-impl()Ljava/lang/String;`, derived from kotlinc output, probe `e10a`).
            // A non-null `kotlin.Result` element is stored boxed, so a lambda parameter of `Result` reads it with
            // `checkcast kotlin/Result; unbox-impl` (derived from kotlinc output, `listOf(r).map { it.getOrDefault("d") }`
            // and `count { it.isFailure }`; row 15u39c5a, 15u39c5b).
            // A `kotlin.Result` parameter whose value is not known to be unboxed (a `fold` accumulator is, its initial
            // value is stored unboxed) is read from an erased element, so it is unboxed here.
            if !known
                && parameters.get(index).is_some_and(|parameter| {
                    code::is_module_value_class(parameter) || code::is_non_null_result(parameter)
                })
                && let Some(kt_front::types::Type::Class {
                    id,
                    nullable: false,
                    ..
                }) = parameters.get(index)
                && crate::code::value_class_underlying(id).as_deref() == Some(descriptor.as_str())
                && descriptor.starts_with('L')
            {
                code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    id.internal_name(),
                    "unbox-impl".to_owned(),
                    format!("(){descriptor}"),
                    false,
                ));
            } else if !known
                && let Some(kt_front::types::Type::Class {
                    id, nullable: true, ..
                }) = parameters.get(index)
                && crate::code::value_class_underlying(id).as_deref() == Some(descriptor.as_str())
                && descriptor.starts_with('L')
            {
                // A nullable value class over a reference (`Word?`, underlying `String?`) read from an erased element
                // is cast to the class and unboxed null-safely: `checkcast Word; dup; ifnull; unbox-impl; goto; pop;
                // aconst_null` (derived from kotlinc output, probe `n2`, `listOf<Word?>(..).map { it }`).
                crate::class::nullable_unbox(code, &id.internal_name(), descriptor);
            } else if descriptor != OBJECT && !known {
                // An array is cast by its descriptor, a class by its name.
                let class = if descriptor.starts_with('[') {
                    descriptor.clone()
                } else {
                    descriptor[1..descriptor.len() - 1].to_owned()
                };
                code.insn(Insn::Type(op::CHECKCAST, class));
            }
            // An unused parameter (`_`) is cast all the same, then popped.
            // kotlinc emits no load of it either (`{ _ -> 5L }` with a local or temporary index, probes
            // `target/probe-15u45aba/{e,h,kb}`): the plain load that pushed it goes.
            if unused[index] {
                if !code.drop_last_plain_load() {
                    code.op(op::POP);
                }
                continue;
            }
            code.store(descriptor, parameter_slots[index]);
        }
    }
    // The fake line of the lambda is before the values under it are spilled.
    if !spills.is_empty()
        && let Some(virt) = fake_line
    {
        code.line_forced(virt);
    }
    let spilled_from = code.insn_count();
    for (at, (slot, kind)) in spills.iter().enumerate().rev() {
        if top_level {
            let index = code.insn_count();
            code.store(kind.descriptor(), 0);
            code.spill_sites.push((index, *slot));
        } else {
            let index = code.insn_count();
            code.store(kind.descriptor(), *slot);
            code.inner_spills.push((index, spill_offsets[at]));
        }
    }
    // A zero-parameter `@InlineOnly` body with no receiver (`run { }`) starts with a `nop` on the call's
    // line, before its own line (kotlinc writes `nop` at offset 0 then the body's line at offset 1).
    // Derived from kotlinc output (`probe3`: `b1`, `b2`, and `Mem(run { })`; `also`/`let` have none;
    // `runCatching { }`, whose `try` runs `Result.Companion` before the `invoke`, has none either).
    if inline_only
        && body_start
        && body_same_line
        && lambda_parameters.is_empty()
        && !receiver
        && !extension
        && below.is_empty()
        && spills.is_empty()
        && alias.is_none()
    {
        if let Some(line) = call_line {
            raw_line(code, line);
        }
        code.op(op::NOP);
    }
    let parameter_start = code.here();
    if spills.is_empty()
        && let Some(virt) = fake_line
    {
        code.line_forced(virt);
    }
    code.push_int(0);
    code.store("I", marker_slot);
    let marker_start = code.here();
    // A lambda that the body calls twice (`minOf`'s selector) keeps its marker's name in both copies.
    let lambda_key = std::ptr::from_ref(lambda) as usize;
    // A lambda of a user inline function's parameter passed by name is numbered by that call's marker, and named
    // after the user function (`$i$a$-pick-MainKt$main$1` for `xs.map(f)` in `pick`; derived from kotlinc output, probe `a`).
    let by_name = code.by_name_lambdas.get(&lambda_key).cloned();
    let marker_suffix = match code.lambda_markers.get(&lambda_key) {
        Some(suffix) => suffix.clone(),
        None => {
            let (suffix, _) = match &by_name {
                Some((pending, _)) => code.number_marker(pending),
                None => code.next_marker_for(lambda.local_number),
            };
            code.lambda_markers.insert(lambda_key, suffix.clone());
            if lambda.from_reference {
                code.reference_markers.push(lambda_key);
            }
            suffix
        }
    };
    let marker_callee = by_name.map_or_else(|| callee.to_owned(), |(_, user)| user);
    let marker = format!("$i$a$-{marker_callee}-{marker_suffix}");
    // The marker's variable is declared first, so that it ends before the parameter, as kotlinc's
    // table lists them.
    code.name_local(&marker, "I", marker_slot, marker_start);
    code.lambda_marker_slots
        .entry(std::ptr::from_ref(lambda) as usize)
        .or_insert(marker_slot);
    let outer_receiver = code.receiver;
    let outer_receiver_key = code.receiver_key;
    // A lambda inlined inside another inlined lambda is numbered in that lambda's scope
    // (`match$lambda$0$1`), as kotlinc names the lambdas it inlines.
    // A lambda the body calls again (`minByOrNull`'s selector, called for the first element and in the loop) is
    // numbered once: the second copy reuses the first one's name. Derived from kotlinc output, probe `pb` of row
    // 15u35g2bcaa (`listOf(3, 1).minByOrNull { it }`, then `mapValues { l.sortedBy { } }` is `$lambda$1`, not `$lambda$2`).
    let base = if let Some(base) = code.lambda_bases.get(&lambda_key) {
        base.clone()
    } else {
        let base = if let Some((outer, count)) = code.lambda_scope.last_mut() {
            *count += 1;
            format!("{outer}${}", *count - 1)
        } else if code.is_lambda {
            let index = code.next_lambda_index(facades);
            format!("{}${index}", code.function_name)
        } else {
            let index = code.next_lambda_index(facades);
            format!("{}$lambda${index}", code.function_name)
        };
        code.lambda_bases.insert(lambda_key, base.clone());
        base
    };
    if receiver {
        code.name_local(
            // kotlinc escapes every `$` of the enclosing lambda/function base name as `_u24`.
            &format!("$this${}", base.replace('$', "_u24")),
            &descriptors[0],
            parameter_slots[0],
            parameter_start,
        );
        code.outer_receivers
            .push((outer_receiver, outer_receiver_key));
        code.receiver = Some(parameter_slots[0]);
        code.receiver_key = Some(lambda.key);
    } else {
        // A parameter of a lambda inlined in an expansion of an inline function is named with its `$iv`s.
        // A lambda passed by name is the caller's: its parameters are named by the caller's frame (`it`), with no `$iv`.
        let caller_names = code.frames.last().map(|frame| frame.names.clone());
        for id in &lambda_parameters {
            if by_name_lambda {
                if let Some(name) = caller_names
                    .as_ref()
                    .and_then(|names| names.get(id))
                    .cloned()
                {
                    code.names.insert(*id, name);
                }
                continue;
            }
            if let Some(name) = code.names.get(id).cloned() {
                code.names
                    .insert(*id, format!("{name}{}", "$iv".repeat(code.frames.len())));
            }
        }
        for (index, id) in lambda_parameters.iter().enumerate() {
            if unused.get(index).copied().unwrap_or(false) {
                continue;
            }
            code.declare_at(
                *id,
                &descriptors[index],
                parameter_slots[index],
                parameter_start,
            );
            // A value class over a primitive that is the platform element of a `Map.keys` receiver (see
            // `platform_keys_receiver`): its reads are checked (`Code::platform_value_locals`).
            if platform_selector
                && index == 0
                && matches!(parameters.first(), Some(kt_front::types::Type::Class { id: class_id, nullable: false, .. })
                    if crate::code::value_class_underlying(class_id).as_deref() == Some(descriptors[0].as_str()))
            {
                code.platform_value_locals.insert(*id);
            }
            // The entry of a Java map's `entries` (`platform_entries_receiver`) is a platform value.
            if platform_entry && index == 0 {
                code.platform_entry_locals.insert(*id);
            }
        }
    }
    let outer_reference = std::mem::replace(&mut code.in_reference, lambda.from_reference);
    let outer_local = code.marker_local.take();
    code.marker_scope
        .push(marker_suffix.trim_end_matches("$iv").to_owned());
    code.lambda_scope.push((base, 0));
    // The receiver of a lambda is named after the inline function that takes it (`$this_run`).
    let outer_callee = receiver.then(|| std::mem::replace(&mut code.callee, callee.to_owned()));
    let returns_before = code.returns;
    // A `return@label` of the lambda jumps to the end of its value; a `Unit` lambda's, past the
    // `nop` its body ends with (below).
    let lambda_return = code.new_label();
    let lambda_result = if unit {
        "V".to_owned()
    } else {
        code::descriptor(&lambda.return_type).unwrap_or_else(|_| OBJECT.to_owned())
    };
    code.lambda_returns.push((
        lambda.key,
        lambda_return,
        lambda_result,
        false,
        code.try_frames.len(),
    ));
    let body_start = code.here();
    let body_base = code.next_slot();
    code.body_depth += 1;
    let stack_base = caller_stack(code).map_or(usize::MAX, |stack| stack.len());
    code.body_stack_bases.push(stack_base);
    code.inline_body_slots.push(body_base);
    code.node_spills_live.push(0);
    facades.begin_lambda_scope(code.file);
    code.inline_lambda_depth += 1;
    // A lambda passed by name keeps its lines: they are the caller's, and map to themselves (derived from kotlinc
    // output, probe `a`: `line 4: 102` and no source entry for the body's line 4).
    let outer_body_lines = if by_name_lambda {
        code.body_lines.take()
    } else {
        None
    };
    let pushed = lambda_value(code, facades, lambda, declared_result.as_deref());
    if by_name_lambda {
        code.body_lines = outer_body_lines;
    }
    let loop_tail = std::mem::take(&mut code.loop_tail_unit);
    code.inline_lambda_depth -= 1;
    let start = *code
        .smap_start
        .get_or_insert_with(|| facades.ranges(code.file).len());
    facades.end_lambda_scope(code.file, start, code.line_entries_mut());
    code.body_depth -= 1;
    code.body_stack_bases.pop();
    code.inline_body_slots.pop();
    code.node_spills_live.pop();
    let body_end = code.here();
    code.renumber_regions
        .push((body_start, body_end, body_base));
    let mut unit_return = None;
    if let Some((_, _, _, true, _)) = code.lambda_returns.pop() {
        if unit {
            unit_return = Some(lambda_return);
        } else {
            code.mark(lambda_return);
        }
    }
    // A lambda body that returns from the function does not add the lambda's own end `nop`, as kotlinc has it.
    // One that returns only on a branch (`forEach { if (c) return it }`) ends as any other body
    // (derived from kotlinc output).
    let branch_returns = code.returns != returns_before && !diverges;
    let returns = code.returns != returns_before && diverges;
    if let Some(outer) = outer_callee {
        code.callee = outer;
    }
    code.lambda_scope.pop();
    code.marker_scope.pop();
    code.marker_local = outer_local;
    code.in_reference = outer_reference;
    if receiver {
        code.outer_receivers.pop();
        code.receiver_key = outer_receiver_key;
    }
    code.receiver = outer_receiver;
    let pushed = pushed?;
    // A body that is a call of a function returning `Nothing` (`fail("always")`) is discarded and followed by kotlinc's
    // `KotlinNothingValueException`, which ends the path, so the code after the inlined call is dead (derived from
    // kotlinc output, sweep `d12` line 63: `runCatching<Nothing> { fail(..) }` is `invokestatic fail; pop; new
    // KotlinNothingValueException; dup; invokespecial; athrow`, then the handler).
    let nothing_body = lambda_ends_with_nothing(lambda);
    if nothing_body {
        code::discard(code, &pushed);
        code::nothing_value_exception(code);
    }
    let pushed = if diverges && (pushed == "V" || nothing_body) {
        result.clone()
    } else {
        pushed
    };
    let mut result_temp: Option<(u16, String)> = None;
    // Whether the lambda leaves a value on the stack (a `Unit` lambda whose value the library
    // pops leaves none).
    let mut leaves_value = true;
    let mut deferred_unit = false;
    let mut dropped_unit = false;
    // A stored `Unit` inline call's two `nop`s, whose `Unit` is marked with the call's line before it.
    let mut stored_nops = false;
    let consumed = if unit {
        // A `Unit` lambda's value is dropped. The library pops the `Unit` that its call returns,
        // and otherwise the `Unit` object is pushed.
        let lambda_end = match &*lambda.body {
            Expr::Block { end_line, .. } => Some(*end_line),
            _ => None,
        };
        // A value coerced to `Unit` (`forEach { x -> ys.map { .. } }`, `apply { xs.fold(..) }`) is
        // dropped with no line: the line an expansion wrote after it is the lambda's return's, which
        // marks it again (derived from kotlinc output).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
        if (!inline_only || pushed == "V")
            && std::mem::take(&mut code.line_after_expansion)
            && let Some(last) = code.last_line()
        {
            code.drop_line_at_end(last);
            code.line_reset_at = Some(code.line_count());
        }
        let popped_value = match pushed.as_str() {
            "V" => code.last_real_is_pop(),
            // The `Unit` object a body ends with (`{ }`) is not pushed and popped: kotlinc's
            // pop-backward propagation drops the pair.
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/PopBackwardPropagationTransformer.kt:transform
            "Lkotlin/Unit;" if code.drop_last_unit_push() => {
                dropped_unit = true;
                true
            }
            "J" | "D" => {
                code.op(op::POP2);
                true
            }
            _ => {
                code.op(op::POP);
                true
            }
        };
        // A `Unit` inline call stored in a local (`val r = run { Unit }`): its body's `nop` and a second one
        // on the call's line come before the `Unit` that the store takes (derived from kotlinc output, probes
        // `r19q5b1`, `p3`: `iconst_0; istore_1; nop; nop; getstatic Unit; astore_0`).
        if inline_only
            && (dropped_unit || pushed == "V")
            && !returns
            && stored_unit
            && !matches!(following.first(), Some(Insn::Op(op::POP)))
        {
            if let Some(line) = lambda_end.or(call_line) {
                raw_line(code, line);
            }
            code.op(op::NOP);
            // The body's locals end before the second `nop`, as kotlinc's do.
            let body_end = code.scope_body_end();
            code.close_lambda_scope(scope, body_end, parameter_start);
            if let Some(line) = call_line {
                raw_line(code, line);
            }
            code.op(op::NOP);
            stored_nops = true;
            code.stored_unit_pushed = true;
        } else if inline_only
            && dropped_unit
            && !returns
            && matches!(following.first(), Some(Insn::Op(op::POP)))
        {
            // The pair `getstatic Unit; pop` becomes a `nop` on the lambda's line.
            if let Some(line) = lambda_end.or(call_line) {
                raw_line(code, line);
            }
            code.op(op::NOP);
        } else if inline_only {
            if !returns {
                if popped_value {
                    // A multi-line `@InlineOnly` `Unit` lambda whose body ended in `pop` (e.g.
                    // `apply { fn(this) }` spanning lines) emits a `nop` on its closing `}` line;
                    // a single-line one (`apply { fn(this) }`) emits no `nop`.
                    // A body whose last statement is an inline call without lambdas (`it[k] = v`, the inline
                    // `set`) resets kotlinc's mark, so the lambda's end `nop` is written on its line too
                    // (derived from kotlinc output, probes `p1` `b`, `c`, `g` and fixture `also15u48ba`).
                    if let Some(end_line) = lambda_end
                        && (Some(end_line) != call_line
                            || (lambda_inline_call_value_end(lambda).is_some()
                                && matches!(following.first(), Some(Insn::Op(op::POP)))
                                && code.line_reset_at == Some(code.line_count())))
                    {
                        raw_line(code, end_line);
                        code.op(op::NOP);
                    }
                } else {
                    // A void call (`println(this)`) inside `@InlineOnly` `apply`/`also` emits one
                    // `nop` on the closing `}` (or call) line, with no follow-up `unit_nop_pending`.
                    // A `Unit` the library keeps (`use { it.mark(1) }` stores it) emits none.
                    // kotlinc's mark is deduplicated: a body that ends on the closing line after a
                    // plain call (`also { g(1) }`) emits no `nop`; an inline call (`println`) resets it.
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
                    if matches!(following.first(), Some(Insn::Op(op::POP))) {
                        let line = lambda_end.or(call_line);
                        if line.is_none_or(|line| {
                            code.line_reset_at == Some(code.line_count())
                                || code.last_line() != Some(line)
                        }) {
                            if let Some(line) = line {
                                raw_line(code, line);
                            }
                            code.op(op::NOP);
                        }
                    }
                }
            }
        } else if pushed == "V" || popped_value {
            // The lambda's return is marked on its closing line (kotlinc's mark is deduplicated, and
            // an inline call in the body resets it), on a `nop`; the library's line follows on a
            // `nop` of its own (`unit_nop_pending`).
            // A body that returns ends its scope before the `nop`, which follows the scope's end.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
            // After a branch's `return` the mark is not reset: the return marked its line
            // (`forEach { if (pick(it)) return it }` on one line has no `nop`).
            // Such a lambda's end is in the lines of the body it is written in (a source inline
            // function's, mapped).
            // In a copy of a library class, the body's lines are the copy's virtual lines (`line_map`), and
            // so is its end (derived from kotlinc output: `observable`'s copy, `}` on line 75).
            let in_copy = code.line_map.is_some();
            let end = lambda_end.or(call_line).map(|line| {
                if branch_returns || in_copy {
                    code.map_line(line)
                } else {
                    line
                }
            });
            // A reference inlined as a lambda (`forEach(::println)`) writes no end `nop` of its own: kotlinc has one
            // `nop` on the loop's line, which the library's pending `nop` gives (derived from kotlinc output, probe `a1`).
            if !returns
                && !lambda.from_reference
                && let Some(line) = end
                && ((code.line_reset_at == Some(code.line_count()) && !branch_returns)
                    || code.last_line() != Some(line))
            {
                raw_line(code, line);
                code.op(op::NOP);
            }
            code.unit_nop_pending = !returns;
        }
        // The `return@label`s jump past the body's last `nop`, to what the library does after the
        // `invoke` (kotlinc's `endLabel` follows the lambda's final return).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
        if let Some(label) = unit_return {
            code.mark(label);
        }
        let popped = matches!(following.first(), Some(Insn::Op(op::POP)));
        // A `Unit` lambda whose value is discarded, returned straight after its `invoke` (`let`), leaves
        // no value: kotlinc does not load the `Unit`.
        let discarded_unit = code.lambda_discarded
            && is_unit_result(lambda)
            && matches!(following.first(), Some(Insn::Op(op::ARETURN)));
        let popped = popped || discarded_unit;
        // Only a lambda with a receiver whose value is popped is measured (`buildString { for .. }`, `apply { while .. }`);
        // `run { for .. }` as a statement and a returned value are not (probes `p6`, `p7`): refused.
        if loop_tail && (!popped || lambda.receiver.is_none()) {
            return Err(
                "a lambda whose last statement is a loop, and whose value is used, is not lowered yet (rows 15u35f2, 15u35f3)"
                    .to_owned(),
            );
        }
        leaves_value = !popped;
        // The body's locals end where the `Unit` value is pushed (`use { it.mark(1) }`), before it.
        if !discarded_unit {
            let body_end = code.scope_body_end();
            code.close_lambda_scope(scope, body_end, parameter_start);
            if top_level {
                keep_top_level_spills(code, &spills, spilled_from);
            } else if !placeholder && code.library_depth > 0 {
                for (slot, kind) in &spills {
                    code.reserve_spilled(*slot, if kind.wide() { 2 } else { 1 });
                }
            }
        }
        // Over one spilled value, the `Unit` value is pushed after its reload (a constant needs no
        // temporary nor `swap`).
        deferred_unit = !popped && spills.len() == 1 && result_temp.is_none();
        if !popped && !deferred_unit {
            if stored_nops && let Some(line) = call_line {
                raw_line(code, line);
            }
            code.insn(Insn::Field(
                op::GETSTATIC,
                "kotlin/Unit".to_owned(),
                "INSTANCE".to_owned(),
                "Lkotlin/Unit;".to_owned(),
            ));
        }
        // A discarded `Unit` returned straight after `invoke` leaves two `nop`s on the call's line
        // (the body's end and the return), as kotlinc writes them; its locals end after them.
        if discarded_unit {
            // A body that ends with a `try` statement ends on the lambda's closing `}` line, not the
            // call's (`with(x) { try { .. } catch .. finally { .. } }`, derived from kotlinc output,
            // `handlelines15s7h`).
            // A body that ends with an assignment has its locals end before its one `nop` (derived from
            // kotlinc output, probes `c6`, `c1a`: `$i$a$-run` is `iload; iadd; istore` only).
            // A multi-line body ends on its closing `}` line: its `nop` is inside the locals, and the call's
            // line gets the second one after them (derived from kotlinc output, probes `h2`, `h2b`).
            let assignment = lambda_ends_with_assignment(lambda)
                && lambda_unit_end(lambda).is_none_or(|end| Some(end) == call_line);
            if assignment {
                let body_end = code.scope_body_end();
                code.close_lambda_scope(scope, body_end, parameter_start);
            }
            if let Some(line) = lambda_unit_end(lambda).or(call_line) {
                raw_line(code, line);
            }
            code.op(op::NOP);
            // The locals end before the second `nop`, which has the call's line again, and the return
            // (`goto`) too.
            if !assignment {
                let body_end = code.scope_body_end();
                code.close_lambda_scope(scope, body_end, parameter_start);
                if let Some(line) = call_line {
                    raw_line(code, line);
                }
                code.op(op::NOP);
            }
            code.trailing_unit_line = call_line;
        }
        if top_level {
            code.reserved.truncate(reserved_before);
        }
        if returns {
            if let Some(line) = invoke_line {
                raw_line(code, line);
            }
            code.op(op::NOP);
        }
        usize::from(popped)
    } else if pushed == "V" && code.lambda_discarded {
        // A value-less body whose value is discarded (`run { x++ }` as a statement): no value is loaded, as kotlinc
        // has none, and the statement pops none (row 15r44c).
        code.no_value_expansion = true;
        // The body's locals end where its value would be (before the lambda's `nop`), as kotlinc's do.
        let body_end = code.scope_body_end();
        code.close_lambda_scope(scope, body_end, parameter_start);
        0
    } else {
        // A reference of another type (a generic getter's `Object`) is cast to the result. A primitive
        // result read from an `Object` (`let`'s `R` is `Int`, `it.second`) is unboxed through `Number`, as
        // kotlinc has it (derived from kotlinc output, `pairsafe15s1k`: `getSecond; checkcast Number; intValue`).
        if pushed == "Ljava/lang/Object;"
            && matches!(result.as_str(), "I" | "Z" | "C" | "J" | "D" | "F")
        {
            crate::lambda::unbox_result(code, &result)?;
        } else if declared_result.as_deref() != Some(pushed.as_str()) {
            crate::lambda::checkcast_result(code, &pushed, &result)?;
        }
        // The library's cast of an erased return, written after the lambda's scope (see `cast_in_scope` below).
        let mut deferred_cast: Option<(u32, Insn)> = None;
        let mut consumed = match unboxing(&result, following) {
            Some(()) => 2,
            None => 0,
        };
        // A primitive value that a copy of a library class returns is boxed in the lambda's scope, as
        // kotlinc's table of the copy ends the body after the box.
        // An erased return (`erased_return`) is boxed even when the call is expected as the primitive.
        // The library reads an erased return's value as a reference when it casts it (`minOf`'s `checkcast
        // Comparable`); a body that returns it as it is (`let`) gets the primitive.
        // An erased return that is stored in an `Object` local (`reduce`'s accumulator) is boxed too.
        let accumulated = erased_return
            && accumulator
            && matches!(following.first(), Some(Insn::Var(op::ASTORE, _)));
        let read_erased = erased_return
            && matches!(following.first(), Some(Insn::Type(op::CHECKCAST, _)))
            || accumulated;
        if accumulated && !result.starts_with('L') {
            code.lambda_erased_box = true;
        }
        let boxes = consumed == 0
            && !result.starts_with('L')
            && (expected != Some(result.as_str()) || read_erased);
        // A `kotlin.Result` value passed to the generic `T` of `Result.constructor-impl` is boxed by its
        // `box-impl` first (`runCatching { h() }` is a `Result<Result<Int>>`: kotlinc writes `invokestatic
        // Result.box-impl` before the outer `constructor-impl`). The same lambda's value returned as `R`
        // (`run { h() }`) is not boxed. Derived from kotlinc output (probes `target/s22/m3.kt`, `m7.kt`).
        // A `Result` value that `map` adds to its destination list is boxed too (`listOf(s).map { tokenize(it) }`:
        // `Result.box-impl; aload; swap; Collection.add`; derived from kotlinc output, probe `rm`, row 15u39c6).
        let into_generic = matches!(
            following.first(),
            Some(Insn::Method(op::INVOKESTATIC, owner, name, _, _))
                if owner == "kotlin/Result" && name == "constructor-impl"
        ) || following.iter().take(4).any(|insn| {
            matches!(insn, Insn::Method(op::INVOKEINTERFACE, _, name, desc, _)
                if name == "add" && desc == "(Ljava/lang/Object;)Z")
        });
        // A module value class with a reference underlying returned as `R` (`map { it }` over `List<Sku>`, `let { it }`)
        // is boxed by its `box-impl` where the value leaves the lambda as an `Object` (derived from kotlinc output,
        // probe `e10a`: `aload; box-impl; astore` for `let`, `box-impl; invokeinterface add` for `map`).
        let value_result = consumed == 0
            && result.starts_with('L')
            && code::is_module_value_class(&return_type)
            && matches!(&return_type, Type::Class { id, .. }
                if code::value_class_underlying(id).as_deref() == Some(result.as_str()));
        // The `Result` of a `fold` whose `onSuccess` is a function value is boxed where it joins that value (`box-impl`).
        let erased_join_box = erased_join
            && consumed == 0
            && result == "Ljava/lang/Object;"
            && code::is_non_null_result(&return_type);
        let boxes = boxes
            || value_result
            || erased_join_box
            || consumed == 0
                && into_generic
                && result == "Ljava/lang/Object;"
                && matches!(&return_type, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Result");
        // A value class result is boxed by its `box-impl`, as kotlinc boxes it (`map { it.toUInt() }`).
        if boxes && box_in_scope {
            code::box_checked(code, &result, &return_type);
        }
        // The library's cast of the `invoke` result (`checkcast Iterable` of `flatMap`'s transform) is
        // in the lambda's scope, before the library marks its line again (derived from kotlinc output:
        // the lambda's locals of `flatMap { it.split(..) }` end after the cast).
        let mut cast_in_scope = false;
        if consumed == 0
            && !inline_only
            && result.starts_with(['L', '['])
            && let Some(cast @ Insn::Type(op::CHECKCAST, _)) = following.first()
        {
            // An `@InlineOnly` expansion's optional end `nop` right before the cast is dropped: its
            // line goes to the cast, as kotlinc's locals of the expansion end before that line
            // (derived from kotlinc output: `.run { .. map { } }` as a `flatMap` lambda's value).
            code.drop_expansion_end_nop();
            // A cast to the class the lambda's value already has is left out (`associate { k to v }`
            // returns a `Pair`, and kotlinc has no `checkcast Pair`; derived from kotlinc output,
            // `safechain15s4`).
            let same_class = matches!(cast, Insn::Type(_, class) if pushed == format!("L{class};"));
            if !same_class {
                // An erased return read as a reference (`maxByOrNull`'s `R`: `checkcast Comparable`) is cast after
                // the lambda's scope ends, on the library's line of the `invoke`, as kotlinc writes it: the cast
                // is the first instruction after the scope (derived from kotlinc output, fixture `maxby15u45b4a`:
                // `line 19: 70` at the `checkcast`, the inlined `it` ends at 70).
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
                match invoke_line {
                    Some(line) if read_erased => deferred_cast = Some((line, cast.clone())),
                    _ => code.insn(cast.clone()),
                }
                cast_in_scope = true;
            }
            consumed = 1;
        }
        // When an `@InlineOnly` lambda's value ends with a multi-line braced `if`/`when`/`try`,
        // kotlinc emits a `nop` on that expression's closing `}` line inside the lambda's scope.
        // The lambda's return is on the line where its value ends, written again after an inline
        // call (whose expansion leaves no last line), and becomes a `nop` that the cleanup keeps
        // when nothing else is on that line (`MethodInliner.processReturns`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
        code.lambda_return_line = false;
        code.lambda_value_nop = false;
        if inline_only {
            if let Some(end_line) = lambda_closing_brace_line(lambda) {
                code.line(end_line);
                code.op(op::NOP);
            } else if let Some(end_line) = lambda_inline_value_end(lambda) {
                // The inner call's line written after its expansion marks nothing when the return
                // follows at once: kotlinc's next mark is the return's.
                let value_line = match &*lambda.body {
                    Expr::Block { statements, .. } => match statements.last() {
                        Some(Statement::Expr(value)) => value.line(),
                        _ => 0,
                    },
                    other => other.line(),
                };
                if value_line != 0 && value_line != end_line {
                    code.drop_line_at_end(value_line);
                }
                raw_line(code, end_line);
                code.optional_nop();
                code.lambda_return_line = true;
            } else if let Some(end_line) = lambda_inline_call_value_end(lambda)
                && !code.ends_with_nop()
                && (code.line_reset_at == Some(code.line_count()) || code.line_is_at_end())
            {
                // A value that is an inline call without lambdas (`it.trim()`) left no last line:
                // the lambda's `return` marks its line again, on a `nop` in the lambda's scope
                // (derived from kotlinc output); a cast result has its line written already.
                if !code.line_is_at_end() {
                    raw_line(code, end_line);
                }
                code.optional_nop();
                code.lambda_return_line = true;
                code.lambda_value_nop = true;
            } else if let Some(end_line) = lambda_call_value_end(lambda)
                && code.last_line() != Some(end_line)
            {
                // A value that is a call spanning lines returns on its last line, unless that line
                // is marked last already (kotlinc's return mark is deduplicated).
                raw_line(code, end_line);
                code.optional_nop();
            }
        } else if let Some(end_line) = lambda_closing_brace_line(lambda) {
            // A value that is a multi-line braced `when`/`if`/`try` ends on its closing `}` line, with
            // a `nop`, in a body with locals of its own too (`flatMap { when (h) { .. } }`).
            code.line(end_line);
            code.op(op::NOP);
        } else if let Some(end_line) = lambda_call_value_end(lambda)
            && code.last_line() != Some(end_line)
        {
            // A value that is a call spanning lines returns on its last line, in a function's body too
            // (`fold { r, n -> r.f(\n n,\n g\n) }`), on a `nop`.
            raw_line(code, end_line);
            code.optional_nop();
        } else if let Some(end_line) = lambda_inline_value_end_with_lambdas(lambda)
            && (cast_in_scope || !matches!(following.first(), Some(Insn::Op(op::POP))))
            && (code.line_reset_at == Some(code.line_count())
                || code.last_line() != Some(end_line)
                || code.line_is_at_end())
        {
            // A value that is an inline call with lambdas (`flatMap { x.split(..).filter { } }`)
            // returns on its last line after the library's cast of the result, on a `nop`: the
            // expansion's own `nop` is before the cast (derived from kotlinc output). With no cast
            // (`map { x -> ys.map { .. } }`), the return's `nop` follows the expansion's.
            raw_line(code, end_line);
            code.optional_nop();
        } else if let Some(end_line) = lambda_inline_value_end_with_lambdas(lambda)
            && consumed == 0
            && code.line_reset_at == Some(code.line_count())
        {
            // A value that is an inline call with lambdas (`mapValues { it.value.map { .. } }`) left
            // no last line: the lambda's `return` marks the value's line again, on a `nop` after the
            // expansion's own (derived from kotlinc output: `WebFormKt.formParametersFrom`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
            raw_line(code, end_line);
            code.optional_nop();
        } else if let Some(end_line) = lambda_inline_call_value_end(lambda) {
            // A lambda of a function with a body of its own whose value is an inline call without
            // lambdas (`map { it.trim() }`) returns on the value's last line: the expansion reset
            // kotlinc's last line, so the return marks it again, on a `nop` (`processReturns`).
            if !code.ends_with_nop()
                && (code.line_reset_at == Some(code.line_count())
                    || code.last_line() != Some(end_line)
                    || code.line_is_at_end())
            {
                // In a copy of a library's method the value's line is the copy's mapped line (`4132`).
                // A lambda literal written in a user inline body (`getOrPut { mutableListOf() }` in `Bus.subscribe`, copied
                // into `main`: `line 16`, not the body's raw `line 5`) maps through the body's lines, as its own line does.
                // Derived from kotlinc output: probes p5, p6 (`P5Kt` main), sweep `a31` (`line 22` extra entries).
                let mapped = if code.line_map.is_some() || code.body_lines.is_some() {
                    code.map_line(end_line)
                } else {
                    end_line
                };
                raw_line(code, mapped);
                code.optional_nop();
            }
        }
        let body_end = code.scope_body_end();
        code.close_lambda_scope(scope, body_end, parameter_start);
        if let Some((line, cast)) = deferred_cast.take() {
            raw_line(code, line);
            code.insn(cast);
        }
        if top_level {
            keep_top_level_spills(code, &spills, spilled_from);
        } else if !placeholder && code.library_depth > 0 {
            for (slot, kind) in &spills {
                code.reserve_spilled(*slot, if kind.wide() { 2 } else { 1 });
            }
        }
        if boxes && !box_in_scope {
            code::box_checked(code, &result, &return_type);
        }
        // The result is kept in a slot while the spilled values are reloaded, as kotlinc restores
        // the stack (`restoreStackWithReturnValue`); only a reference over one value becomes a
        // `swap` (the temporary-value elimination's `astore t; aload x; aload t`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/StackTransformationUtils.kt:restoreStackWithReturnValue
        let result_reference = (if boxes {
            crate::lambda::boxed(&result)
        } else {
            result.clone()
        })
        .starts_with(['L', '[']);
        // A primitive spilled value (`iload x`) is no such pattern either (derived from kotlinc output,
        // `ParserKt.parseStatus`: `astore 8; iload 7; aload 8`).
        let spilled_reference = spills.iter().all(|(_, kind)| matches!(kind, Kind::A));
        if spills.len() >= 2 || (!spills.is_empty() && (!result_reference || !spilled_reference)) {
            let descriptor = if boxes {
                crate::lambda::boxed(&result)
            } else {
                result.clone()
            };
            let slot = if top_level {
                let width: u16 = code.spill_depth
                    + spills
                        .iter()
                        .map(|(_, kind)| if kind.wide() { 2 } else { 1 })
                        .sum::<u16>();
                let index = code.insn_count();
                code.store(&descriptor, 0);
                code.spill_sites.push((index, width));
                width
            } else {
                let end = spills
                    .iter()
                    .map(|(slot, kind)| slot + if kind.wide() { 2 } else { 1 })
                    .max()
                    .unwrap_or(0)
                    .max(marker_slot + 1);
                let index = code.insn_count();
                code.store(&descriptor, end);
                if placeholder {
                    // `createReturnValueVariable`: the first slot above the live spill handles of the node.
                    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/LocalVariablesManager.kt:createReturnValueVariable
                    code.inner_spills.push((index, spill_total));
                }
                end
            };
            result_temp = Some((slot, descriptor));
        }
        consumed
    };
    // With one spilled value the result is on top, and the value goes back under it with a `swap`. With
    // more, the result is kept in a temporary while the values are reloaded, as kotlinc does.
    for (at, (slot, kind)) in spills.iter().enumerate() {
        if top_level {
            let index = code.insn_count();
            code.load(kind.descriptor(), 0);
            code.spill_sites.push((index, *slot));
        } else {
            let index = code.insn_count();
            code.load(kind.descriptor(), *slot);
            code.inner_spills.push((index, spill_offsets[at]));
        }
        if result_temp.is_none() && leaves_value && !deferred_unit {
            code.op(op::SWAP);
        }
    }
    if deferred_unit {
        code.insn(Insn::Field(
            op::GETSTATIC,
            "kotlin/Unit".to_owned(),
            "INSTANCE".to_owned(),
            "Lkotlin/Unit;".to_owned(),
        ));
    }
    if let Some((slot, descriptor)) = result_temp {
        if top_level {
            let index = code.insn_count();
            code.load(&descriptor, 0);
            let width: u16 = code.spill_depth
                + spills
                    .iter()
                    .map(|(_, kind)| if kind.wide() { 2 } else { 1 })
                    .sum::<u16>();
            code.spill_sites.push((index, width));
        } else {
            let index = code.insn_count();
            code.load(&descriptor, slot);
            if placeholder {
                code.inner_spills.push((index, spill_total));
            }
        }
    }
    Ok(consumed)
}

/// Whether the two instructions after a call unbox its result with the library's own cast and
/// `xValue()` call, for a primitive result. Such an unboxing is dropped together with the boxing.
fn unboxing(result: &str, following: &[Insn]) -> Option<()> {
    let (wrapper, method, method_descriptor) = match result {
        "Z" => ("java/lang/Boolean", "booleanValue", "()Z"),
        "I" => ("java/lang/Integer", "intValue", "()I"),
        "J" => ("java/lang/Long", "longValue", "()J"),
        "D" => ("java/lang/Double", "doubleValue", "()D"),
        "F" => ("java/lang/Float", "floatValue", "()F"),
        "S" => ("java/lang/Short", "shortValue", "()S"),
        "B" => ("java/lang/Byte", "byteValue", "()B"),
        "C" => ("java/lang/Character", "charValue", "()C"),
        _ => return None,
    };
    match following {
        [
            Insn::Type(op::CHECKCAST, cast),
            Insn::Method(op::INVOKEVIRTUAL, owner, name, descriptor, _),
            ..,
        ] if cast == wrapper
            && owner == wrapper
            && name == method
            && descriptor == method_descriptor =>
        {
            Some(())
        }
        // A generic result read as a `Number` (`thenComparator`'s `comparison(a, b)` of an `Int`, `maxOf { it.weight }`
        // of a `Double`): the inlined body's primitive is the value as it is (derived from kotlinc output, the copy has
        // no box; fixture `r15u38t_maxof`). A constant `Long`, `Float`, `Short` or `Byte` lambda body (`longArrayOf(..)
        // .getOrElse(i) { 5L }`, row 15u45ab, fixture `getorelse15u45ab`; `floatArrayOf`, `shortArrayOf`, `byteArrayOf`
        // in sweep `s15u45ab`) has no box either: kotlinc writes the constant and the `nop` there, with no unboxing (derived from kotlinc output).
        [
            Insn::Type(op::CHECKCAST, cast),
            Insn::Method(op::INVOKEVIRTUAL, owner, name, descriptor, _),
            ..,
        ] if cast == "java/lang/Number"
            && owner == "java/lang/Number"
            && name == method
            && descriptor == method_descriptor
            && matches!(result, "I" | "D" | "J" | "F" | "S" | "B") =>
        {
            Some(())
        }
        _ => None,
    }
}

/// The erasure of the result that a call's only function-typed parameter declares (`flatMap`'s
/// `(T) -> Iterable<R>`: `Iterable`), when that result is a class and not a type parameter.
fn declared_lambda_result(function: &FunctionSymbol<'_>) -> Option<String> {
    let mut functions = function
        .params
        .iter()
        .filter(|param| crate::lambda::is_function_type(&param.ty));
    let (Some(param), None) = (functions.next(), functions.next()) else {
        return None;
    };
    let (_, ret) = crate::lambda::function_types(&param.ty).ok()?;
    if !matches!(ret, Type::Class { .. }) {
        return None;
    }
    code::descriptor(&ret).ok()
}

/// The value of a lambda's body, in the caller's code: its statements, then its value at its line. A
/// generic value that the lambda returns as a class is cast to it, as kotlinc casts the result.
fn lambda_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    declared_result: Option<&str>,
) -> Result<String, String> {
    // The reference the lambda's value is coerced to, when it is one: an elvis tail is lowered as that reference
    // (`compareBy { it.score ?: -1 }` with a `Comparable` result), not as its primitive type.
    let elvis_wanted = match declared_result {
        Some(declared) if declared.starts_with('L') && declared != OBJECT => {
            Some(declared.to_owned())
        }
        _ => code::descriptor(&lambda.return_type)
            .ok()
            .filter(|d| d.starts_with('L') && d != OBJECT),
    };
    let pushed = lambda_body_value(code, facades, lambda, elvis_wanted.as_deref())?;
    // A `null` that the lambda returns is not cast: it is the null of the result, as kotlinc has it
    // (`ifEmpty { null }`).
    let returns_null = matches!(
        match lambda.body.as_ref() {
            Expr::Block { statements, .. } => match statements.last() {
                Some(Statement::Expr(last)) => last,
                _ => lambda.body.as_ref(),
            },
            other => other,
        },
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        }
    );
    // An erased value is cast to the result the library declares for the lambda (`flatMap`'s `Iterable`), as
    // kotlinc casts it to the expected type (derived from kotlinc output: `m.flatMap { it.value }` over a
    // `Map<String, List<Int>>` has one `checkcast Iterable`, where the lambda's own `List` was cast first).
    let wanted = match declared_result {
        Some(declared) if declared.starts_with('L') && declared != OBJECT => {
            Ok(declared.to_owned())
        }
        _ => code::descriptor(&lambda.return_type),
    };
    if pushed == OBJECT
        && !returns_null
        && let Ok(wanted) = wanted
        && wanted.starts_with('L')
        && wanted != OBJECT
    {
        code.insn(Insn::Type(
            op::CHECKCAST,
            wanted[1..wanted.len() - 1].to_owned(),
        ));
        return Ok(wanted);
    }
    Ok(pushed)
}

/// Whether each argument of a copy's lambda call is an unused (`_`) reference parameter that kotlinc does
/// not load: its descriptor is the library's own (no cast is needed to read it), so the `aload; pop` pair is
/// removed (derived from kotlinc output: `observable`'s `property` is elided, `vetoable`'s `String` `old` is
/// kept with its `checkcast`).
fn unused_reference_parameters<'a>(
    lambda: &Lambda<'a>,
    names: &HashMap<kt_front::fir::LocalId, String>,
    method: &kt_asm::tree::MethodNode,
    arguments: &[u32],
) -> Result<Vec<bool>, String> {
    let (parameters, _) = crate::lambda::function_types(&lambda.ty)?;
    let library = method_parameters(&method.descriptor);
    let mut slot_of = 1u32;
    let mut slots = Vec::new();
    for parameter in &library {
        slots.push(slot_of);
        slot_of += Kind::width(parameter);
    }
    arguments
        .iter()
        .enumerate()
        .map(|(position, slot)| {
            let Some(declared) = parameters.get(position) else {
                return Ok(false);
            };
            let descriptor = crate::code::descriptor(declared)?;
            let unused = lambda
                .parameters
                .get(position)
                .and_then(|id| names.get(id))
                .is_some_and(|name| name == "_");
            let library_descriptor = slots
                .iter()
                .position(|s| s == slot)
                .and_then(|index| library.get(index));
            Ok(unused
                && descriptor.starts_with(['L', '['])
                && library_descriptor == Some(&descriptor))
        })
        .collect()
}

fn is_unit_result(lambda: &Lambda<'_>) -> bool {
    matches!(&lambda.return_type, Type::Class { id, .. } if id.internal_name() == "kotlin/Unit")
}

fn lambda_body_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    elvis_wanted: Option<&str>,
) -> Result<String, String> {
    // The block of an inline `also` is read before its body's statements, which may expand other lambdas.
    let also_block = code.lambda_also;
    match lambda.body.as_ref() {
        // An empty body is the `Unit` object, as the value of a lambda whose result is `Unit`.
        Expr::Block { statements, .. } if statements.is_empty() => {
            code.insn(Insn::Field(
                op::GETSTATIC,
                "kotlin/Unit".to_owned(),
                "INSTANCE".to_owned(),
                "Lkotlin/Unit;".to_owned(),
            ));
            Ok("Lkotlin/Unit;".to_owned())
        }
        Expr::Block { statements, .. } => {
            let Some((Statement::Expr(value), rest)) = statements.split_last() else {
                // A `Unit` lambda whose last statement is a loop, discarded by its call (`buildString { for .. }`):
                // the loop is the body, and no value is loaded (derived from kotlinc output, fixture loopret15u35f).
                if is_unit_result(lambda)
                    && matches!(
                        statements.last(),
                        Some(
                            Statement::While { .. }
                                | Statement::DoWhile { .. }
                                | Statement::For { .. }
                        )
                    )
                {
                    block_statements(code, facades, statements)?;
                    code.loop_tail_unit = true;
                    code.insn(Insn::Field(
                        op::GETSTATIC,
                        "kotlin/Unit".to_owned(),
                        "INSTANCE".to_owned(),
                        "Lkotlin/Unit;".to_owned(),
                    ));
                    return Ok("Lkotlin/Unit;".to_owned());
                }
                return Err(
                    "a lambda that returns a value needs a value as its last statement".to_owned(),
                );
            };
            // The value of the inlined lambda is discarded by its call (`run { x++ }` as a statement): an increment
            // of a local there is lowered as a statement, and no value is loaded (derived from kotlinc output, row 15r44c).
            // The last `x++` of an `also` block is one too, whatever the call's value is (`also_block`): kotlinc
            // writes `Unit` there (derived from kotlinc output, probe `p1`, row 15u48baab).
            let discarded_tail = code.lambda_discarded && matches!(value, Expr::IncDec { .. });
            let also_tail = also_block && matches!(value, Expr::IncDec { .. });
            // A wide last `x++` (`Long`, `Double`) is a value the call discards: it is returned, and the call pops it
            // (`pop2`), with no `nop` after it, as kotlinc has it (derived from kotlinc output, probes `c4l`, `c4dt`, `c4lp`).
            let wide_tail = discarded_tail
                && matches!(value, Expr::IncDec { ty, .. } if matches!(crate::code::descriptor(ty).as_deref(), Ok("J" | "D")));
            code::lambda_statements(code, facades, rest)?;
            // The last statement of the body follows an inline call (`it[0] = 0L; it[1] = seed` in `also`): the
            // expansion reset the line, so the value's line is written again at its position.
            let after_inline = std::mem::take(&mut code.after_inline_call) && !rest.is_empty();
            if wide_tail {
                code.line(value.line());
                code.inline_tail_increment = true;
                let pushed = expression(code, facades, value);
                code.inline_tail_increment = false;
                return pushed;
            }
            if discarded_tail || also_tail {
                code.statement_increment = true;
                code.inline_tail_increment = true;
                block_statements(
                    code,
                    facades,
                    std::slice::from_ref(statements.last().ok_or_else(|| {
                        "an inline lambda with a discarded tail has no statement (row 15r44c7c)"
                            .to_owned()
                    })?),
                )?;
                code.statement_increment = false;
                code.inline_tail_increment = false;
                return Ok("V".to_owned());
            }
            // A constant tail of a `Unit` lambda (`observable { _, o, n -> println(o); 1 }`, `forEach { println(it); 7 }`)
            // writes no value: kotlinc writes one `nop` on the constant's line in its place, then the body's end.
            // Only a copy of a library class or a discarded call (`lambda_discarded`) qualifies: `require { "neg" }`
            // consumes its value inside the library body. `run { ..; 5 }` (an `Int` result) is not handled (row 15u41k5a2).
            // Derived from kotlinc output, probe `obsconst15u41k5a`.
            if is_unit_result(lambda)
                && (code.lambda_discarded || code.line_map.is_some())
                && crate::code::is_pure_constant(value, facades)
            {
                code.line(value.line());
                code.op(op::NOP);
                return Ok("V".to_owned());
            }
            // A safe call that ends a `Unit` lambda is coerced to `Unit`: kotlinc lowers it as a
            // statement, whose value is not pushed (`apply { h?.toLongOrNull()?.let { length = it } }`
            // ends with `goto; pop; nop`, as the statement does).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitTypeOperator
            if is_unit_result(lambda) && matches!(value, Expr::Call { safe: true, .. }) {
                block_statements(
                    code,
                    facades,
                    std::slice::from_ref(statements.last().ok_or_else(|| {
                        "an inline lambda with a discarded tail has no statement (row 15r44c7c)"
                            .to_owned()
                    })?),
                )?;
                return Ok("V".to_owned());
            }
            // A value after a call statement on its line is marked again, even when it repeats the line
            // (`{ println("x"); n.length < 5 }` in a copy: kotlinc writes `line 74` at the value after the
            // call's own entry; after a `val` it does not). Derived from kotlinc output, probes `p1` (A2, A4, A6 vs A5).
            if code.line_map.is_some() && matches!(rest.last(), Some(Statement::Expr(_))) {
                code.line_again(value.line());
            } else if after_inline {
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
                let mapped = code.map_line(value.line());
                code.line_replace_here(mapped);
            } else {
                code.line(value.line());
            }
            code.statement_call = discarded_value(lambda, value);
            // A Java generic call that ends a `Unit` lambda is discarded as a statement's is: popped as its `Object`,
            // with no check and no unboxing (`also { it.put(1, s) }` over a `Long` map; kotlinc `invokevirtual put;
            // pop`, derived from kotlinc output, probe of row 15u48bab).
            code.discarded_java_call = match value {
                Expr::Call { function, .. }
                    if is_unit_result(lambda)
                        && matches!(function.origin, kt_front::symbols::Origin::Java) =>
                {
                    std::ptr::from_ref(value) as usize
                }
                _ => 0,
            };
            // An empty vararg call as the value takes its line at its invoke, as a declaration's does (derived from
            // kotlinc output, sweep `c27`: `line 3: 94` at the `invokestatic` of `getOrPut(person) { sortedSetOf() }`).
            let saved_declaring = std::mem::replace(
                &mut code.declaring_local,
                crate::code::is_empty_vararg_call(value),
            );
            let pushed = match (elvis_wanted, value) {
                (Some(wanted), Expr::Elvis { .. }) => {
                    crate::code::expression_returning(code, facades, value, wanted)
                }
                _ => expression(code, facades, value),
            };
            code.declaring_local = saved_declaring;
            code.statement_call = false;
            code.discarded_java_call = 0;
            // A function value's call that ends a `Unit` lambda is coerced to `Unit` and discarded: its erased
            // `Object` is popped, not unboxed (`repeat(2) { step() }` with `val step = { tick(2) }`; derived from
            // kotlinc output, probe `Pc` of row 15u36w; the statement form is row 15r19q4).
            let pushed = pushed?;
            if is_unit_result(lambda)
                && crate::code::is_function_invoke(value)
                && !pushed.starts_with(['L', '['])
                && code.drop_unbox()
            {
                code.drop_discarded_result_cast();
                Ok("Ljava/lang/Object;".to_owned())
            // A member call of a generic container that ends a `Unit` lambda (`put(k, v)` of `buildMap` over a value
            // class value): its erased `Object` is popped, and kotlinc does not cast it to the value class
            // (derived from kotlinc output, probe `e1`; the statement form is `code.rs`, `statement_after`).
            } else if is_unit_result(lambda)
                && matches!(value, Expr::Call { function, .. } if !function.flags.inline)
                && pushed.starts_with('L')
                && code.drop_discarded_result_cast()
            {
                Ok("Ljava/lang/Object;".to_owned())
            } else {
                Ok(pushed)
            }
        }
        other => {
            code.line(other.line());
            code.statement_call = discarded_value(lambda, other);
            let pushed = expression(code, facades, other);
            code.statement_call = false;
            pushed
        }
    }
}

/// Whether the value of a `Unit` lambda is an inline call whose value is discarded as a statement's
/// is (`apply { xs.fold(this) { .. } }`): kotlinc coerces it to `Unit`, and the expansion does not
/// load its value (derived from kotlinc output).
fn discarded_value(lambda: &Lambda<'_>, value: &Expr<'_>) -> bool {
    is_unit_result(lambda)
        && !matches!(&value.ty(), Type::Class { id, .. } if id.internal_name() == "kotlin/Unit")
        && matches!(value, Expr::Call { function, .. }
            if function.flags.inline && function.flags.body_class.is_some())
}

/// Whether the value that `insns[index]` loads is the body's return value, which a `goto` carries to a
/// `return` after the branches: a branch's value of an `if` whose merge is the `return` (`getOrPut`'s `answer`
/// as a statement, probe `h1`). Derived from kotlinc output.
fn jumps_to_return(insns: &[Insn], index: usize) -> bool {
    let next = |from: usize| {
        insns[from..]
            .iter()
            .enumerate()
            .find(|(_, insn)| !matches!(insn, Insn::Label(_)))
            .map(|(offset, insn)| (from + offset, insn))
    };
    match next(index + 1) {
        Some((_, Insn::Jump(op::GOTO, target))) => insns[index + 1..]
            .iter()
            .position(|insn| matches!(insn, Insn::Label(label) if label == target))
            .is_some_and(|position| {
                matches!(
                    next(index + 2 + position),
                    Some((_, Insn::Op(op::IRETURN | op::ARETURN)))
                )
            }),
        _ => false,
    }
}

/// The primitive (`I`, `J` or `D`) that an opcode leaves on the stack, for the constants, the `int`,
/// `long` and `double` arithmetic and the conversions to these three; `None` for any other opcode.
/// The values are JVM opcodes (`kt_asm::opcodes`), grouped as the JVM orders them.
fn primitive_of_opcode(opcode: i32) -> Option<char> {
    match opcode {
        // `iconst_0..iconst_5`, `lconst_0`, `lconst_1`, `dconst_0`, `dconst_1`
        op::ICONST_0..=op::ICONST_5 => Some('I'),
        op::LCONST_0 | op::LCONST_1 => Some('J'),
        op::DCONST_0 | op::DCONST_1 => Some('D'),
        // `iadd`..`dneg`: four types per operation, `int`, `long`, `float`, `double`
        96..=119 => match (opcode - 96) % 4 {
            0 => Some('I'),
            1 => Some('J'),
            3 => Some('D'),
            _ => None,
        },
        // `i2l`, `i2d`, `l2i`, `l2d`, `f2l`, `f2d`, `d2i`, `d2l`, `i2b`, `i2c`, `i2s` (the `float` results aside)
        op::I2L | op::I2D | op::L2D | op::D2L | op::F2L | op::F2D => match opcode {
            op::I2L | op::D2L | op::F2L => Some('J'),
            _ => Some('D'),
        },
        op::L2I | op::D2I | op::F2I | op::I2B | op::I2C | op::I2S => Some('I'),
        _ => None,
    }
}
