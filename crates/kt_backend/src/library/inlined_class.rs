use super::*;

impl Smap {
    /// Whether the class has no source map (no `SourceDebugExtension`).
    pub(super) fn is_absent(&self) -> bool {
        self.ranges.is_empty()
    }

    pub(super) fn parse(text: &str) -> Result<Smap, String> {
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
    pub(super) fn map(&self, output: u32) -> Option<(u32, u32)> {
        self.ranges
            .iter()
            .find(|range| output >= range.output && output < range.output + range.count)
            .map(|range| (range.file, range.input + (output - range.output)))
    }

    /// The name and the facade of a file of the source map.
    pub(super) fn file(&self, id: u32) -> Result<(&str, &str), String> {
        self.files
            .iter()
            .find(|file| file.id == id)
            .map(|file| (file.name.as_str(), file.facade.as_str()))
            .ok_or_else(|| format!("the file {id} of a source map is not named"))
    }
}

/// One line of the ranges of a `Kotlin` stratum, `input#file,count:output`, where the count is 1 when
/// it is left out. Only the increment 1 of the output is read.
pub(super) fn parse_range(line: &str) -> Result<SmapRange, String> {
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

/// Whether an internal class name is an anonymous class of a library (`Outer$1`, `Outer$f$2`).
pub(super) fn is_anonymous(internal: &str) -> bool {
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
pub(super) fn platform_entries_receiver(receiver: Option<&Expr<'_>>) -> bool {
    matches!(receiver, Some(Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch: Some(map),
        ..
    }) if symbol.name == "entries"
        && matches!(map.ty(), Type::Class { id, .. } if id.package.starts_with("java.util")))
}

pub(super) fn platform_keys_receiver(receiver: Option<&Expr<'_>>) -> bool {
    match receiver {
        Some(Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            dispatch: Some(map),
            ..
        }) => {
            // `values` of a Java map is a platform collection too (`HashMap.values`, row 15u39e10i: `byId.values.map { it.domain }`).
            (symbol.name == "keys" || symbol.name == "values")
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

/// The function argument of a copy's constructor call: the lambda literal of the call (with its lambda), or else the
/// function-typed parameter when the call passes a function value (`countBy(items, key)` with `key` a parameter), which
/// the copy keeps in a field and calls. Derived from kotlinc output (`countBy$$inlined$groupingBy$1` has a `$keySelector`
/// field of `Function1`, and its `keyOf` calls `$keySelector.invoke`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:extractParametersMappingAndPatchConstructor
pub(super) fn copied_function<'a>(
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
pub(super) fn copy_captured_lambdas<'a>(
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
                    // Derived from kotlinc output (upstream not fetched). A copy in a lambda's body is enclosed by the method the lambda is in, not by the lambda's own
                    // method (`V2Kt.g`, not `V2Kt.g$lambda$0`); a top-level property's lambda by `<clinit>`, unlike
                    // a plain anonymous object there, which is enclosed by the class alone. Derived from kotlinc
                    // output: probes `pa4` (`Pa4Kt.<clinit>`), `shapes/v2`, `shapes/v3` and `shapes/v4`.
                    lambda_enclosing: match &code.scope_enclosing {
                        _ if !code.is_lambda => None,
                        Some(Some((method, descriptor))) => {
                            Some((method.clone(), descriptor.clone()))
                        }
                        Some(None) if code.class_scope.is_some() => {
                            Some(("<clinit>".to_owned(), "()V".to_owned()))
                        }
                        _ => None,
                    },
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
            Some(class.lambda_enclosing.clone().unwrap_or_else(|| {
                (
                    class
                        .enclosing
                        .clone()
                        .unwrap_or_else(|| class.method.clone()),
                    class.descriptor.clone(),
                )
            })),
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
pub(super) fn lambda_arguments(insns: &[Insn], start: usize) -> Option<(Vec<(i32, u32)>, usize)> {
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
pub(super) fn boxed_lambda_argument(insns: &[Insn], box_at: usize, lambda: &Lambda<'_>) -> bool {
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

pub(super) fn invoke_arguments(insns: &[Insn], start: usize) -> Option<(Vec<u32>, usize)> {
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
pub(super) fn unboxed_result(insns: &[Insn], invoke: usize) -> &[Insn] {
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
pub(super) fn lambda_invoke_before_return(before: &[Insn]) -> bool {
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
pub(super) fn copy_label(
    code: &mut Code<'_>,
    labels: &mut HashMap<usize, usize>,
    label: usize,
) -> usize {
    *labels.entry(label).or_insert_with(|| code.new_label())
}

/// The inliner's next local index in a body's own indexes after `insns`: one past its highest local, from
/// `base`. Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/InlineAdapter.java:updateIndex
pub(super) fn body_end_index(insns: &[Insn], base: u32) -> u32 {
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
pub(super) fn copy_slot(
    slots: &HashMap<u32, u16>,
    parameter_slots: u32,
    slot: i32,
) -> Result<i32, String> {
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
pub(super) fn super_constructor_call(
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

pub(super) fn super_call_line(constructor: &kt_asm::tree::MethodNode) -> Option<u32> {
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

/// Appends a protobuf varint.
pub(super) fn varint(out: &mut Vec<u8>, mut value: u64) {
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

pub(super) fn copied_metadata(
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
pub(super) fn declared_type_parameters(signature: Option<&str>) -> Vec<String> {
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
pub(super) fn unbound_arguments(
    arguments: &[(String, Type)],
    declared: &[String],
) -> Vec<(String, Type)> {
    arguments
        .iter()
        .filter(|(name, _)| !declared.contains(name))
        .cloned()
        .collect()
}

/// The type parameters that a type mentions, with their names in the caller: a type argument of the
/// copy's signature that is itself generic in the caller's type parameters (`Pair<T, Int>` in `countBy<T>`).
pub(super) fn caller_scope(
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
pub(super) fn substitute_signature(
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
pub(super) fn raw_line(code: &mut Code<'_>, line: u32) {
    code.raw_line(line);
}

/// The descriptors of the parameters of a method.
pub(super) fn method_parameters(descriptor: &str) -> Vec<String> {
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

impl Kind {
    pub(super) fn of_descriptor(descriptor: &str) -> Option<Kind> {
        match descriptor.as_bytes().first()? {
            b'V' => None,
            b'J' => Some(Kind::J),
            b'D' => Some(Kind::D),
            b'F' => Some(Kind::F),
            b'L' | b'[' => Some(Kind::A),
            _ => Some(Kind::I),
        }
    }

    pub(super) fn descriptor(self) -> &'static str {
        match self {
            Kind::I => "I",
            Kind::F => "F",
            Kind::J => "J",
            Kind::D => "D",
            Kind::A => OBJECT,
        }
    }

    pub(super) fn wide(self) -> bool {
        matches!(self, Kind::J | Kind::D)
    }

    /// The width of a value of the descriptor in local variable slots.
    pub(super) fn width(descriptor: &str) -> u32 {
        match descriptor {
            "J" | "D" => 2,
            _ => 1,
        }
    }
}

/// The kinds of the arguments of a method descriptor, and the kind of its return value.
pub(super) fn signature(descriptor: &str) -> (Vec<Kind>, Option<Kind>) {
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
pub(super) fn stack_before(insns: &[Insn], stop: usize) -> Result<Vec<Kind>, String> {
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

pub(super) fn pop(stack: &mut Vec<Kind>) -> Result<Kind, String> {
    stack
        .pop()
        .ok_or_else(|| "the operand stack of a library method underflows".to_owned())
}

/// The effect of one instruction on the kinds of the operand stack.
pub(super) fn simulate(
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

pub(super) fn simulate_op(
    opcode: i32,
    stack: &mut Vec<Kind>,
    reachable: &mut bool,
) -> Result<(), String> {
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
