use super::*;

/// The rewritten instructions, the locals with their kinds, and for each instruction the number of instructions it
/// became (0 removed, 2 split in two, as `next` becomes `checkcast IntIterator; nextInt`).
pub(super) fn unbox_erased_locals(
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
pub(super) fn fold_constant_conditions(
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
        // `first { }` / `last { }` over a platform collection (`HashMap.values`) of a nullable value class is not lowered
        // (row 15u39e10i15): its check and null-safe unbox are not written yet.
        if mentions_any
            && matches!(function.name.as_str(), "first" | "last")
            && platform_keys_receiver(receiver)
            && matches!(receiver.map(Expr::ty), Some(Type::Class { args, .. })
                if matches!(args.as_slice(), [kt_front::types::TypeArg::Type(_, Type::Class { nullable: true, .. })]))
        {
            return Err(format!(
                "{}: a nullable value class element of a platform collection is not lowered yet (row 15u39e10i15)",
                function.name
            ));
        }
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

/// Whether `getOrThrow()` of a non-null `Result` over a reference that mentions a value class of the module (`Result<List<Token>>`)
/// is lowered: its erased value is cast to the class of the result (`checkcast java/util/List`), and the join of a `fold`
/// is unboxed where it is read (`library::fold_of_function_value`). Derived from kotlinc output (probe `p3` of row
/// 15u39e12b: `lst`, `direct`, `cnt`, `viaMap`).
pub(super) fn result_list_getter(receiver: Option<&Expr<'_>>, name: &str) -> bool {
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

pub(super) fn is_result_receiver(receiver: Option<&Expr<'_>>) -> bool {
    matches!(receiver.map(Expr::ty), Some(Type::Class { id, .. }) if id.internal_name() == "kotlin/Result")
}

/// The value class of the module that `Result<Email>.getOrThrow()` and `getOrDefault(..)` return: a non-null value
/// class over a reference (`Email(val raw: String)`). The erased value is cast to the class and unboxed, as kotlinc
/// does (`checkcast Email; unbox-impl`; derived from kotlinc output, probe `p1` of row 15u39e10i9c). A primitive
/// underlying (`Qty(val units: Int)`) and a nullable class are not lowered.
pub(super) fn unboxed_result_class(
    receiver: Option<&Expr<'_>>,
    name: &str,
) -> Option<(String, String)> {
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

/// The value class of the module that an inline `first { }` returns over a receiver of one element type (`List<Email>`):
/// the erased element is cast to the class and unboxed at the return, as kotlinc does (`checkcast Email; unbox-impl;
/// areturn`; derived from kotlinc output, probe p6 of row 15u39e10i). A reference underlying only.
fn inline_element_result_class(
    function: &FunctionSymbol<'_>,
    receiver: Option<&Expr<'_>>,
) -> Option<(String, String)> {
    if !matches!(function.name.as_str(), "first" | "last") || !function.flags.inline {
        return None;
    }
    let Type::Class { args, .. } = receiver?.ty() else {
        return None;
    };
    let [kt_front::types::TypeArg::Type(_, element)] = args.as_slice() else {
        return None;
    };
    match element {
        Type::Class {
            id: class,
            nullable: false,
            ..
        } if code::is_module_value_class(element) => code::value_class_underlying(class)
            .filter(|underlying| underlying.starts_with('L'))
            .map(|underlying| (class.internal_name(), underlying)),
        _ => None,
    }
}

/// Whether a lambda returns a value class of the module over a primitive (`{ acc, q -> Qty(..) }` of `fold`).
pub(super) fn lambda_returns_primitive_value_class(lambda: &Lambda<'_>) -> bool {
    lambda::function_types(&lambda.ty).is_ok_and(|(_, ret)| code::is_primitive_value_class(&ret))
}

/// Whether a library inline function is lowered over these value-class type arguments. The primitive
/// underlyings (`Qty(val units: Int)`, `Cents(val raw: Long)`) are lowered too (row 15u39e10a2: `fold`, `reduce`,
/// `mapNotNull`, `takeIf`, derived from kotlinc output, fixture `vcprimlib15u39e10a2`).
pub(super) fn lifted_function(name: &str) -> bool {
    LIFTED_FUNCTIONS.contains(&name)
}

/// Whether a type is one the lowered library shapes take: a value class of the module itself, or a collection
/// (`List`, `Iterable`, `Set`, `Collection`, `Array`, `Result`) whose arguments are such types or do not mention a
/// value class. A value class inside another class (`IndexedValue<Sku>`, `Pair<Sku, _>`) is refused.
/// Whether a type is or mentions a nullable value class of the module (`Word?`, `List<Word?>`).
pub(super) fn lifted_position(ty: &Type) -> bool {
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
                    // `HashMap.values` is a `MutableCollection` (row 15u39e10i): the same inline loops as a `Collection`.
                    | "kotlin/collections/MutableCollection"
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
pub(super) fn captured_values(
    lambda: &Lambda<'_>,
    facades: &Module<'_>,
) -> Vec<kt_front::fir::Capture> {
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
pub(super) fn same_capture(a: &kt_front::fir::Capture, b: &kt_front::fir::Capture) -> bool {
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
pub(super) fn lambda_hoists_captured(
    code: &Code<'_>,
    lambdas: &HashMap<u32, Rc<Lambda<'_>>>,
) -> bool {
    !code.in_reference
        && code.this_class.is_some()
        && lambdas.values().any(|lambda| {
            lambda.captures.iter().any(|capture| {
                matches!(capture, kt_front::fir::Capture::Local { id, .. } if code.captured_fields.contains_key(id))
            })
        })
}

/// Whether `function` is an inline member or extension of `kotlin.Result` (`getOrNull`, `getOrThrow`, `getOrElse`,
/// `getOrDefault`, `fold` ...), whose body takes the underlying value of its receiver, not the box (row 15u39c1a).
fn is_result_member(function: &FunctionSymbol<'_>) -> bool {
    function.flags.inline
        && (function.flags.body_class.as_deref() == Some("kotlin/Result")
            || matches!(&function.receiver, Some(Type::Class { id, .. }) if id.internal_name() == "kotlin/Result"))
}

/// Whether the last argument is an inline lambda whose first parameter (its `it`, or the receiver of `run`) is a
/// non-null `kotlin.Result` (row 15u39c1a1).
fn lambda_takes_non_null_result(passed: Option<&Passed<'_, '_>>) -> bool {
    matches!(passed, Some(Passed::Lambda(lambda))
        if lambda::function_types(&lambda.ty)
            .ok()
            .and_then(|(params, _)| params.first().cloned())
            .is_some_and(|ty| code::is_non_null_result(&ty)))
}

/// Whether `value` is the class's own `this` in the code being lowered: a `this` of a class, or the implicit singleton
/// of the object or companion whose method this is (`apply { }` in `object O`, `run { }` in a companion). Derived from
/// kotlinc output (probes `o1`, `o2`, `c1`, `c2` of row 15r44c8b1): an object's `this` is stored erased and cast
/// into the lambda's receiver copy (`aload_0; astore_1; aload_1; checkcast O; astore_2`), and a `run` reads it
/// once, cast where it is stored (`aload_0; checkcast O$Companion; astore_1`), as a class's `this` is.
fn is_own_class_this(code: &Code<'_>, value: &Expr<'_>) -> bool {
    match value {
        Expr::This {
            target: kt_front::fir::ThisTarget::Class(_),
            ..
        } => true,
        Expr::Object {
            class,
            implicit: true,
            ..
        } => code.this_class.as_deref() == Some(class.internal_name().as_str()),
        _ => false,
    }
}

pub(super) fn expand_call<'a>(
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
    let unboxed_result = unboxed_result_class(receiver, function.name.as_str())
        .or_else(|| inline_element_result_class(function, receiver));
    let fold_function_value = fold_of_function_value(function, args);
    let erased_argument = std::mem::take(&mut code.erased_inline_argument);
    let erased_result = std::mem::take(&mut code.erased_result);
    let erased_println = std::mem::take(&mut code.erased_println_result);
    // The erased-box flag of an enclosing call is kept aside while this call's lambdas are lowered.
    let outer_erased_box = std::mem::take(&mut code.lambda_erased_box);
    let call_discarded = std::mem::take(&mut code.call_discarded);
    let println_argument = std::mem::take(&mut code.println_argument_call);
    let destructuring_value = std::mem::take(&mut code.destructuring_inline_call);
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
    code.marked_call_line = call_line_marked && std::mem::take(&mut code.when_then_increment);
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
    // The receiver is stored as its `Result` box (`boxed_result_receiver`): set in the argument loop below.
    let mut receiver_box_stored = false;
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
                // A load stored at once into a local is a copy of the parameter's value (`fold`'s `var accumulator =
                // initial`), not a call of it: the next call that follows is the `invoke` of the operation, a
                // different value. Derived from kotlinc output (probe `p4` of row 15h243c: `aload_1; astore 4`,
                // `aload_2; aload 4; aload 7; invoke`; a `List` fold with the same literal initial is a value).
                && !matches!(
                    insns[index + 1..].iter().find(|next| !matches!(next, Insn::Label(_))),
                    Some(Insn::Var(op::ASTORE, _))
                )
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
            // A reference array local (`Array<String>`, `[Ljava/lang/String;`) given to an erased `T[]` parameter
            // (`[Ljava/lang/Object;`) is the same array for the body: it is read in place too, with no cast
            // (derived from kotlinc output: `val e = d.copyOf()` of `d: Array<String>` is `aload_1; astore_0;
            // aload_0; dup; arraylength`; without the alias the second read used a slot that was never stored).
            let erased_reference_array =
                local_descriptor.starts_with("[L") && descriptors[index] == "[Ljava/lang/Object;";
            if (local_descriptor == descriptors[index] || erased_reference_array)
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
    // A safe call's receiver is on the stack already (`STACKED`), and kotlinc reads the other arguments in place
    // after it when they are constants or locals (`p?.substring(0)`: `aload; dup; ifnull; iconst_0; invokevirtual`,
    // derived from kotlinc output, probe `s` of row 15u36ah2). A lambda argument is not moved this way.
    let stacked_receiver_in_place = matches!(passed.first(), Some(Passed::Value(Expr::GetLocal { id, line, .. })) if *id == code::STACKED && *line == call_line)
        && passed.iter().skip(1).all(|parameter| {
            matches!(parameter, Passed::Value(value) if !matches!(value, Expr::Lambda(_) | Expr::CallableReference { .. }))
        });
    let in_place = library.inline_only
        && lambda_slots.is_empty()
        && !passed.is_empty()
        && const_receiver.is_none()
        && !swap_second
        && passed.iter().enumerate().all(|(index, parameter)| {
            matches!(parameter, Passed::Value(value)
                if !matches!(value, Expr::GetLocal { id, .. } if *id == code::STACKED)
                    || (index == 0 && stacked_receiver_in_place))
        })
        && passed.iter().enumerate().all(|(index, parameter)| {
            matches!(parameter, Passed::Value(value)
                if index == 0 && stacked_receiver_in_place && matches!(value, Expr::GetLocal { id, .. } if *id == code::STACKED)
                    || movable_argument(facades, value).is_some())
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
    // A primitive argument of `with` is lowered for every shape (a constant, arithmetic, a local or parameter (row
    // 15u22c6b: the line of the inlined parameter's store, see `with_local_argument` in `expand_call`'s argument loop),
    // a call, a property read, a `when`, a `String` member or an `if`: row 15u22c6ba, probes `target/probe-15u22c6ba/g`,
    // `g2`, identical). A `Char` or `Boolean` result printed is refused in `println.rs` (row 15u22c6bc).
    // A `Long` or `Double` argument of `with` is lowered (row 15u22c6d): it is stored boxed, and its copy is
    // unboxed into a wide slot that `wide_boxes` widens. Identical with kotlinc for one such call per method
    // (fixture `withwide15u22c6d`). Two in one method, or a wide parameter's `with` before another inline call,
    // leave the later slots one higher than kotlinc's (rows 15u22c6da, 15u22c6db). Runs and verifies (sweep
    // `s15u22c6d`).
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
    // An inline `let` on a callable reference (`::f.let { }`): kotlinc stores the reference in a receiver temporary
    // (`$this$let`) and then its `it`, cast to `KFunction` (derived from kotlinc output, probes `15u35g2a`, `y14`).
    // The temporary's slot is a gap, which the body's `it` takes above it and `drop_unused_gaps` drops when nothing
    // later uses it.
    let reflect_let_receiver = function.name == "let"
        && function.flags.inline
        && matches!(
            receiver,
            Some(Expr::CallableReference {
                target: CallableTarget::Function(_),
                bound: None,
                ..
            })
        );
    let block = if (stacked_primitive_let
        && crate::code::STACKED_LOCAL_LINK.with(|flag| flag.get()))
        || reflect_let_receiver
    {
        // A callable reference's `let` has no receiver slot of its own: its gap is kotlinc's `$this$let` temporary.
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
    // `listOf(1).map { }` after the let). A discarded `let`/`with`/`run` on a local (`c.let { it.n = 3 }`, probe `qc`)
    // keeps the gap in the same way: its `it` is slot 2 and a later `println(c.n)` temporary takes slot 1, which keeps
    // it; with nothing after the gap is dropped (probe `qi`). Derived from kotlinc output (sweep `s15u37l2k2`).
    let in_place_let_receiver = returns_type_param
        && (local_initializer || println_argument || call_discarded)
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
    // A `run` on a call's value (`listOf(5, 6).run { size }`, a non-inline call): kotlinc holds the value in a
    // temporary before the lambda's receiver copy, so the copy takes the slot after it (derived from kotlinc output,
    // probes `p1`, `p3`: `astore_1` for the copy after the temporary in slot 0, `istore_2` for the marker). `let` does
    // not (project `Header.parseAcceptContentHeader`: `it` is the first slot), row 15u37l2h.
    // A destructuring's value takes none (its temporary is declared first, `destructuring_inline_call`).
    // A generic result (`next(x).run { }` of a function value returning `R`, a `checkcast`) takes no such slot (`runarg15g6gq`).
    let call_run_gap = matches!(function.name.as_str(), "run")
        && library.inline_only
        && !destructuring_value
        && matches!(passed.first(), Some(Passed::Value(Expr::Call { function: receiver_function, .. }))
            if !receiver_function.flags.inline && !matches!(receiver_function.return_type, Type::Param { .. }));
    let mut receiver_gap: Option<u16> = None;
    if (((receiver_is_inline_call || stacked_inline_let || primitive_also_let_receiver)
        && returns_type_param)
        || (chain_from_inline && !primitive_let_receiver)
        || temporary_let_receiver
        || in_place_let_receiver
        || primitive_run_gap
        || call_run_gap
        || reflect_let_receiver)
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
    // The slot and class of a non-null receiver before its cast to the body's parameter class: an `is` of the
    // body on the receiver with that class is true (`values().any { }`, row 15u39e10i13).
    let mut exact_receiver_class: Option<(u32, String)> = None;
    // The temporary and descriptor of a receiver that is stored (not a caller's local), for the copy an outer
    // `this` hoist makes below.
    let mut receiver_temp: Option<(u16, String)> = None;
    // A `Long` or `Double` argument of `with` is stored boxed, and its copy is unboxed into a wide slot.
    let mut receiver_wide_box = false;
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
            // A nullable `kotlin.Result` receiver of an inline member of `Result` is its box, which the body does not take:
            // it is unboxed where the receiver is pushed, as the body reads the underlying value (`n?.getOrNull()`, a
            // `n.getOrNull()` after `n != null`, `wrap(r)?.getOrNull()`). `dup; ifnull; unbox-impl; astore` in kotlinc's
            // output (probe target/probe-15u39c1a). Derived from kotlinc output.
            let pushed = if index == 0
                && receiver.is_some()
                && is_result_member(function)
                && (pushed == "Lkotlin/Result;"
                    || receiver
                        .is_some_and(|receiver| code::is_boxed_nullable_result(code, receiver)))
            {
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    "kotlin/Result".to_owned(),
                    "unbox-impl".to_owned(),
                    "()Ljava/lang/Object;".to_owned(),
                    false,
                ));
                OBJECT.to_owned()
            } else {
                pushed
            };
            // A non-null receiver keeps its own class for the body's `is` checks, before the cast below: kotlinc folds
            // `this is C` on the receiver's static type, so a `MutableCollection` receiver of `any` (`Iterable`
            // parameter) makes `this is Collection` true, while a `List` receiver keeps its `instanceof`. Derived from
            // kotlinc output, probes `p1` and `p2` of row 15u39e10i13 (`target/probe-15u39e10i13`).
            if index == 0
                && receiver.is_some()
                && pushed.starts_with('L')
                && pushed != OBJECT
                && !value.ty().is_marked_nullable()
            {
                exact_receiver_class = Some((slot_of[0], pushed[1..pushed.len() - 1].to_owned()));
            }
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
                    _ if is_own_class_this(code, value)
                        && pushed.starts_with('L')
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
                    _ if is_own_class_this(code, value)
                        && pushed.starts_with('L')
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
                    && is_own_class_this(code, value);
                // The receiver of a generic inline call that is a non-null `kotlin.Result` is stored boxed
                // (row 15u39c8a): its slot holds a `Result`, not an erased `Object`.
                // The box is kept only where the body returns the receiver (`takeIf`, `also`); a `let` or `run` whose
                // lambda reads its `it` takes the underlying value, as kotlinc does (`aload; astore`, derived from
                // kotlinc output, probe r4 of row 15u39c1a1).
                // A discarded call's value is not a box: kotlinc stores the receiver unboxed (`r.also { }` as a
                // statement, derived from kotlinc output, grid g13 of row 15u39c1a1a).
                let boxed_result_receiver = index == 0
                    && receiver.is_some()
                    && erasure == OBJECT
                    && pushed == OBJECT
                    && !call_discarded
                    && code::is_non_null_result(&value.ty())
                    && returns_receiver(&library.code, Some(slot_of[index]));
                receiver_box_stored |= boxed_result_receiver;
                // A nullable `kotlin.Result` receiver (its box) given to an inline lambda whose parameter is a non-null
                // `Result` that the body does not return (`n?.let { it.getOrNull() }`, `r?.run { getOrNull() }`): the
                // lambda's parameter is the unboxed value, `checkcast kotlin/Result; unbox-impl` at the binding
                // (kotlinc: `astore; aload; checkcast Result; invokevirtual unbox-impl; astore`, derived from kotlinc
                // output, probes r3, r6 of row 15u39c1a1). A nullable box that the body returns keeps its box.
                let unboxed_result_receiver = index == 0
                    && receiver.is_some()
                    && erasure == OBJECT
                    && pushed == "Lkotlin/Result;"
                    && lambda_takes_non_null_result(passed.last())
                    && !returns_receiver(&library.code, Some(slot_of[index]));
                source_of.insert(
                    slot_of[index],
                    if stored_erased {
                        ERASED_THIS.to_owned()
                    } else if boxed_result_receiver {
                        "Lkotlin/Result;".to_owned()
                    } else if unboxed_result_receiver {
                        OBJECT.to_owned()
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
                } else if erasure == OBJECT
                    && (index > 0 || receiver.is_none() && function.name != "with")
                    && matches!(value.ty(), Type::Class { nullable: true, .. })
                    && code::value_boxed_as(&value.ty(), "Ljava/lang/Object;")
                {
                    // A nullable value class over a reference given for an erased local (`xs += l` of `l: Label?`,
                    // `plusAssign`) is boxed null-safely: `dup; ifnull; box-impl; goto; pop; aconst_null` (derived from
                    // kotlinc output, probe p2 of row 15u39e10i; the same as `box_checked` at a parameter).
                    code::box_checked(code, &pushed, &value.ty());
                    OBJECT.to_owned()
                } else if unboxed_result_receiver {
                    code.insn(Insn::Type(op::CHECKCAST, "kotlin/Result".to_owned()));
                    code.insn(Insn::Method(
                        op::INVOKEVIRTUAL,
                        "kotlin/Result".to_owned(),
                        "unbox-impl".to_owned(),
                        "()Ljava/lang/Object;".to_owned(),
                        false,
                    ));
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
                receiver_wide_box = function.name == "with"
                    && matches!(code::descriptor(&value.ty()).as_deref(), Ok("J" | "D"));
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
            if receiver_wide_box {
                code.wide_boxes.push(copy);
            }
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
    // The result of a `first`/`last` over a platform element was checked before its cast, under its line (see below).
    let mut platform_result_checked = false;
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
    // The gaps of the body's handlers (by handler index) that a return out of an inlined lambda copies a `finally`
    // over: each handler is written in pieces around them (`cover_handler`), as kotlinc's `genTryCatchCover` does.
    let mut library_gaps: Vec<(usize, Vec<(usize, usize)>)> = Vec::new();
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
                        // A callable reference read by `let` is stored through kotlinc's receiver temporary, cast
                        // to `KFunction`, not read in place (`reflect_let_receiver`, probe `15u35g2a`).
                        && !reflect_let_receiver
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
            code.lambda_reflect_receiver = reflect_let_receiver;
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
            // A lambda inlined in a `try` with a `finally` of the body (`use`): a non-local `return` out of it copies that
            // `finally` first, the body's own bytecode (`library_finally_block`), and the body's handlers over the lambda
            // get a gap at each copy (`library_gaps`). The `try` is open while the lambda is lowered (`push_library_try`).
            // Derived from kotlinc output, probe `usereturn15h243b1/p1` to `p5` (the copy is the body's
            // `finallyStart`..`finallyEnd`; the handler ranges `15..47` and `55..60`, the gap `47..55`).
            let covering: Vec<usize> = library
                .code
                .handlers
                .iter()
                .enumerate()
                .filter(|(_, handler)| {
                    matches!(
                        (
                            insns.iter().position(|insn| matches!(insn, Insn::Label(l) if *l == handler.start)),
                            insns.iter().position(|insn| matches!(insn, Insn::Label(l) if *l == handler.end)),
                        ),
                        (Some(start), Some(end)) if start < index && index < end
                    )
                })
                .map(|(at, _)| at)
                .collect();
            let finally_covered = covering
                .iter()
                .any(|at| library.code.handlers[*at].catch_type.is_none());
            let library_try = finally_covered.then(|| {
                let block =
                    library_finally_block(insns, &library.code.handlers, index).map(|block| {
                        block
                            .into_iter()
                            .map(|insn| match insn {
                                Insn::Var(opcode, slot) => {
                                    Insn::Var(opcode, i32::from(new_slot(slot as u32)))
                                }
                                Insn::Iinc(slot, increment) => {
                                    Insn::Iinc(i32::from(new_slot(slot as u32)), increment)
                                }
                                other => other,
                            })
                            .collect()
                    });
                code.push_library_try(block)
            });
            let lambda_lowered = inline_lambda(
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
            );
            if let Some(id) = library_try {
                let gaps = code.pop_library_try(id);
                if !gaps.is_empty() {
                    library_gaps.extend(covering.iter().map(|at| (*at, gaps.clone())));
                }
            }
            let consumed_lambda = lambda_lowered?;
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
                if discarded_jump {
                    code.op(op::NOP);
                } else if discarded_return && *opcode == op::ALOAD && has_jumps {
                    // The pure push of a discarded value whose inline body returns non-locally
                    // (`runCatching { return 3 }`, then `return 4`) is a `nop` that kotlinc's cleanup drops unless
                    // it is the sole instruction of a line range. Derived from kotlinc output (probe `p1` of row
                    // 15u22b2, methods `e` and `k`: `aload_0; nop; goto; pop` leaves no `nop`).
                    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantNopsCleanupMethodTransformer.kt:recordNopsRequiredForDebugger
                    code.optional_nop();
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
                    // An in-place receiver that is not a local (`prop.copyOf()`: `getstatic`) has no slot to read again: the
                    // body's second read, right after its first (which the stack already holds), is `dup`ed as well
                    // (derived from kotlinc output: `getstatic; dup; arraylength`, while `aload_0` was never stored).
                    let stacked_second_read = in_place
                        && opcode == op::ALOAD
                        && *slot as u32 == slot_of[0]
                        && loads.get(&slot_of[0]) == Some(&2)
                        && !aliases.contains_key(&slot_of[0])
                        && matches!(insns[..index].iter().rev().find(|insn| !matches!(insn, Insn::Label(_))), Some(Insn::Var(op::ALOAD, first)) if *first as u32 == slot_of[0]);
                    if opcode == op::ALOAD
                        && (stacked_second_read
                            || (aliases.contains_key(&(*slot as u32))
                                && !pending_casts.contains_key(&(*slot as u32))
                                && matches!(code.insns().iter().rev().find(|insn| !matches!(insn, Insn::Label(_))), Some(Insn::Var(op::ALOAD, last)) if *last == target)))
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
            // The body's `is` of its receiver with the receiver's own class is true, so the load and the test become
            // `iconst_1` (the `&&` after it folds as kotlinc's does). Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantCheckCastElimination.kt:transform
            // Derived from kotlinc output, probe `p1` of row 15u39e10i13 (`anyValues`: `aload_1; checkcast Collection; isEmpty`).
            Insn::Type(op::INSTANCEOF, class)
                if !code.in_reference
                    && let Some((receiver_slot, exact)) = &exact_receiver_class
                    && exact == class
                    && let Some(Insn::Var(op::ALOAD, slot)) =
                        index.checked_sub(1).and_then(|i| insns.get(i))
                    && *slot as u32 == *receiver_slot
                    && matches!(code.insns().last(), Some(Insn::Var(op::ALOAD, _))) =>
            {
                code.pop_insn();
                code.op(op::ICONST_1);
            }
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
    for (at, handler) in library.code.handlers.iter().enumerate() {
        let gaps: Vec<(usize, usize)> = library_gaps
            .iter()
            .filter(|(covered, _)| *covered == at)
            .flat_map(|(_, gaps)| gaps.iter().copied())
            .collect();
        if gaps.is_empty() {
            code.handlers.push(kt_asm::tree::TryCatchNode {
                start: labels[handler.start],
                end: labels[handler.end],
                handler: labels[handler.handler],
                catch_type: handler.catch_type.clone(),
            });
        } else {
            crate::code::cover_handler(
                code,
                labels[handler.handler],
                labels[handler.start],
                labels[handler.end],
                &gaps,
                handler.catch_type.clone(),
            );
        }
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
    // The call of `also` or `apply` on a non-null `Result` receiver that the body returns (`boxed_result_receiver`).
    let also_box_returned = receiver_box_stored
        && matches!(function.name.as_str(), "also" | "apply")
        && returns_receiver(&library.code, slot_of.first().copied());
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
        // output, probe `p1` of row 15u39e10i9c). A platform element (`HashMap.values`) is checked under the call's
        // name first: `dup; ldc "first(...)"; checkNotNullExpressionValue` (derived from kotlinc output, probe p2 of
        // row 15u39e10i, `firstValues`).
        if platform_keys_receiver(receiver) && matches!(function.name.as_str(), "first" | "last") {
            // kotlinc's line of the result is marked before this check, and not again after the cast (`line 26: 97`,
            // the `dup`, in probe p2 / fixture vclib15u39e10i3 `valuesFirst`).
            if !code.inside_condition {
                code.line(call_line);
            }
            platform_result_checked = true;
            code.op(op::DUP);
            code.insn(Insn::Ldc(Constant::String(format!(
                "{}(...)",
                function.name
            ))));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullExpressionValue".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
        code.insn(Insn::Type(op::CHECKCAST, class.clone()));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class.clone(),
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
    } else if also_box_returned && receiver_cast.is_none() && !discarded_generic {
        // `r.also { }` and `r.apply { }` of a non-null `Result` return the receiver's box (kept by
        // `boxed_result_receiver`). The call's value is the underlying `Object`, as every non-null `Result` value
        // is: `checkcast kotlin/Result; unbox-impl`. Refused before (row 15u39c1a1a); derived from kotlinc
        // output, where the box goes to `println(Object)` as it is (probe `p1`).
        code.insn(Insn::Type(op::CHECKCAST, "kotlin/Result".to_owned()));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "kotlin/Result".to_owned(),
            "unbox-impl".to_owned(),
            "()Ljava/lang/Object;".to_owned(),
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
        && !platform_result_checked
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
        } else if platform_result_checked {
            // The line was marked before the result's check and cast (above): no mark after them.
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
            let before = code.last_line_label();
            code.line(call_line);
            code.line_after_expansion = true;
            code.line_expansion_before = before;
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
    // A join whose every path is a box of one kind (`Result.fold` of an `Int` in a `forEach` body) has its boxes and
    // its unboxing removed by `unbox_erased_locals` (`trailing_unbox`): the join is `int` already, and no unboxing goes
    // after it (kotlinc: `bipush -2; istore`, with the `onSuccess` value unboxed before its `goto`; probe `q3` of row
    // 15h246b2, sweep `s15h246b2`).
    if merges_values
        && lambda_value
        && trailing_unbox.is_none()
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
