use super::*;

/// The kinds of the operand stack that lie under the arguments and the receiver of the call at
/// `call`, which an inlined lambda must keep (they are spilled while the lambda body runs).
pub(super) fn stack_under_call(insns: &[Insn], call: usize) -> Result<Vec<Kind>, String> {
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

/// The library slots that the body of a method stores into (by a store or an `iinc`).
pub(super) fn stored_slots(code: &CodeNode) -> HashSet<u32> {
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
pub(super) fn is_parameter_check(insns: &[Insn], index: usize) -> bool {
    matches!(
        (insns.get(index + 1), insns.get(index + 2)),
        (
            Some(Insn::Ldc(Constant::String(_))),
            Some(Insn::Method(op::INVOKESTATIC, owner, name, _, _)),
        ) if owner == INTRINSICS && name == "checkNotNullParameter"
    )
}

/// Whether the local of a library body at `index` is a marker of a function inlined inside an
/// `@InlineOnly` body, which kotlinc's inliner drops (`find`'s `$i$f$firstOrNull`). The marker may
/// carry the body's own name: `Map.maxByOrNull` (`@InlineOnly`) inlines `Iterable.maxByOrNull`, whose
/// `$i$f$maxByOrNull` is dropped too (row 15u35d2aaa, probes `a`, `b`, `q`: `iconst_0; pop`, no slot).
/// Derived from kotlinc `-Xno-optimize` output. Upstream `MethodInliner.kt:removeFakeVariablesInitializationIfPresent`
/// says the LVT entries of an `@InlineOnly` function are not copied into the caller.
pub(super) fn dropped_marker(
    library: &LibraryMethod,
    _function: &FunctionSymbol<'_>,
    index: u32,
) -> bool {
    library.inline_only
        && library
            .code
            .locals
            .iter()
            .any(|local| local.index as u32 == index && local.name.starts_with("$i$f$"))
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
pub(super) fn is_array_literal(value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call { function, args, .. }
        if matches!(function.origin, kt_front::symbols::Origin::Builtin)
            && matches!(function.name.as_str(), "arrayOf" | "intArrayOf" | "longArrayOf" | "charArrayOf" | "booleanArrayOf" | "byteArrayOf" | "shortArrayOf" | "doubleArrayOf" | "floatArrayOf")
            && matches!(args.as_slice(), [Argument::Vararg(..)]))
}

/// Whether an argument is a `Long` or `Int` range test (`id.toLong() in 0..MASK`, `month in 1..12`): its temporary
/// for the tested value is taken in the first free slot of the call's entry, before the body's frame (`require`'s
/// message and marker come after it). Derived from kotlinc output (probe `q1`, `Q1Kt.f`: `lstore_1`, then `$i$f$require`
/// at 2, where rmt had `lstore_3`; fixture `chk15u48dd`, `Date.<init>`: `istore 4` for the month, marker at 5).
pub(super) fn is_long_range_in(value: &Expr<'_>) -> bool {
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
pub(super) fn can_inline_arguments_in_place(code: &CodeNode, descriptors: &[String]) -> bool {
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
pub(super) fn movable_argument(facades: &Module<'_>, expr: &Expr<'_>) -> Option<bool> {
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
pub(super) fn in_place_prefix_len(insns: &[Insn]) -> usize {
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
pub(super) fn starts_with_argument_loads(
    code: &CodeNode,
    slot_of: &[u32],
    after_new: bool,
) -> bool {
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

pub(super) fn first_load(code: &CodeNode) -> Option<u32> {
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
pub(super) fn load_counts(code: &CodeNode) -> HashMap<u32, u32> {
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
        site: 0,
        sam: None,
        local_number: 0,
        lambda_ordinal: None,
        local_path: String::new(),
        receiver_name: None,
    })
}

pub(super) fn reference_local_id() -> LocalId {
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
pub(super) fn bound_member_or_extension(function: &FunctionSymbol<'_>) -> bool {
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
            site: 0,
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
            site: 0,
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
        site: 0,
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
        site: 0,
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
pub(super) fn refuse_lambda_objects(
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
pub(super) fn singleton_copy(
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
pub(super) fn reified_markers(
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
            // A type argument that is the enclosing inline function's own reified parameter (`filterIsInstance<R>()`
            // in `inline fun <reified R> ..`): the marker keeps its string, named after that parameter, and the
            // body's placeholder instruction stays, as in the body of the enclosing function. The call site of the
            // enclosing function replaces it. Derived from kotlinc output (fixture `reifiedchain15u24`, probe `rc`:
            // `iconst_3; ldc "R"; invokestatic reifiedOperationMarker; instanceof java/lang/Object`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
            if let Type::Param { id, .. } = argument
                && facades.is_reified(*id)
            {
                let outer = facades.type_param_name(*id).ok_or_else(refused)?;
                let suffix = if marker.ends_with('?') { "?" } else { "" };
                out.push(insns[index].clone());
                out.push(Insn::Ldc(Constant::String(format!("{outer}{suffix}"))));
                out.push(insns[index + 2].clone());
                index += 3;
                continue;
            }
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
pub(super) fn null_test_temporary_top(code: &CodeNode) -> bool {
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

pub(super) fn local_count(code: &CodeNode) -> u32 {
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
pub(super) fn inlined_name(name: &str, depth: usize) -> String {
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
pub(super) fn default_value(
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
pub(super) fn erased_call_returned(insns: &[Insn]) -> bool {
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
pub(super) fn invoked_from_stack(insns: &[Insn], load: usize) -> bool {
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
pub(super) fn keeps_vararg_array(parameter: Option<&Passed<'_, '_>>) -> bool {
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
pub(super) fn eliminate_body_temporaries(insns: Vec<Insn>) -> Vec<Insn> {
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

/// The kind of the range that the value the instruction at `end` pushes is: a load of a range slot, or such a load cast
/// to `Iterable`, `IntProgression` or `IntRange`.
pub(super) fn range_value_kind(
    insns: &[Insn],
    end: usize,
    ranges: &HashMap<i32, char>,
) -> Option<char> {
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
pub(super) fn next_real(insns: &[Insn], index: usize) -> Option<usize> {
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
pub(super) fn progression_next_calls(
    insns: &[Insn],
    receivers: &[(u32, char)],
) -> HashMap<usize, char> {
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

/// Whether a store of a non-range value to `slot` at `store` can reach a read of the range that the slot holds:
/// a range read (an `aload` of the slot that copies it, casts it or calls `iterator()` on it) after the store, or in
/// a loop that holds the store. A later read that only passes the slot's value on (`aload` for an argument) is not a
/// range read, so the store that reuses the slot (the inlined `destination` parameter of `mapTo`) does not end the range.
// Derived from kotlinc output, not from the pinned sources: `println((2 until 6).map { it + 1 })` (probe `m2`,
// sweep `s15u14b13a1c`), where slot 0 holds the range and then the inlined `destination` list.
pub(super) fn range_store_seen(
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
pub(super) fn box_kind(owner: &str, descriptor: &str) -> Option<char> {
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
pub(super) fn unbox_accessor(kind: char) -> (&'static str, &'static str) {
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
pub(super) fn reboxed_int(
    insns: &[Insn],
    index: usize,
    platform_entries: bool,
) -> Option<(usize, usize)> {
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

pub(super) fn take_plain(stack: &mut Vec<Option<(char, usize)>>, count: usize) -> Option<()> {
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
pub(super) fn take_call_arguments(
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
pub(super) fn record_box(unboxed: &mut HashMap<i32, char>, slot: i32, kind: char) -> Option<()> {
    match unboxed.insert(slot, kind) {
        Some(previous) if previous != kind => None,
        _ => Some(()),
    }
}

/// One scan over an expansion's instructions. A stack entry is `Some(kind)` when it holds a box of that
/// primitive, which the rewrite turns into the primitive. The state is per store, not per slot: a load
/// reads the kind of the last store to its slot before it (a slot may hold an `Object` for one value and a
/// boxed `Int` for the next, as kotlinc reuses slots). `seeds` are slots that hold a box from the start.
pub(super) fn scan_boxes(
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
                        // A box and its unboxing with an inlined call's `nop` or a spilled value's reload (`swap`) between
                        // them keep both: kotlinc writes `Integer.valueOf; nop; checkcast Number; intValue; istore` for a
                        // `getOrElse { -1 }` in a `run` or `forEach` body, and `Integer.valueOf; aload; swap; checkcast
                        // Number; intValue` in a template (fixture `resultelse15h246b`, sweep `h246j`). Without the
                        // check the box and unbox go, and the verifier rejects the `int` join (row 15h246b). Derived from
                        // kotlinc output (probes p2, p3 and the template of `h246j`).
                        let nop_between =
                            stack.last().copied().flatten().is_some_and(|(_, box_at)| {
                                box_at < index
                                    && insns[box_at + 1..index].iter().any(|insn| {
                                        matches!(
                                            insn,
                                            Insn::Op(op::NOP | code::OPTIONAL_NOP | op::SWAP)
                                        )
                                    })
                            });
                        let is_unbox = descriptor == box_owner
                            && !nop_between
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
