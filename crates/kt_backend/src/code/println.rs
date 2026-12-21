use super::*;

/// The descriptor of a function's method when it overrides a generic member of a function type:
/// its result is boxed when it is a primitive (`(String)Ljava/lang/Integer;` for `(String) -> Int`).
pub fn boxed_function_descriptor(function: &FunctionSymbol<'_>) -> Result<String, String> {
    let descriptor = function_descriptor(function)?;
    let close = descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis");
    Ok(format!(
        "{}{}",
        &descriptor[..=close],
        crate::lambda::boxed(&descriptor[close + 1..])
    ))
}

pub(super) fn descriptor_of_type(ty: &Type) -> Result<String, String> {
    descriptor(ty)
}

/// A member extension `dispatch.f(extension, args)`: the dispatch receiver, then the extension
/// receiver, then the arguments. A private member is called with `invokespecial`, as kotlinc does.
pub(super) fn call_member_extension<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    dispatch: &Expr<'a>,
    extension: &Expr<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    let Owner::Class(declaring) = &function.owner else {
        return Err(format!(
            "{}: a member of a class is expected",
            function.name
        ));
    };
    // A stacked receiver that is a load of a temporary (`aload_2` of a link, stored and tested) is
    // read after the dispatch receiver, as kotlinc's call does (`aload_0; aload_2; invokespecial`),
    // so the load moves past the dispatch instead of a `swap` (derived from kotlinc output,
    // `objext15s5e`).
    let moved_load = if matches!(extension, Expr::GetLocal { id, .. } if *id == STACKED) {
        code.insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
            .and_then(|at| match code.insns[at] {
                Insn::Var(opcode, slot) if (op::ILOAD..=op::ALOAD).contains(&opcode) => {
                    Some((at, opcode, slot))
                }
                _ => None,
            })
    } else {
        None
    };
    // The labels after the load (its call line) stay after it.
    let labels_after = moved_load.map(|(at, _, _)| {
        code.insns.remove(at);
        code.insns.split_off(at)
    });
    expression(code, facades, dispatch)?;
    if let Some((_, opcode, slot)) = moved_load {
        code.insn(Insn::Var(opcode, slot));
        code.insns.extend(labels_after.unwrap_or_default());
    } else if matches!(extension, Expr::GetLocal { id, .. } if *id == STACKED) {
        // A stacked receiver of a safe call is under the dispatch receiver that was just pushed.
        code.op(op::SWAP);
    }
    let receiver_type = function
        .receiver
        .as_ref()
        .ok_or_else(|| format!("{}: an extension member has a receiver type", function.name))?;
    let pushed = expression(code, facades, extension)?;
    check_platform_local(code, extension, receiver_type);
    if pushed != descriptor(receiver_type)? {
        checkcast_parameter(code, extension, &pushed, receiver_type)?;
    }
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true)?;
    no_defaults(mask, &function.name)?;
    let mut descriptor = function_descriptor(function)?;
    let private = function.visibility == kt_front::symbols::Visibility::Private;
    let mut name = method_name(function);
    let (opcode, owner_name, interface) = if private && code.owner != declaring.internal_name() {
        let declaring_name = declaring.internal_name();
        let mut names = Vec::new();
        if function.receiver.is_some() {
            names.push("$receiver".to_owned());
        }
        names.extend(function.params.iter().map(|p| p.name.clone()));
        facades.request_member_at(
            &declaring_name,
            crate::access::Synthetic::Call {
                name: name.clone(),
                descriptor: descriptor.clone(),
                names,
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        name = crate::access::call_accessor(&name);
        descriptor = format!("(L{declaring_name};{}", &descriptor[1..]);
        (op::INVOKESTATIC, declaring_name, false)
    } else {
        let owner = if private {
            declaring.clone()
        } else {
            receiver_class(dispatch).unwrap_or_else(|| declaring.clone())
        };
        let interface = !private && owner_is_interface(facades, &owner);
        let opcode = if private {
            op::INVOKESPECIAL
        } else if interface {
            op::INVOKEINTERFACE
        } else {
            op::INVOKEVIRTUAL
        };
        (opcode, jvm_name(&owner.internal_name()), interface)
    };
    // A safe access's stacked receiver: the call's line is written at the invoke, after the start
    // line of the chain that the dispatch wrote (`line_at` drops an entry at the same position
    // when the start line differs). Derived from kotlinc output (`memberextline15s5e`: `line 6` at
    // `invokespecial`, after `line 3` at the dispatch).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFunctionAccess
    // Any other call marks its line after its arguments too (`ys\n.norm()`: `line 9` at the invoke).
    if call_line != 0 {
        let mapped = code.map_line(call_line);
        code.line_mark(mapped);
    }
    code.insn(Insn::Method(
        opcode,
        owner_name,
        name,
        descriptor.clone(),
        interface,
    ));
    Ok(descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned())
}

/// A `@JvmStatic` member called as a static method of its class, with the mask and marker of its
/// `$default` method when a parameter is left to its default.
/// An operation of an unsigned class that is expanded in place (`UInt.plus`, `minus`, `times` of `UInt` and
/// `ULong`, see `call_value_member`).
pub(crate) fn unsigned_operation(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, dispatch: Some(receiver), .. }
        if function.flags.inline
            && matches!(function.name.as_str(), "plus" | "minus" | "times" | "xor" | "and" | "or" | "shl" | "shr" | "inv" | "toUInt" | "toULong" | "toUByte" | "toUShort")
            && matches!(receiver.ty(), Type::Class { id, nullable: false, .. }
                if matches!(id.internal_name().as_str(), "kotlin/UInt" | "kotlin/ULong" | "kotlin/UByte" | "kotlin/UShort")))
}

/// A division, remainder or comparison of an unsigned class: its expansion is the JDK's static method, with no marker, so
/// kotlinc leaves its value on the stack for `println` and writes no temporary (derived from kotlinc output,
/// probes `ud` and `ul3`: `iload_0; iconst_2; invokestatic Integer.divideUnsigned; box-impl; getstatic; swap`).
pub(crate) fn unsigned_division(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, dispatch: Some(receiver), .. }
        if function.flags.inline
            && matches!(function.name.as_str(), "div" | "rem" | "compareTo")
            && matches!(receiver.ty(), Type::Class { id, nullable: false, .. }
                if matches!(id.internal_name().as_str(), "kotlin/UInt" | "kotlin/ULong")))
}

/// A member of a value class called on its value: the member is a static method of the class, named
/// after the function, which takes the underlying value of the receiver, then the parameters, as
/// kotlinc calls it (`Duration.compareTo-LRDsOJo(JJ)I`).
/// A platform value class local (the `it` of a lambda over `HashMap.values`, `Code::platform_value_locals`) is checked
/// before a member of its class is read or called: `load; box-impl; Intrinsics.checkNotNull`, then the receiver is
/// loaded again. Derived from kotlinc output, probe p5 of row 15u39e10i (`byId.values.map { it.domain }`: the check,
/// then `aload; getDomain-impl(String)`).
pub(super) fn platform_value_check(code: &mut Code<'_>, receiver: &Expr<'_>) -> Result<(), String> {
    let Expr::GetLocal { id, .. } = receiver else {
        return Ok(());
    };
    if !code.platform_value_locals.contains(id) {
        return Ok(());
    }
    let id = *id;
    let class_type = receiver.ty();
    let Type::Class { id: class, .. } = &class_type else {
        return Ok(());
    };
    let Some(underlying) = value_class_underlying(class) else {
        return Ok(());
    };
    let class_name = class.internal_name();
    super::array_constructor::load_local(code, id)?;
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        class_name.clone(),
        "box-impl".to_owned(),
        format!("({underlying})L{class_name};"),
        false,
    ));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "checkNotNull".to_owned(),
        "(Ljava/lang/Object;)V".to_owned(),
        false,
    ));
    Ok(())
}

/// A value read from locals and members only, with no constant in it (`ch.code.toUInt()` of a local `ch`).
fn constant_free(expr: &Expr<'_>) -> bool {
    let optional = |expr: &Option<Box<Expr<'_>>>| expr.as_deref().is_none_or(constant_free);
    match expr {
        Expr::GetLocal { .. } => true,
        Expr::GetProperty {
            dispatch,
            extension,
            safe: false,
            ..
        } => optional(dispatch) && optional(extension),
        Expr::Call {
            dispatch,
            extension,
            args,
            safe: false,
            ..
        } => {
            optional(dispatch)
                && optional(extension)
                && args.iter().all(
                    |argument| matches!(argument, Argument::Value(value) if constant_free(value)),
                )
        }
        _ => false,
    }
}

/// The `constructor-impl` of an unsigned class, which takes and returns the underlying value.
fn construct_unsigned(code: &mut Code<'_>, class_name: &str, underlying: &str) {
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        class_name.to_owned(),
        "constructor-impl".to_owned(),
        format!("({underlying}){underlying}"),
        false,
    ));
}

/// How kotlinc expands an inline member of `UInt` or `ULong`, see `unsigned_member`.
#[derive(Clone, Copy)]
enum UnsignedShape {
    /// The operation on the two underlying values (or on the value and an `Int` count), then `constructor-impl`.
    Operation(i32),
    /// The JDK's unsigned division or remainder of the underlying values: the value itself, no `constructor-impl`.
    Division(&'static str),
    /// The JDK's unsigned compare of the underlying values: an `Int`.
    Compare,
    /// `inv`: `xor` with -1, then `constructor-impl`.
    Invert(i32),
    /// `toUInt` of `UInt` and `toULong` of `ULong`: the value itself.
    Identity,
    /// A conversion to another unsigned class: the `steps` on the value, the `mask` (`and 4294967295`) when set,
    /// then the `constructor-impl` of `target`, which takes and returns `result`.
    Convert {
        steps: &'static [i32],
        mask: bool,
        target: &'static str,
        result: &'static str,
    },
}

/// An inline member of `UInt` or `ULong` expanded in place, as kotlinc writes it: the body on the underlying value
/// (`I` or `J`), then the class's `constructor-impl` (`plus`: `iload; iconst_2; imul; invokestatic
/// UInt.constructor-impl(I)I`, probe `u1`). Derived from kotlinc output for each member (probes `p1` and `p2`):
/// `xor`, `and`, `or` are `ixor`, `iand`, `ior`; `inv` is `xor` with -1; `shl` and `shr` are `ishl` and `iushr`
/// of an `Int` count; `compareTo` is `Integer.compareUnsigned`; `rem` is `Integer.remainderUnsigned`; `toULong`
/// of `UInt` is `i2l; ldc2_w 4294967295; land`; `toUByte` and `toUShort` are `i2b` and `i2s` (`l2i` first for a
/// `ULong`); `toUInt` of `UInt` and `toULong` of `ULong` are the value itself. The operands are a local or a
/// constant: any other operand is stored in a temporary by kotlinc (probe `u5`) and is refused (row 15u36c).
/// Returns `None` for a member that is not expanded here.
fn unsigned_member<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    call_line: u32,
    class_name: &str,
) -> Result<Option<String>, String> {
    let long = class_name == "kotlin/ULong";
    // A `UByte` or `UShort` is its byte or short: its operation is an `Int` one, narrowed back (`i2b`, `i2s`).
    let (underlying, narrow) = match class_name {
        "kotlin/ULong" => ("J", None),
        "kotlin/UByte" => ("B", Some(op::I2B)),
        "kotlin/UShort" => ("S", Some(op::I2S)),
        _ => ("I", None),
    };
    let pick = |int_op: i32, long_op: i32| if long { long_op } else { int_op };
    let name = function.name.as_str();
    let parameter = match function.params.as_slice() {
        [parameter] => Some(&parameter.ty),
        _ => None,
    };
    let of_class = parameter
        .is_some_and(|ty| matches!(ty, Type::Class { id, .. } if id.internal_name() == class_name));
    let of_int = parameter.is_some_and(|ty| descriptor(ty).is_ok_and(|found| found == "I"));
    let operand = args.len() == 1 && of_class;
    let count = args.len() == 1 && of_int;
    let is_uint = class_name == "kotlin/UInt";
    let is_ulong = class_name == "kotlin/ULong";
    let shape = match (name, args.len()) {
        ("plus", _) if operand => UnsignedShape::Operation(pick(op::IADD, op::LADD)),
        ("minus", _) if operand => UnsignedShape::Operation(pick(op::ISUB, op::LSUB)),
        ("times", _) if operand => UnsignedShape::Operation(pick(op::IMUL, op::LMUL)),
        ("xor", _) if operand => UnsignedShape::Operation(pick(op::IXOR, op::LXOR)),
        ("and", _) if operand => UnsignedShape::Operation(pick(op::IAND, op::LAND)),
        ("or", _) if operand => UnsignedShape::Operation(pick(op::IOR, op::LOR)),
        ("div", _) if operand => UnsignedShape::Division("divideUnsigned"),
        ("rem", _) if operand => UnsignedShape::Division("remainderUnsigned"),
        ("compareTo", _) if operand => UnsignedShape::Compare,
        ("shl", _) if count => UnsignedShape::Operation(pick(op::ISHL, op::LSHL)),
        ("shr", _) if count => UnsignedShape::Operation(pick(op::IUSHR, op::LUSHR)),
        ("inv", 0) => UnsignedShape::Invert(pick(op::IXOR, op::LXOR)),
        ("toUInt", 0) if is_uint => UnsignedShape::Identity,
        ("toULong", 0) if is_ulong => UnsignedShape::Identity,
        ("toUByte", 0) if class_name == "kotlin/UByte" => UnsignedShape::Identity,
        ("toUShort", 0) if class_name == "kotlin/UShort" => UnsignedShape::Identity,
        ("toULong", 0) if is_uint => UnsignedShape::Convert {
            steps: &[op::I2L],
            mask: true,
            target: "kotlin/ULong",
            result: "J",
        },
        ("toUByte", 0) if is_uint => UnsignedShape::Convert {
            steps: &[op::I2B],
            mask: false,
            target: "kotlin/UByte",
            result: "B",
        },
        ("toUShort", 0) if is_uint => UnsignedShape::Convert {
            steps: &[op::I2S],
            mask: false,
            target: "kotlin/UShort",
            result: "S",
        },
        ("toUInt", 0) if is_ulong => UnsignedShape::Convert {
            steps: &[op::L2I],
            mask: false,
            target: "kotlin/UInt",
            result: "I",
        },
        ("toUByte", 0) if is_ulong => UnsignedShape::Convert {
            steps: &[op::L2I, op::I2B],
            mask: false,
            target: "kotlin/UByte",
            result: "B",
        },
        ("toUShort", 0) if is_ulong => UnsignedShape::Convert {
            steps: &[op::L2I, op::I2S],
            mask: false,
            target: "kotlin/UShort",
            result: "S",
        },
        _ => return Ok(None),
    };
    let argument = match args.first() {
        None => None,
        Some(Argument::Value(argument)) => Some(argument),
        Some(_) => {
            return Err(format!(
                "{}: an argument of an inline member of the unsigned class {class_name} is not a value (row 15u36c)",
                function.name
            ));
        }
    };
    // The receiver is a local or a constant. The argument is one of those too, or a computed value with no constant in
    // it (`h xor ch.code.toUInt()`: `iload; <argument>; ixor`, probe `p3`); a constant inside a computed argument is
    // stored in a temporary by kotlinc (`val k = u xor (v + 1u)`, probe `p6`), which is not written yet.
    let simple = |expr: &Expr<'_>| matches!(expr, Expr::GetLocal { .. } | Expr::Const { .. });
    if !simple(receiver)
        || argument.is_some_and(|argument| !(simple(argument) || constant_free(argument)))
    {
        return Err(format!(
            "{}: an operand of an inline member of the unsigned class {class_name} that is not a local or a constant is not expanded yet (row 15u36c)",
            function.name
        ));
    }
    // kotlinc stores a constant operand of a stored value in a temporary (`val c = u * 2u`, probe `sa`).
    if code.store_value
        && [Some(receiver), argument]
            .into_iter()
            .flatten()
            .any(|operand| matches!(operand, Expr::Const { .. }))
    {
        return Err(format!(
            "{}: a constant operand of an inline member of the unsigned class {class_name} in a stored value is not expanded yet (row 15u36c)",
            function.name
        ));
    }
    let start = code.insn_count();
    let pushed = expression(code, facades, receiver)?;
    // A constant argument (`u * 2u`) moves the statement's line entry, which the receiver's first instruction
    // has, to the expansion's own line after the receiver (derived from kotlinc output, probe `u1`). A local
    // argument (`u + v`) keeps the statement's line where it is. A division writes no such line (probe `ud`).
    if !matches!(shape, UnsignedShape::Division(_) | UnsignedShape::Compare)
        && matches!(argument, Some(Expr::Const { .. }))
    {
        if let Some(&(label, _)) = code.lines.last() {
            let at = code
                .insns()
                .iter()
                .rposition(|insn| matches!(insn, Insn::Label(found) if *found == label));
            if at.is_some_and(|at| {
                at < start
                    && code.insns()[at..start]
                        .iter()
                        .all(|insn| matches!(insn, Insn::Label(_)))
            }) {
                code.lines.pop();
            }
        }
        if call_line != 0 {
            let mapped = code.map_line(call_line);
            code.line_mark(mapped);
        }
    }
    if pushed.starts_with('L') {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class_name.to_owned(),
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
    }
    if let Some(argument) = argument {
        // The argument is the underlying value, unboxed when it is a boxed `UInt`; an `Int` count is not boxed.
        let pushed = expression(code, facades, argument)?;
        if pushed.starts_with('L') {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                class_name.to_owned(),
                "unbox-impl".to_owned(),
                format!("(){underlying}"),
                false,
            ));
        }
    }
    let result = match shape {
        UnsignedShape::Operation(operation) => {
            code.op(operation);
            if let Some(narrow) = narrow {
                code.op(narrow);
            }
            construct_unsigned(code, class_name, underlying);
            underlying.to_owned()
        }
        UnsignedShape::Division(method) => {
            let owner = if long {
                "java/lang/Long"
            } else {
                "java/lang/Integer"
            };
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                owner.to_owned(),
                method.to_owned(),
                format!("({underlying}{underlying}){underlying}"),
                false,
            ));
            underlying.to_owned()
        }
        UnsignedShape::Compare => {
            let owner = if long {
                "java/lang/Long"
            } else {
                "java/lang/Integer"
            };
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                owner.to_owned(),
                "compareUnsigned".to_owned(),
                format!("({underlying}{underlying})I"),
                false,
            ));
            "I".to_owned()
        }
        UnsignedShape::Invert(operation) => {
            let minus_one = if long {
                kt_asm::symbols::Constant::Long(-1)
            } else {
                kt_asm::symbols::Constant::Int(-1)
            };
            super::template::push_constant(code, &minus_one, underlying);
            code.op(operation);
            if let Some(narrow) = narrow {
                code.op(narrow);
            }
            construct_unsigned(code, class_name, underlying);
            underlying.to_owned()
        }
        UnsignedShape::Identity => underlying.to_owned(),
        UnsignedShape::Convert {
            steps,
            mask,
            target,
            result,
        } => {
            for step in steps {
                code.op(*step);
            }
            if mask {
                super::template::push_constant(
                    code,
                    &kt_asm::symbols::Constant::Long(0xffff_ffff),
                    "J",
                );
                code.op(op::LAND);
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                target.to_owned(),
                "constructor-impl".to_owned(),
                format!("({result}){result}"),
                false,
            ));
            result.to_owned()
        }
    };
    // The expansion resets the last line, so its return writes the line again (`Char.code`, probe `u3`); the
    // value itself (`toUInt` of `UInt`, probe `p1`) is the same, its return writes the line again. A comparison is
    // the JDK's static call, which resets no line (probe `p1`: no entry at `println(u.compareTo(v))`'s `getstatic`).
    if !matches!(shape, UnsignedShape::Compare) {
        code.line_reset_at = Some(code.line_count());
    }
    Ok(Some(result))
}

pub(super) fn call_value_member<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    let Owner::Class(class) = &function.owner else {
        return Err(format!(
            "{}: a member of a class is expected",
            function.name
        ));
    };
    let class_name = class.internal_name();
    // `UInt` and `ULong` members are expanded on the underlying value (`unsigned_member`): the static methods of
    // their inline members are private, so a call of one is an IllegalAccessError at run time.
    if function.flags.inline
        && matches!(
            class_name.as_str(),
            "kotlin/UInt" | "kotlin/ULong" | "kotlin/UByte" | "kotlin/UShort"
        )
        && let Some(result) = unsigned_member(
            code,
            facades,
            receiver,
            function,
            args,
            call_line,
            &class_name,
        )?
    {
        return Ok(result);
    }
    if function.flags.inline
        && matches!(
            class_name.as_str(),
            "kotlin/UInt" | "kotlin/ULong" | "kotlin/UByte" | "kotlin/UShort"
        )
    {
        return Err(format!(
            "{}: an inline member of the unsigned class {class_name} is not expanded yet: its static method is private (row 15u36c)",
            function.name
        ));
    }
    let underlying = value_class_underlying(class).ok_or_else(|| {
        format!(
            "{}: the underlying type of the value class is unknown",
            function.name
        )
    })?;
    platform_value_check(code, receiver)?;
    let pushed = expression(code, facades, receiver)?;
    // `kotlin.Result` is a value class over `Object` and is not a wrapper object: its value is the
    // underlying `Object` itself, so there is no `unbox-impl` to call (an `invokevirtual` on the
    // erased `Object` fails verification). kotlinc passes the value straight to the static
    // `-impl` member, with no cast (derived from kotlinc output: `runCatching { }.exceptionOrNull()`,
    // probe `target/s22/m1.kt`, `M1Kt.main`: `invokestatic kotlin/Result.exceptionOrNull-impl`).
    // Only a boxed receiver (`LSku;`) is unboxed: a value class over a reference type (`Sku(val code: String)`)
    // whose receiver is already the underlying `String` (`Sku("Q-5").prefix()`: `constructor-impl` returns it)
    // goes straight to the static `-impl` member (derived from kotlinc output, sweep `c01`).
    if pushed == format!("L{class_name};") && class_name != "kotlin/Result" {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class_name.clone(),
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
    }
    // A nullable `kotlin.Result` receiver is its box, which the `-impl` member does not take: it is unboxed
    // first (`n?.isSuccess`, `n.exceptionOrNull()` after `n != null`; row 15u39c1a, kotlinc's `unbox-impl` of the box).
    if class_name == "kotlin/Result"
        && (pushed == "Lkotlin/Result;" || super::is_boxed_nullable_result(code, receiver))
    {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "kotlin/Result".to_owned(),
            "unbox-impl".to_owned(),
            "()Ljava/lang/Object;".to_owned(),
            false,
        ));
    }
    let mask = arguments(code, facades, function, args)?;
    no_defaults(mask, &function.name)?;
    let mut parameters = String::new();
    for parameter in &function.params {
        parameters.push_str(&parameter_descriptor(parameter)?);
    }
    let returned = descriptor(&function.return_type)?;
    // After the receiver's inline expansion the last line is reset, and the static call writes its
    // line again (as `call_static_member` does; derived from kotlinc output: `runCatching { h() }
    // .exceptionOrNull()` has `line 5` at the `exceptionOrNull-impl` call, probe `target/s22/m3.kt`).
    if call_line != 0 && code.line_reset_at == Some(code.line_count()) {
        let mapped = code.map_line(call_line);
        code.line_mark(mapped);
    }
    // A member of `kotlin.Result` has no mangled name (its parameters are not value classes), so
    // its static is `<name>-impl` (kotlinc: `Result.exceptionOrNull-impl`).
    let name = if class_name == "kotlin/Result" {
        format!("{}-impl", function.name)
    } else {
        method_name(function)
    };
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        class_name,
        name,
        format!("({underlying}{parameters}){returned}"),
        false,
    ));
    Ok(returned)
}

pub(super) fn call_static_member<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    let Owner::Class(declaring) = &function.owner else {
        return Err(format!(
            "{}: a member of a class is expected",
            function.name
        ));
    };
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true)?;
    // After an inline argument's expansion the last line is reset, and a static call writes its line
    // again even when it equals the last one (derived from kotlinc output: `Objects.requireNonNull(
    // s.replaceFirstChar { it })` has `line 4` at its `invokestatic`, probe `tests/pending/s15s4c`).
    if call_line != 0
        && args.iter().any(|argument| {
            matches!(argument, Argument::Value(Expr::Call { function, .. }) if function.flags.inline)
        })
        && code.line_reset_at == Some(code.line_count())
    {
        let mapped = code.map_line(call_line);
        code.line_mark(mapped);
    }
    // A Java member is called with the descriptor of its class file (`Integer.valueOf:(I)Ljava/lang/Integer;`),
    // not the one its Kotlin types map to: a `java.lang.Integer` result is the platform type `Int!`.
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/MethodSignatureMapper.kt:mapReturnType
    let descriptor = java_member_descriptor(function)?;
    let close = descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis");
    let return_part = &descriptor[close + 1..];
    let owner = declaring.internal_name();
    if mask == 0 {
        // A static method of a Java interface is an `InterfaceMethod` (`Comparator.comparing`, `Stream.of`).
        let interface = owner_is_interface(facades, declaring);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner,
            method_name(function),
            descriptor.clone(),
            interface,
        ));
    } else {
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner,
            format!("{}$default", method_name(function)),
            format!(
                "({}I{OBJECT_DESCRIPTOR}){return_part}",
                &descriptor[1..close]
            ),
            false,
        ));
    }
    Ok(return_part.to_owned())
}

/// The descriptor of a function as the JVM calls it: a Java member's is the class file's own, the
/// descriptor of its Kotlin types otherwise.
pub(super) fn java_member_descriptor(function: &FunctionSymbol<'_>) -> Result<String, String> {
    match (&function.origin, &function.jvm_descriptor) {
        (Origin::Java, Some(descriptor)) => Ok(descriptor.clone()),
        _ => function_descriptor(function),
    }
}

/// A library extension function: a static method of its facade whose first parameter is the
/// receiver. The receiver is passed as the parameter's type, cast when it is a subclass of it.
/// A call that is not inlined must not reach a function with a reified type parameter: its body is a stub
/// that throws `UnsupportedOperationException` at run time, and kotlinc always inlines it.
pub(super) fn refuse_reified_call(
    facades: &Module<'_>,
    function: &FunctionSymbol<'_>,
) -> Result<(), String> {
    if function.flags.inline
        && function
            .type_params
            .iter()
            .any(|id| facades.is_reified(*id))
    {
        return Err(format!(
            "{}: a call of a reified inline function that is not inlined is not lowered yet (row 15u24)",
            function.name
        ));
    }
    Ok(())
}

pub(super) fn call_static_extension<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    owner: &str,
    receiver: &Expr<'a>,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    let receiver_type = function.receiver.as_ref().ok_or_else(|| {
        format!(
            "{}: an extension function has a receiver type",
            function.name
        )
    })?;
    let wanted = descriptor(receiver_type)?;
    // A smart-cast receiver (`body` smart-cast to `StreamBody`) passed to an extension taking its
    // original supertype (`Body`) needs no cast, just like regular arguments in `push_argument`.
    let receiver = match receiver {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } if descriptor(&operand.ty()).ok().as_deref() == Some(wanted.as_str()) => operand.as_ref(),
        other => other,
    };
    // A receiver on the call's line is marked too when the last entry is another line (an inline
    // call's line written at its start): kotlinc's marks dedupe against the last line only.
    if call_line != 0
        && receiver.line() != 0
        && (receiver.line() != call_line
            || code.last_line() != Some(code.map_line(receiver.line())))
    {
        code.line(receiver.line());
    }
    // The slots of a platform receiver's value come after its check's temporary (a `vararg` array of
    // an `appendIfNotBlank` in a chain under `.append(..)`).
    let check_slots = reserve_platform_check(code, receiver, receiver_type);
    // A generic receiver of an erased one (`A.to`) is passed as the `Object` it is (`push_argument`).
    code.erased_argument =
        matches!(receiver_type, Type::Param { .. }) && wanted == OBJECT_DESCRIPTOR;
    // kotlinc passes the erased `Object[]` of a generic call to an extension on `Array<out T>` (`toList`) without
    // the cast to its array type (derived from kotlinc output, sweep `d15`: `interleave(..).toList()` has no
    // `checkcast`).
    if wanted == "[Ljava/lang/Object;" && matches!(receiver, Expr::Call { .. }) {
        code.erased_array_receiver = std::ptr::from_ref(receiver) as usize;
    }
    // A platform primitive of a Java call given as the erased receiver (`m.firstKey() to m.lastKey()`) is passed unread
    // (`raw_generic_argument`), as in `push_argument`.
    // A generic Kotlin call's platform primitive as the erased receiver is passed unread too (`id(t.firstKey()) to 1`,
    // derived from kotlinc output, probe `q2` of row 15u39g).
    code.raw_generic_argument = (matches!(receiver, Expr::Call { function: callee, .. }
        if matches!(callee.origin, Origin::Java) || matches!(callee.return_type, Type::Param { .. }))
        && matches!(receiver.ty(), Type::Flexible(..))
        && descriptor(&receiver.ty()).is_ok_and(|d| !d.starts_with('L'))
        && matches!(receiver_type, Type::Param { .. })
        && wanted == OBJECT_DESCRIPTOR)
    .then(|| std::ptr::from_ref(receiver) as usize);
    // A platform wrapper local (a destructured `Map.Entry` value kept boxed, `mark_platform_component`) given as the erased
    // receiver (`v to k`) is passed as its wrapper, with no unboxing and reboxing (derived from kotlinc output, probe
    // `target/probe-15u19aaaaa/p1`: `aload 14; aload 13; invokestatic TuplesKt.to`).
    code.keep_platform_wrapper = matches!(receiver, Expr::GetLocal { id, .. } if code.platform_parameters.contains(id))
        && matches!(receiver_type, Type::Param { .. })
        && wanted == OBJECT_DESCRIPTOR;
    code.call_nesting += 1;
    let pushed = expression(code, facades, receiver);
    code.call_nesting -= 1;
    code.keep_platform_wrapper = false;
    code.raw_generic_argument = None;
    code.erased_array_receiver = 0;
    if let Some(saved) = check_slots {
        code.free_temporaries(saved);
    }
    let mut pushed = pushed?;
    // An erased generic read as the receiver of a primitive extension (`it.value.dbl()` of a `Map.Entry<_, Int>`) is
    // checked under its getter and unboxed through `Number`, as kotlinc does (derived from kotlinc output, probe `p2`
    // `n`: `dup; ldc "<get-value>(...)"; checkNotNullExpressionValue; checkcast Number; intValue; invokestatic dbl`).
    pushed = unbox_erased_part(code, receiver, pushed, &wanted)?;
    // A primitive receiver of an erased type parameter or a reference type is boxed, as `push_argument`
    // boxes a primitive for an object parameter (`a to a * a`, `a.to(3)` on an `Int`: the `Pair` takes
    // `Integer`s). Derived from kotlinc output (probe `inlpair15u23`); the upstream rule was not fetched.
    if !pushed.starts_with('L')
        && !pushed.starts_with('[')
        && pushed != "V"
        && wanted.starts_with('L')
    {
        pushed = box_for(code, &pushed, &receiver.ty());
    } else if wanted.starts_with('L') && value_boxed_as(&receiver.ty(), &wanted) {
        // A value class receiver of an erased type parameter is boxed by its `box-impl` (`Sku("q").to(..)`), a nullable
        // one by a null check (derived from kotlinc output, probe q1 of row 15u40f2a).
        pushed = box_checked(code, &pushed, &receiver.ty());
    }
    check_platform_local(code, receiver, receiver_type);
    // A type-parameter receiver is not checked (`Duration.between(..).coerceAtLeast(..)`); derived from
    // kotlinc output (probe `genrecv15s8s`), the upstream rule was not fetched.
    if let Some(text) = platform_text(receiver)
        && (pushed.starts_with('L') || pushed.starts_with('['))
        && !is_nullable(receiver_type)
        && !matches!(receiver_type, Type::Param { .. })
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
        reified_platform_cast(code, &pushed);
    }
    if pushed != wanted {
        checkcast_parameter(code, receiver, &pushed, receiver_type)?;
    }
    if call_line != 0 && call_line != receiver.line() {
        code.line(call_line);
    }
    code.args_after_inline =
        matches!(receiver, Expr::Call { function, .. } if function.flags.inline);
    code.platform_comparator_argument =
        function.name == "sortedWith" && platform_element_source(receiver);
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true);
    code.platform_comparator_argument = false;
    let mask = mask?;
    mark_after_inline_receiver(code, receiver, args, call_line);
    let descriptor = function_descriptor(function)?;
    let return_part = descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned();
    if mask == 0 {
        let mut target_name = method_name(function);
        if function.visibility == kt_front::symbols::Visibility::Private
            && matches!(function.origin, Origin::Source { .. })
            && code.owner != owner
        {
            let mut names = vec!["$receiver".to_owned()];
            names.extend(function.params.iter().map(|p| p.name.clone()));
            facades.request_member_at(
                owner,
                crate::access::Synthetic::StaticCall {
                    name: target_name.clone(),
                    descriptor: descriptor.clone(),
                    names,
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            target_name = crate::access::call_accessor(&target_name);
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.to_owned(),
            target_name,
            descriptor,
            false,
        ));
    } else {
        // A call that leaves parameters to their defaults goes through the library's `$default`.
        let parameters = &descriptor[..descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis")];
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.to_owned(),
            format!("{}$default", method_name(function)),
            format!("{parameters}I{OBJECT_DESCRIPTOR}){return_part}"),
            false,
        ));
    }
    Ok(return_part)
}

/// A static method of a Java class: the class is named by its internal name, and the descriptor
/// comes from the parameter and return types.
/// A `@JvmStatic` member of a companion, called through the class name: an instance call on the
/// companion, which kotlinc reads from its outer class's field.
pub(super) fn call_companion_static<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    companion: &str,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    let (outer, field) = facades
        .companion_of(companion)
        .ok_or_else(|| format!("{}: a companion is expected", function.name))?;
    code.insn(Insn::Field(
        op::GETSTATIC,
        outer,
        field,
        format!("L{companion};"),
    ));
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true)?;
    no_defaults(mask, &function.name)?;
    let descriptor = function_descriptor(function)?;
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        companion.to_owned(),
        method_name(function),
        descriptor.clone(),
        false,
    ));
    Ok(descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned())
}

/// A call of a local function, which is a static method of its file's facade (see `lower_function`).
/// The descriptor a `toX()` conversion of a primitive gives, by the name of the conversion.
pub(super) fn primitive_conversion_target(name: &str) -> Option<&'static str> {
    match name {
        "toByte" => Some("B"),
        "toShort" => Some("S"),
        "toChar" => Some("C"),
        "toInt" => Some("I"),
        "toLong" => Some("J"),
        "toFloat" => Some("F"),
        "toDouble" => Some("D"),
        _ => None,
    }
}

/// Converts the primitive on the stack from `source` to the primitive `target`, by the instructions
/// kotlinc uses (`i2b`, `l2i` then `i2s`). `B`, `S` and `C` are ints on the stack.
pub(super) fn convert_primitive<'a>(code: &mut Code<'a>, source: &str, target: &str) {
    let mut from = match source {
        "B" | "S" | "C" => "I",
        other => other,
    };
    let steps: &[(&str, i32)] = match (from, target) {
        (a, b) if a == b => &[],
        ("I", "J") => &[("J", op::I2L)],
        ("I", "F") => &[("F", op::I2F)],
        ("I", "D") => &[("D", op::I2D)],
        ("J", "I") => &[("I", op::L2I)],
        ("J", "F") => &[("F", op::L2F)],
        ("J", "D") => &[("D", op::L2D)],
        ("F", "I") => &[("I", op::F2I)],
        ("F", "J") => &[("J", op::F2L)],
        ("F", "D") => &[("D", op::F2D)],
        ("D", "I") => &[("I", op::D2I)],
        ("D", "J") => &[("J", op::D2L)],
        ("D", "F") => &[("F", op::D2F)],
        _ => &[],
    };
    for (next, opcode) in steps {
        code.op(*opcode);
        from = next;
    }
    // A narrower integer type is the int conversion of its value.
    let narrow = match target {
        "B" => Some(op::I2B),
        "S" => Some(op::I2S),
        "C" => Some(op::I2C),
        _ => None,
    };
    if let Some(opcode) = narrow {
        if from == "J" || from == "F" || from == "D" {
            let to_int = match from {
                "J" => op::L2I,
                "F" => op::F2I,
                _ => op::D2I,
            };
            code.op(to_int);
        }
        if !(source == target) {
            code.op(opcode);
        }
    }
}

pub(super) fn call_local<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    key: u32,
    receiver: Option<&Expr<'a>>,
    args: &[Argument<'a>],
) -> Result<String, String> {
    let (owner, name, captures) = facades.local_function(key).ok_or_else(|| {
        format!(
            "{}: a local function is called before it is lowered",
            function.name
        )
    })?;
    for capture in &captures {
        match capture {
            Capture::Local { id, .. } => {
                load_capture(code, *id)?;
            }
            // The enclosing member's `this`: the caller's own `this` (a parameter of the caller when it is a
            // local function too).
            Capture::This => {
                load_current_this(code)?;
            }
            Capture::Receiver { .. } => {
                return Err(format!(
                    "{}: a local function that takes a receiver is not lowered yet",
                    function.name
                ));
            }
        }
    }
    if let Some(receiver) = receiver {
        let receiver_type = function.receiver.as_ref().ok_or_else(|| {
            format!(
                "{}: an extension function has a receiver type",
                function.name
            )
        })?;
        let pushed = expression(code, facades, receiver)?;
        let wanted = descriptor(receiver_type)?;
        if pushed != wanted {
            checkcast_parameter(code, receiver, &pushed, receiver_type)?;
        }
    }
    let mask = arguments(code, facades, function, args)?;
    no_defaults(mask, &function.name)?;
    let descriptor =
        crate::facade::with_local_captures(&function_descriptor(function)?, &captures, &owner)?;
    // A local function is private to its owner, so a class other than the owner calls it through the owner's
    // `access$<name>` (kotlinc's `SyntheticAccessorLowering`, derived from kotlinc output: probes `r44g3c`,
    // `MainKt.access$make$inc(Ref$IntRef)` called by `MainKt$make$o$1`).
    let mut target = name.clone();
    if code.owner != owner {
        let mut names = facades.local_capture_names(key);
        if function.receiver.is_some() {
            names.push("$receiver".to_owned());
        }
        names.extend(function.params.iter().map(|param| param.name.clone()));
        facades.request_member_at(
            &owner,
            crate::access::Synthetic::StaticCall {
                name: name.clone(),
                descriptor: descriptor.clone(),
                names,
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        target = crate::access::call_accessor(&name);
    }
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        owner,
        target,
        descriptor.clone(),
        false,
    ));
    Ok(descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned())
}

pub(super) fn call_static<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    owner: &str,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true)?;
    no_defaults(mask, &function.name)?;
    let descriptor = java_member_descriptor(function)?;
    // A static method of a Java interface is an `InterfaceMethod` (`Comparator.comparing`).
    let interface = facades.is_interface(owner);
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        owner.to_owned(),
        facades.method_name_of(method_name(function)),
        descriptor.clone(),
        interface,
    ));
    Ok(descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned())
}

pub(super) fn call_source_function<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    file: usize,
    args: &[Argument<'a>],
    line: u32,
) -> Result<String, String> {
    let facade = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the function is unknown", function.name))?;
    // The line that the call's statement wrote where its first argument, an empty `vararg` array, starts is
    // left out: kotlinc's line of the statement starts at the call (`println(sumVararg())`, probe `forvararg15u7a`).
    // An empty `arrayOf<E>()` given as a value is the same as an empty `vararg` (`largest(arrayOf<Long>())`).
    let empty_first = starts_with_empty_vararg(args)
        || matches!(args.first(), Some(Argument::Value(value)) if is_empty_array_of(value));
    let array_start = code.insns.len();
    let reset_before = (code.line_reset_at, code.source_reset_at);
    let mask = arguments_with_lines(code, facades, function, args, line, true, true)?;
    if empty_first {
        // The statement's entry is at the array's start when only labels lie between it and the array.
        if let Some(&(label, _)) = code.lines.last()
            && code.insns[..array_start]
                .iter()
                .rev()
                .take_while(|insn| matches!(insn, Insn::Label(_)))
                .any(|insn| matches!(insn, Insn::Label(found) if *found == label))
        {
            code.lines.pop();
        }
        // An empty `vararg` array emits no line of its own, so the call's line is set at the call. A default
        // after the array already set it at its placeholder (`push_argument.rs`, `Argument::Default`).
        let marked_by_default = args.iter().any(|a| matches!(a, Argument::Default))
            && code.lines.last().is_some_and(|&(label, found)| {
                found == line
                    && code.insns[array_start..]
                        .iter()
                        .any(|insn| matches!(insn, Insn::Label(l) if *l == label))
            });
        if !marked_by_default {
            code.line(line);
        }
    }
    let descriptor = function_descriptor(function)?;
    let return_part = descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned();
    if mask == 0 {
        // An argument that expanded an inline call resets kotlinc's last line, so the invoke marks the call's
        // line again even when the last entry is the same line (`f(list.sumOf { it })` on one line: `line 4`
        // at the `invokestatic f` after the lambda's `line 4`, derived from kotlinc output, probe `p1`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
        mark_after_inline_arguments(code, facades, args, line, reset_before);
        let mut target_name = facades.method_name_of(method_name(function));
        if function.visibility == kt_front::symbols::Visibility::Private && code.owner != *facade {
            let names = function.params.iter().map(|p| p.name.clone()).collect();
            facades.request_member_at(
                facade,
                crate::access::Synthetic::StaticCall {
                    name: target_name.clone(),
                    descriptor: descriptor.clone(),
                    names,
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            target_name = crate::access::call_accessor(&target_name);
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade.clone(),
            target_name,
            descriptor,
            false,
        ));
    } else {
        // A call with defaults passes the mask of the defaulted parameters and a `null` marker to
        // the `$default` method, which computes the defaults and calls the function.
        let parameters = &descriptor[..descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis")];
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade.clone(),
            format!("{}$default", method_name(function)),
            format!("{parameters}I{OBJECT_DESCRIPTOR}){return_part}"),
            false,
        ));
        return Ok(return_part);
    }
    Ok(return_part)
}

/// A non-safe call or property access of a Kotlin declaration, the form a safe access on a known non-null
/// receiver takes once folded (`val t: String? = "abc"; t?.length`). A platform (`Int!`) value is not one.
pub(super) fn folded_safe_access(value: &Expr<'_>) -> bool {
    match value {
        Expr::Call {
            safe: false,
            function,
            ty,
            ..
        } => !matches!(function.origin, Origin::Java) && !matches!(ty, Type::Flexible(..)),
        Expr::GetProperty {
            safe: false, ty, ..
        } => !matches!(ty, Type::Flexible(..)),
        _ => false,
    }
}

/// `println(value)` on `System.out` (or `print`, with `method`). A parameter or local is loaded after
/// `System.out`; an `Int` that is not one goes through a temporary local; any other value is computed
/// first and `swap` puts the stream under it.
pub(super) fn println<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    args: &[Argument<'a>],
    line: u32,
    method: &str,
) -> Result<String, String> {
    // A local or a parameter argument leaves an orphan in-place end marker (`note_orphan_print`). Not in an inline
    // lambda's body: kotlinc lowers that body as its own method, which is inlined after its markers are stripped.
    // A shared local is read from its `Ref` cell (`getfield`), which is no read of the slot (row 15r44g4).
    if let [Argument::Value(Expr::GetLocal { id, .. })] = args
        && *id != STACKED
        && code.library_depth == 0
        && !code.shared_locals.contains(id)
        && !code.lateinit_locals.contains(id)
    {
        note_orphan_print(code);
    }
    // `println()` with no argument is `System.out.println()`, the `()V` overload (derived from kotlinc output:
    // `getstatic System.out; invokevirtual println:()V`, a statement with no value; fixture probe `pl`).
    if args.is_empty() && method == "println" {
        code.statement_call = false;
        code.call_discarded = false;
        code.insn(Insn::Field(
            op::GETSTATIC,
            "java/lang/System".to_owned(),
            "out".to_owned(),
            "Ljava/io/PrintStream;".to_owned(),
        ));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/io/PrintStream".to_owned(),
            "println".to_owned(),
            "()V".to_owned(),
            false,
        ));
        return Ok("V".to_owned());
    }
    let [Argument::Value(value)] = args else {
        return Err("println takes one argument in this back end".to_owned());
    };
    // The `println` call is a statement, but its argument is used: an inline call of the argument is not a
    // discarded value (derived from kotlinc output, fixture `printlnwide15u22c`: `println(runCatching { 5 }.getOrNull())`).
    code.statement_call = false;
    code.call_discarded = false;
    let out = |code: &mut Code<'a>| {
        code.insn(Insn::Field(
            op::GETSTATIC,
            "java/lang/System".to_owned(),
            "out".to_owned(),
            "Ljava/io/PrintStream;".to_owned(),
        ));
    };
    let print = |code: &mut Code<'a>, parameter: &str| {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/io/PrintStream".to_owned(),
            method.to_owned(),
            format!("({parameter})V"),
            false,
        ));
    };
    // A value an anonymous object captured is its field, which is computed first as other values
    // are (derived from kotlinc output, `anondelegjava15s1a2`).
    // A custom setter's backing field is read as a value that is computed first (`getfield; istore_2`).
    // A local of a platform type of a primitive (`val x = Integer.valueOf(3)`) is unboxed to be passed, so it
    // goes through a temporary as a computed value does (kotlinc: `iload_0; istore_1; getstatic; iload_1`).
    // A value class is printed as its `box-impl` (`println(Object)`), not as its underlying primitive,
    // so it is never read by this fast path (derived from kotlinc output, fixture uprint15u13f1).
    // A shared local (`Ref.IntRef`, a captured `var`) is read through its cell, a computed value
    // (derived from kotlinc output, sweep `s62`: `aload_0; getfield element; istore_2; getstatic; iload_2`).
    // A `lateinit` local is read through its check, a computed value (derived from kotlinc output, probe `k2`:
    // `aload; getstatic; swap; println`, row 15u40k).
    // The extension receiver of a function is a parameter, so it is loaded after `System.out` too (derived from
    // kotlinc output, probe `f16` of row 15s4i16f: `getstatic; aload_0; invokevirtual`). Not in a lambda's body.
    // The receiver of an inlined receiver lambda is a local of the lambda's body, even in a lambda (row 15u21a5: `println(this)`
    // in a user inline body inside a lambda, probe `x`: `getstatic; aload_3; invokevirtual`, derived from kotlinc output).
    let receiver_parameter = matches!(
        value,
        Expr::This {
            target: kt_front::fir::ThisTarget::Receiver(key),
            ..
        } if !code.is_lambda || code.inline_receivers.contains_key(key)
    );
    if (receiver_parameter
        || matches!(value, Expr::GetLocal { id, .. }
        // A value an inlined lambda's copy captured (`$k$inlined`) is read in place too, as a parameter is (derived from
        // kotlinc output, probe `p5`: `getstatic; aload_0; getfield $k$inlined; invokevirtual println`, row 15h243a). A
        // copied cell (`$hits$inlined`, a `Ref`) is read through its element, a computed value (probe `p10`).
        if (code.slots.contains_key(id)
            || !code.captured_fields.contains_key(id)
            || code.captured_fields.get(id).is_some_and(|(field, cell)| {
                field.ends_with("$inlined") && !crate::code::is_cell(cell)
            }))
            && !code.shared_locals.contains(id)
            && !code.lateinit_locals.contains(id)
            && !code.defaulted_locals.contains(id)
            && !code.backing_field.as_ref().is_some_and(|field| field.local == *id)))
        && !(matches!(value.ty(), Type::Flexible(..))
            && descriptor(&value.ty()).is_ok_and(|d| !d.starts_with('L'))
            // A local a generic member's result made non-null (`val g = al.get(1)`) is an `int`, not a platform value.
            && !matches!(value, Expr::GetLocal { id, .. } if matches!(code.types.get(id), Some(Type::Class { nullable: false, .. })))
            // A loop variable of a primitive element of a Java collection (`for (v in arrayList)` over `ArrayList<Int>`)
            // is a platform `Int!` stored unboxed in its loop slot, which kotlinc reads in place (derived from kotlinc
            // output, fixture `loopprint15u41k3e`: `istore_3; getstatic; iload_3`). A `val` of a platform wrapper is not.
            && !matches!(value, Expr::GetLocal { id, .. } if code.unboxed_loop_locals.contains(id)))
        // A boxed parameter of a primitive type (`Optional<Int>.ifPresent { n -> println(n) }`, the `Integer`
        // slot of `Int`) is unboxed into a temporary, as a computed value is (derived from kotlinc output,
        // probe `oi` of row 15s4i11: `aload_0; intValue; istore_1; getstatic; iload_1`).
        && !matches!(value, Expr::GetLocal { id, .. }
            if code.slots.get(id).is_some_and(|(_, d)| d.starts_with('L'))
                && descriptor(&value.ty()).is_ok_and(|d| d.len() == 1 && d != "V"))
        && !is_primitive_value_class(&value.ty())
        // A value class stored unboxed is boxed through a temporary (`box-impl`). A local or a parameter that holds its
        // box (`val b: Port? = ..`, a `Port?` parameter) is read in place, as kotlinc does: `getstatic; aload_1; println`
        // (derived from kotlinc output, fixture `vcelvis15u40f3`).
        && !(is_module_value_class(&value.ty())
            && !matches!(value, Expr::GetLocal { id, .. }
                if code.slots.get(id).is_some_and(|(_, d)| {
                    matches!(&value.ty(), Type::Class { id: class, .. }
                        if *d == format!("L{};", class.internal_name()))
                })))
        && !is_non_null_result(&value.ty())
    {
        out(code);
        let pushed = expression(code, facades, value)?;
        let pushed = box_short_byte(code, pushed);
        print(code, &print_parameter(&pushed, &value.ty())?);
        return Ok("V".to_owned());
    }
    // A lambda's box of a value class over a primitive is loaded after `System.out`, and passed to `println(Object)` as
    // it is (derived from kotlinc output, probe `s15u40e4a`: `getstatic; aload_0; println`).
    if matches!(value, Expr::GetLocal { .. }) && lambda_box_local(code, value).is_some() {
        out(code);
        code.println_call = std::ptr::from_ref(value) as usize;
        let pushed = expression(code, facades, value);
        code.println_call = 0;
        print(code, &print_parameter(&pushed?, &value.ty())?);
        return Ok("V".to_owned());
    }
    let saved = code.save_slots();
    // An `Int` value of an inline call that returns its type parameter `R` (`println(with("abc") { length })`)
    // takes its result temporary before the call's expansion: kotlinc's receiver and marker come after it. The
    // temporary is freed and taken again below, at the same slot. Derived from kotlinc output (fixture
    // `gapinit15u14a3j1`: `astore_1` receiver, `istore_0` result).
    // The first value (the receiver, or `with`'s receiver argument) is stored in a temporary: a local read in
    // place (`xs.first { }`) and a function value inlined as it is (`runIt(c::code)`) are not.
    // A call result as the receiver takes no result temporary first: kotlinc's result takes the first slot the
    // receiver's temporaries free (`println(listOf(1, 2).let { it.size })`: the `listOf` vararg array `astore_0`,
    // the receiver `astore_1`, the `Int` `istore_0`; `println(with(listOf(1, 2)) { size })` alike; probes `q2c`, `q2d`).
    // A property read as the receiver is a computed value too (`Op.entries.fold(1) { .. }`: `getEntries; checkcast;
    // astore_0`, then the `Int` result in the slot the receiver's temporaries free; derived from kotlinc output, fixture
    // `foldentry15u35d4a`).
    let stored_first = |first: &Expr| {
        !matches!(
            first,
            Expr::GetLocal { .. }
                | Expr::CallableReference { .. }
                | Expr::Lambda { .. }
                | Expr::Call { .. }
                | Expr::GetProperty { .. }
        )
    };
    // A primitive receiver of `run` is always stored (its lambda's `this` slot), a local too (probe `h/p2`: `istore_1`
    // result, then the receiver copy at slot 2).
    // A primitive receiver of `let` takes the same order (`println(a.let { it + 1 })`, probe `u6`: `istore_1` result,
    // `istore_2` `it` copy, `istore_3` marker; derived from kotlinc output, `-Xno-optimize` and optimized alike).
    let primitive_run_first = |function: &FunctionSymbol<'_>, first: &Expr| {
        // A call receiver takes no result temporary first (`println(5.also { }.let { it + 1L })`, fixture `also15u36o2`).
        // An `Int` receiver only: a `Long` receiver's result takes two slots (`println(b.let { it * 2 })`, row 15u22c7baa).
        let let_of_int_local = function.name == "let"
            && !matches!(first, Expr::Call { .. })
            && descriptor(&first.ty()).is_ok_and(|d| d == "I");
        // A primitive `with` argument takes the result temporary first, as a constant does (`println(with(f()) { this + 1 })`,
        // probes `target/probe-15u22c6ba/g3/v3`, `v4`, `v7`, row 15u22c6ba; derived from kotlinc output).
        (function.name == "run" || function.name == "with" || let_of_int_local)
            && descriptor(&first.ty()).is_ok_and(|d| !d.starts_with(['L', '[']))
    };
    let result_first = matches!(value, Expr::Call { function, dispatch, extension, args, .. }
    if function.flags.inline
        && matches!((&function.return_type, &function.receiver),
            (Type::Param { id: returned, .. }, receiver)
                if !matches!(receiver, Some(Type::Param { id, .. }) if id == returned))
        && match extension.as_deref().or(dispatch.as_deref()) {
            Some(first) => stored_first(first) || primitive_run_first(function, first),
            None => matches!(args.first(), Some(Argument::Value(first)) if stored_first(first) || primitive_run_first(function, first)),
        })
        && descriptor(&value.ty()).is_ok_and(|d| d == "I" || d == "J");
    // A `Long` result takes one slot here too, not two (kotlinc's `lstore_0` before the receiver's `istore_1`; `letalso15u46bcaaba`).
    if result_first {
        code.temporary("I");
    }
    // A primitive elvis (`println(listOf(3, -1).minOrNull() ?: 0)`) takes one temporary slot before its value is computed,
    // and the array of a vararg inside it takes the next one; the result is stored in that slot afterwards (derived from
    // kotlinc output, `println(listOf(3, -1).minOrNull() ?: 0)`: `anewarray; astore_1`, then `istore_0`; fixture `elvis15u36q`).
    let elvis_result = matches!(value, Expr::Elvis { .. })
        && descriptor(&value.ty()).is_ok_and(|d| !d.starts_with('L') && d != "V");
    if elvis_result {
        code.temporary(OBJECT_DESCRIPTOR);
    }
    code.println_call = std::ptr::from_ref(value) as usize;
    // The value goes to `println(Object)` as is: an inline call's result is not cast to its class
    // (derived from kotlinc output, `println(xs.maxByOrNull { it.length })`: no `checkcast String`).
    code.erased_argument = matches!(value, Expr::Call { .. });
    let entries_before = code.lines.len();
    let reset_before = code.line_reset_at;
    // A platform wrapper local given as the value is checked before its unboxing (`load_local`); kotlinc checks it
    // once per slot, as a primitive argument (derived from kotlinc output, fixture `platloop15u41k3c`).
    code.check_platform_load =
        matches!(value, Expr::GetLocal { id, .. } if code.platform_parameters.contains(id));
    // `println(Object)` is an `Object` consumer of an inline call of a value class (`println(id(s))`, see `expand_with`).
    code.inline_object_sink = is_inline_value(facades, value) && is_module_value_class(&value.ty());
    // An inline `let`-like call on a local read in place (`println(b?.let { a + it })`): its receiver keeps the gap that
    // `expand_call` reserves for a local's initializer (`in_place_let_receiver`). Derived from kotlinc output, sweep `a03`.
    // A primitive receiver of `run` (`println(5.run { this + 1 })`, probe `h/p1`) is a constant too: the flag only reaches
    // the `run` refusal in `library::expand_call` for it.
    code.println_argument_call = matches!(value, Expr::Call { function, extension, dispatch, .. }
        if function.flags.inline && matches!(extension.as_deref().or(dispatch.as_deref()), Some(Expr::GetLocal { .. }))
            || function.name == "run" && extension.as_deref().or(dispatch.as_deref()).is_some_and(|first| descriptor(&first.ty()).is_ok_and(|d| !d.starts_with(['L', '['])))
    );
    code.println_inline_call =
        matches!(value, Expr::Call { function, .. } if function.flags.inline);
    // A primitive inline call printed as its own type is `println(I)`, so its value is not boxed (row 15u21a5aa).
    code.inline_result_primitive = crate::inline::is_primitive_inline_call(value);
    // A `with` whose result is a `Char` or a `Boolean`, printed: kotlinc's result temporary takes the first slot (as an
    // `Int` result does), and it marks the call's line at the store of that temporary, which is not written yet
    // (`line 3: 7` at `istore_0` in probes `c1`, `c9`, `c11`). Not lowered (row 15u22c6bc).
    if matches!(value, Expr::Call { function, args, .. } if function.name == "with"
        && matches!(args.first(), Some(Argument::Value(first))
            if descriptor(&first.ty()).is_ok_and(|d| !d.starts_with(['L', '['])))
    ) && matches!(descriptor(&value.ty()).as_deref(), Ok("C" | "Z"))
    {
        return Err(
            "a `with` result of `Char` or `Boolean` printed is not lowered yet (row 15u22c6bc)"
                .to_owned(),
        );
    }
    let pushed = expression(code, facades, value);
    code.inline_result_primitive = false;
    code.println_inline_call = false;
    code.println_argument_call = false;
    code.inline_object_sink = false;
    code.check_platform_load = false;
    code.erased_argument = false;
    code.println_call = 0;
    let pushed = pushed?;
    // A call's result is cast to its type for the use of a value, and `println` takes an `Object`.
    // An inline call's value is not cast by its call, so the cast before it is not the call's own.
    // A shared reference local is read from its cell's `Object` field, which `println(Object)` takes
    // as it is (derived from kotlinc output, sweep `s62`: `getfield element; getstatic; swap`, no `checkcast String`).
    // A `lateinit` cell is checked and cast by its read (row 15u40k1), so it is not this case.
    let cell_value = matches!(value, Expr::GetLocal { id, .. } if code.shared_locals.contains(id) && !code.lateinit_locals.contains(id));
    let pushed = if (matches!(value, Expr::Call { function, .. } if !function.flags.inline)
        || cell_value)
        && code.drop_checkcast()
    {
        OBJECT_DESCRIPTOR.to_owned()
    } else {
        pushed
    };
    // A generic member's erased `Object` of a primitive type (`println(p.first)` of a `Pair<Int, Int>`) is unboxed
    // before the call, as kotlinc does: `getFirst; checkcast Number; intValue`, then a temporary and `println(I)`.
    // The same unbox as a local stored from a generic member (`unbox_erased_part`). Derived from kotlinc output, probe
    // `g1` (row 15u11e1).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    // A value class (`UInt` of `listOf(4u).first()`) is boxed by its own `box-impl`, not a `Number`, so it is not
    // unboxed here (sweep `s15u13f1a`, `s15u13f3`: `checkcast Number` of a `kotlin.UInt` fails).
    let pushed = match descriptor(&value.ty()) {
        Ok(wanted)
            if !is_primitive_value_class(&value.ty())
                && !is_module_value_class(&value.ty())
                && !java_value_class_call(value) =>
        {
            unbox_erased_part(code, value, pushed, &wanted)?
        }
        _ => pushed,
    };
    // The erased value of a `Result`'s `getOrThrow()` is unboxed into the printed temporary, and the temporary's store
    // marks no line: the expansion's entry at its unboxing is dropped (kotlinc: `checkcast Number; intValue; istore_1;
    // getstatic`, probe `p3` of row 15u39e12b1, fixture `15u39e12b1`).
    if matches!(value, Expr::Call { function, extension, dispatch, .. }
        if crate::library::is_result_erased_member(extension.as_deref().or(dispatch.as_deref()), function.name.as_str()))
        && code.lines.len() >= 2
        && code.last_line() == Some(code.map_line(value.line()))
    {
        code.lines.pop();
        code.line_after_expansion = false;
    }
    // A call of a platform type of a primitive (`a()` of `Int!`, its declared result the wrapper) is read as
    // the primitive for `println(Int)`, which kotlinc picks: `dup; checkNotNullExpressionValue("a(...)")`,
    // `checkcast Number; intValue`.
    // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/calls/ (println overload of a platform Int)
    let pushed = match value {
        Expr::Call { function, .. }
            if !matches!(function.origin, Origin::Java)
                && let Ok(wanted) = descriptor(&value.ty())
                && !wanted.starts_with('L')
                && wanted != "V"
                && pushed == crate::lambda::boxed(&wanted) =>
        {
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
            crate::lambda::unbox_result(code, &wanted)?
        }
        _ => pushed,
    };
    // A value class value is boxed by its `box-impl` before `println(Object)`. A local or a parameter is
    // boxed into a temporary, as kotlinc does (`iload_0; box-impl; astore_1; getstatic; aload_1`); a computed
    // value is boxed on the stack and swapped under the stream (`invokestatic direct; box-impl; getstatic; swap`).
    // A value class of the module (over a `String`) is boxed by its `box-impl` too; a nullable one is boxed only
    // when it is not `null` (derived from kotlinc output, fixture vctemplate15u5c2: `aload_1; dup; ifnull L;
    // box-impl; goto E; L: pop; aconst_null; E:`).
    let module_class = is_module_value_class(&value.ty());
    // A non-null `kotlin.Result` is boxed by its `box-impl` before `println(Object)` too: `println(r)` of a local is
    // `aload_0; box-impl; astore_1; getstatic; aload_1` (derived from kotlinc output, row 15u39c).
    // A lambda's box of a value class over a primitive is passed as it is (`aload_0; println`), not boxed again into a
    // temporary (derived from kotlinc output, probe `s15u40e4a`: `println(it)` of a `(Qty) -> Unit` lambda).
    let lambda_box =
        matches!(value, Expr::GetLocal { .. }) && lambda_box_local(code, value).is_some();
    // A nullable `kotlin.Result` local read through a smart cast (`t!!`, `if (t != null)`) is still its box: kotlinc
    // passes it as it is (`aload_1; getstatic; swap; println`, probe `q7` of row 15u39c1a1a). Boxing it again printed
    // `Success(Success(x))`.
    let value_class = !lambda_box
        && ((is_primitive_value_class(&value.ty()) && !pushed.starts_with('L'))
            || module_class
            || (is_non_null_result(&value.ty()) && !is_boxed_nullable_result(code, value)));
    // A nullable value class already read as its `Object` (an erased generic call, `println(onlyOne(xs))`) is the box
    // already: kotlinc passes it as it is, with no null check (derived from kotlinc output, probe `a8`, sweep `d01`).
    // A safe access of a nullable value class (`println(e?.id)` over `Long`) is already its box, null-checked by the
    // access itself: kotlinc passes it as it is, with no second null check (derived from kotlinc output, sweep
    // `s15u39e10a2b1n`, probe `evid15u39e10a2b2ca`: `dup; ifnull; box-impl; goto; pop; aconst_null; getstatic`).
    let already_boxed = module_class
        && is_nullable(&value.ty())
        && matches!(value.ty(), Type::Class { id, .. } if pushed == format!("L{};", id.internal_name()));
    let pushed = if already_boxed {
        pushed
    } else if module_class && is_nullable(&value.ty()) && pushed != OBJECT_DESCRIPTOR {
        let null = code.new_label();
        let end = code.new_label();
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNULL, null));
        let boxed = box_for(code, &pushed, &value.ty());
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        code.op(op::POP);
        code.op(op::ACONST_NULL);
        code.mark(end);
        boxed
    } else if value_class {
        // A value class read by an inline expansion (`println(b.toUByte())`) is boxed by its `box-impl` after the
        // expansion's end, which writes no line of its own: kotlinc has no entry at the `box-impl` (derived from
        // kotlinc output, probe `p6` of 15u45b4: `line 5: 0`, `line 5: 8`, no entry at the box).
        if matches!(value, Expr::Call { function, .. } if function.flags.inline) {
            code.drop_line_at_end(line);
        }
        box_for(code, &pushed, &value.ty())
    } else if folded_safe_access(value) && is_nullable(&value.ty()) && !pushed.starts_with('L') {
        // A non-safe access of a nullable type that pushes a primitive: a safe call on a `val` known to be non-null
        // (`val t: String? = "abc"; println(t?.length)`) is folded to the plain call, and its `Int?` is boxed for
        // `println(Object)` (derived from kotlinc output, probe `q5a1`: `invokevirtual length; invokestatic valueOf`).
        box_for(code, &pushed, &value.ty())
    } else {
        pushed
    };
    // A `Unit` value that pushes nothing (`println(pick(true))` of a `Unit` function) is the `Unit` object after
    // the call, as kotlinc pushes it: `invokestatic; getstatic kotlin/Unit.INSTANCE; getstatic System.out; swap`
    // (derived from kotlinc output, probe `r19a`).
    let pushed = if pushed == "V" && is_unit(&value.ty()) {
        code.insn(Insn::Field(
            op::GETSTATIC,
            "kotlin/Unit".to_owned(),
            "INSTANCE".to_owned(),
            "Lkotlin/Unit;".to_owned(),
        ));
        "Lkotlin/Unit;".to_owned()
    } else {
        pushed
    };
    // A value of a function of the module that is inlined ends with a `nop` (its expansion has a nested one or a
    // lambda), and kotlinc keeps such a value in a temporary too.
    // A folded unsigned conversion (`(-1).toUInt()`) is a constant, not an inline expansion.
    // An inline call with no lambda (`s?.uppercase()`) expands without a marker, so it has no `nop` and is
    // a computed value on the stack (`getstatic; swap`), as kotlinc writes it (derived from kotlinc output, `sweep y12`).
    // An `@InlineOnly` getter read (`x.absoluteValue`) is an expansion too: kotlinc stores its value as an inline
    // call's, and writes the line again after the store (derived from kotlinc output, probe u15b). A `Char`
    // receiver (`Char.code`) keeps its own line rule above.
    let inlined_getter = matches!(
        value,
        Expr::GetProperty { property: kt_front::fir::PropertyTarget::Property(symbol), extension: Some(receiver), .. }
            if !is_constant_char_expr(receiver)
                && !symbol.receiver.as_ref().is_some_and(|ty| descriptor(ty).is_ok_and(|d| d == "C"))
                && crate::library::is_inline_only_getter(facades, symbol)
    );
    let inlined_value = (inlined_getter
        || matches!(
            value,
            Expr::Call { function, safe, args, .. }
                if function.flags.inline
                    && !(*safe && !args.iter().any(|argument| matches!(argument, Argument::Value(Expr::Lambda { .. }))))
        ))
        && folded_unsigned_conversion(value, facades).is_none()
        && !unsigned_division(value)
        // A folded inline call (`(-13).mod(4)`, `Int.floorDiv`) is one constant: no expansion writes a line here.
        && folded_call(value, facades).is_none();
    // A value class local boxed for the call: kotlinc writes the line of the call where the inline body
    // starts (at `getstatic`), not at the statement's start, since the box writes no line of its own. The
    // statement's entry, written before the argument, is replaced (derived from kotlinc output, fixture uprint15u13f1).
    let value_class_local = value_class && matches!(value, Expr::GetLocal { .. });
    let statement_line = code.map_line(line);
    if value_class_local
        && code.lines.len() == entries_before
        && code
            .lines
            .last()
            .is_some_and(|&(_, entry)| entry == statement_line)
        && code.pinned_line != Some(code.lines.len() - 1)
    {
        code.lines.pop();
    }
    if is_primitive_int(&pushed)
        || matches!(pushed.as_str(), "J" | "D" | "F")
        || value_class_local
        || (matches!(value, Expr::GetLocal { .. })
            && matches!(value.ty(), Type::Flexible(..))
            && width_one(&pushed))
        || (is_control_flow(value)
            && width_one(&pushed)
            && (when_argument_stored(value, line)
                || (!matches!(value, Expr::When { .. }) && !pushed.starts_with('L'))))
        || (inlined_value
            && width_one(&pushed)
            && !(safe_inline_object(value) && pushed.starts_with('L')))
    {
        // The value is on the stack, so the argument's own temporaries (the array of a `vararg` argument,
        // `println(lengths(arrayOf("x", "yz")))`) are free: the printed value's temporary takes their slot.
        // Derived from kotlinc output (sweep `s111`: `astore_0` of the array, then `istore_0` of the result).
        code.free_temporaries(saved);
        let temporary = code.temporary(&pushed);
        if inlined_value {
            code.drop_line_at_end(line);
            // A `Boolean` expansion (`isEmpty()`) ends its branches with an optional `nop` that kotlinc's cleanup drops,
            // so the entry before it goes too (derived from kotlinc output: probes `v1`, `q3`; an `Int` one, `with(..) { length }`,
            // keeps its entry).
            if pushed == "Z" || pushed == "C" {
                code.drop_line_at_end_past_optional_nop(line);
            }
        }
        code.store(&pushed, temporary);
        if inlined_value {
            // kotlinc marks the call's line again after an inline expansion (`line 2: 10` at
            // `getstatic`, derived from kotlinc output of `println("x".apply { })`).
            code.line_again(line);
        } else if is_control_flow(value) || value_class_local {
            code.line(line);
        } else {
            // A value that expanded an inline function (`c.code`) reset kotlinc's last line, so the call's line
            // is written again at `getstatic` (derived from kotlinc output, probe s11 `println(c.code)`).
            let expanded = matches!(value, Expr::GetProperty { .. })
                || matches!(value, Expr::Call { function, .. } if function.flags.inline);
            if expanded && code.line_reset_at != reset_before {
                code.line_mark_again(line);
            }
        }
        out(code);
        code.load(&pushed, temporary);
    } else {
        if !width_one(&pushed) {
            return Err("println of a long or double is not lowered yet (row 15u22c)".to_owned());
        }
        out(code);
        code.op(op::SWAP);
    }
    let pushed = box_short_byte(code, pushed);
    print(code, &print_parameter(&pushed, &value.ty())?);
    code.free_temporaries(saved);
    Ok("V".to_owned())
}

/// A safe call with a lambda (`s?.let { it.length }`) whose result is a reference is a computed value: kotlinc
/// leaves it on the stack under `System.out` (`ifnull; pop; aconst_null; getstatic; swap`), not in a temporary.
/// A non-safe inline call's `Object` result still takes a temporary (derived from kotlinc output, probe
/// `printlet15u44a2`: `s?.let { it.length }` and `s?.let { it + "x" }` swap; `s.let { it + "x" }` and `list.let { it }`
/// store, as the `Int` ones do; fixture `printlet15u44a2`).
pub(super) fn safe_inline_object(value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call { function, safe: true, args, .. }
        if function.flags.inline && args.iter().any(|argument| matches!(argument, Argument::Value(Expr::Lambda { .. }))))
}

/// A `Short` or `Byte` value boxed for `println(Object)`: `Short.valueOf` or `Byte.valueOf` on the value
/// on the stack (derived from kotlinc output, fixture println15r44d).
// Kotlin: libraries/stdlib/jvm/src/kotlin/io/Console.kt:println (the `Short` and `Byte` overloads, lines 97-104,
// call `System.out.println(message)`, the `Object` overload, so the value is boxed).
pub(super) fn box_short_byte<'a>(code: &mut Code<'a>, pushed: String) -> String {
    if matches!(pushed.as_str(), "S" | "B") {
        crate::lambda::box_value(code, &pushed)
    } else {
        pushed
    }
}

/// Whether a value comes from control flow (a `when` or an `if`), which kotlinc stores in a
/// temporary before it is used as an argument.
/// The value of a `throw` of an elvis chain `a ?: b ?: c` that is not a `Throwable` (row 15u41d). Derived from kotlinc
/// output (fixture `throwelvis15u41d`, probes `p1`, `p2`, `p4`, `p7`, `p9`): the chain is flat, every operand but the
/// last is tested in turn and all the non-null paths go to one end label, then `athrow`. An operand that is a
/// `Throwable` jumps on `ifnonnull`; any other one is `dup; ifnull; checkcast Throwable; goto end`. The last
/// operand is popped to and cast to `Throwable` unless it is one already.
pub(super) fn throw_elvis<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
    end: usize,
) -> Result<(), String> {
    fn operands<'b, 'a>(expr: &'b Expr<'a>, out: &mut Vec<&'b Expr<'a>>) {
        match expr {
            Expr::Elvis { left, right, .. } => {
                operands(left, out);
                operands(right, out);
            }
            other => out.push(other),
        }
    }
    let mut chain = Vec::new();
    operands(expr, &mut chain);
    let Some((last, tests)) = chain.split_last() else {
        return Err("an empty elvis chain is not lowered (row 15u41d1)".to_owned());
    };
    for (index, test) in tests.iter().enumerate() {
        if matches!(
            test,
            Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
        ) || !matches!(test.ty(), Type::Class { nullable: true, .. })
        {
            return Err(
                "`throw` of an elvis over a safe call or a non-null value is not lowered yet (row 15u41d1)".to_owned(),
            );
        }
        if index == 0 {
            let start = expr_start_line(test);
            if start != 0 {
                code.line(start);
            }
        }
        let test_descriptor = expression(code, facades, test)?;
        if !test_descriptor.starts_with('L') || test_descriptor == OBJECT_DESCRIPTOR {
            return Err("`throw` of an elvis over an erased or primitive value is not lowered yet (row 15u41d1)".to_owned());
        }
        code.op(op::DUP);
        if test_descriptor == "Ljava/lang/Throwable;" {
            code.insn(Insn::Jump(op::IFNONNULL, end));
        } else {
            let next = code.new_label();
            code.insn(Insn::Jump(op::IFNULL, next));
            code.insn(Insn::Type(op::CHECKCAST, "java/lang/Throwable".to_owned()));
            code.insn(Insn::Jump(op::GOTO, end));
            code.mark(next);
        }
        code.op(op::POP);
        let following = chain[index + 1];
        if following.line() != 0 {
            code.line(following.line());
        }
    }
    let last_descriptor = expression(code, facades, last)?;
    if last_descriptor != "Ljava/lang/Throwable;" {
        code.insn(Insn::Type(op::CHECKCAST, "java/lang/Throwable".to_owned()));
    }
    Ok(())
}

pub(super) fn is_control_flow<'a>(expr: &Expr<'a>) -> bool {
    matches!(expr, Expr::When { .. } | Expr::If { .. })
}

/// Whether a `when` argument of `println` is stored in a temporary before `System.out` (derived from kotlinc
/// output). Only a `when` with an `else` that spans lines is: a one-line `when` (`println(when { ... })` on one
/// line, fixture-less probes `pa`, `q1`, `po`), or one without `else` (its last check throws
/// `NoWhenBranchMatchedException`; probes `u1` enum, `u2` sealed, `pm`), is computed in place, `getstatic; swap`.
/// `exhaustive` is true only for a `when` without `else` (`check/expr.rs`), so `!exhaustive` is "has `else`".
pub(super) fn when_argument_stored(value: &Expr<'_>, call_line: u32) -> bool {
    match value {
        Expr::When {
            line,
            end_line,
            exhaustive,
            ..
        } => !exhaustive && (*line != call_line || end_line != line),
        _ => false,
    }
}

/// The closing brace of a `when` that is the value of an expression body: kotlinc's line for the
/// return that follows it.
/// The last source line of an expression: a call's closing line, or its last argument's.
pub(crate) fn expr_last_line(expr: &Expr<'_>) -> u32 {
    match expr {
        Expr::Call {
            line,
            end_line,
            args,
            ..
        } => {
            let from_args = match args.last() {
                Some(Argument::Value(value)) => expr_last_line(value),
                _ => 0,
            };
            (*line).max(*end_line).max(from_args)
        }
        Expr::New { line, end_line, .. } => (*line).max(*end_line),
        Expr::Block { end_line, line, .. } => (*line).max(*end_line),
        other => other.line(),
    }
}

pub fn closing_line_of<'a>(code: &mut Code<'a>, value: &Expr<'a>) {
    let inner = match value {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } => operand.as_ref(),
        other => other,
    };
    if let Expr::Try { end_line, .. } = inner {
        // A `try` whose `finally` copy ended with an inline call (`println`) has kotlinc's last line reset, so
        // its return writes the closing line again (`w01`, `lines15u14b2`).
        code.line_mark_reset_or_new(*end_line);
    } else if let Expr::When { end_line, .. } | Expr::AnonymousObject { end_line, .. } = inner {
        code.line(*end_line);
    } else if let Expr::Comparison { left, right, .. } | Expr::Equality { left, right, .. } = inner
    {
        // A comparison whose right operand ends on a later line returns on that line (its value
        // ends there; derived from kotlinc output, `letelvis15s4`).
        let last = expr_last_line(right);
        if last > expr_start_line(left) {
            let mapped = code.map_line(last);
            code.line_mark(mapped);
        }
    } else if let Expr::Call {
        function,
        extension,
        line,
        ..
    } = inner
        && crate::library::is_result_erased_member(extension.as_deref(), function.name.as_str())
        && *line != 0
    {
        // The `getOrThrow` (or `getOrDefault`) of a `Result` is an inline body whose erased value is cast or unboxed at
        // the return: kotlinc writes the call's line again at the return instruction, after the cast (`g` and `h` of
        // probe `p1`, `a` of probe `p2`, row 15u39e12b1: `line 1: 0`, `line 1: 13` for `checkcast Number; intValue; ireturn`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitReturn
        // The expansion's own entry, written at its cast, is moved to the return (kotlinc has the call's start and the return).
        let mapped = code.map_line(*line);
        if code.lines.len() >= 2 && code.last_line() == Some(mapped) {
            code.lines.pop();
        }
        code.line_again(*line);
    } else if let Expr::And { left, right, .. } | Expr::Or { left, right, .. } = inner {
        // `a &&\n b.all {\n .. }` returns on the line where its right operand ends (derived from
        // kotlinc output: `HeadersKt.areSameHeadersAs`).
        // The value is jumped on in a condition, so an inline call in it leaves its line set
        // (`IrInlineCodegen`: `markLineNumberAfterInlineIfNeeded(isInsideIfCondition)`).
        let last = expr_last_line(right);
        if last > expr_start_line(left) {
            code.line(last);
        }
    } else if let Expr::If {
        otherwise: Some(otherwise),
        ..
    } = inner
        && let Expr::Block { end_line, .. } = otherwise.as_ref()
    {
        code.line(*end_line);
    } else if let Expr::Elvis { right, .. } = inner
        && let Expr::When { end_line, .. } = right.as_ref()
    {
        // `a ?: when (..) { .. }`: the join of the elvis is the closing brace of the `when`
        // (`isSameOrigin$effectivePort`'s `areturn` in `local15r35c`).
        code.line(*end_line);
    } else if let Expr::Elvis { right, .. } = inner
        && let Expr::Call { line, end_line, .. } = right.as_ref()
        && *end_line != 0
        && *end_line != *line
    {
        // `a ?: error(\n"..")`: the join is the call's last line (`errorinplace15g6dj`, measured).
        code.line(*end_line);
    } else if let Expr::Lambda(lambda) = inner
        && let Expr::Block { end_line, .. } = &*lambda.body
    {
        code.line(*end_line);
    } else if let Expr::Call {
        function,
        args,
        line,
        end_line,
        ..
    } = inner
        && !function.flags.inline
    {
        if *end_line != 0 && *end_line != *line {
            code.line(*end_line);
        } else if let Some(Argument::Value(last_arg)) = args.last() {
            let last_inner = match last_arg {
                Expr::TypeOp {
                    operator: kt_front::fir::TypeOperator::SmartCast,
                    operand,
                    ..
                } => operand.as_ref(),
                other => other,
            };
            if let Expr::Lambda(lambda) = last_inner
                && let Expr::Block { end_line, .. } = &*lambda.body
            {
                code.line(*end_line);
            } else if *end_line == 0 || *end_line == *line {
                // An operator call (`a +\n xs\n.map { }`) ends where its last operand ends.
                let last = expr_last_line(last_inner);
                if last > *line {
                    code.line(last);
                }
            }
        }
    } else if let Expr::New { line, end_line, .. } = inner
        && *end_line != 0
        && *end_line != *line
    {
        code.line(*end_line);
    } else if let Expr::Call {
        function,
        args,
        safe,
        line,
        ..
    } = inner
        && function.flags.inline
        && function.flags.body_class.is_some()
        && let Some(Argument::Value(Expr::Lambda(lambda))) = args.last()
        && let Expr::Block { end_line, .. } = &*lambda.body
        && (!*safe || *end_line != *line)
    {
        if code.has_insn_since_last_line() && !code.last_expansion_jumps {
            code.line_forced(*end_line);
        } else {
            code.line(*end_line);
        }
    } else if let Expr::Call {
        function,
        args,
        safe: false,
        ..
    } = inner
        && function.flags.inline
        && function.flags.body_class.is_some()
        && let Some(Argument::Value(Expr::CallableReference { line, .. })) = args.last()
        && code.has_insn_since_last_line()
    {
        // A callable reference inlined as a lambda ends on its own line, which the return is on
        // again (derived from kotlinc output: `= xs.let(::P)` ends with `nop` and `areturn` on the
        // reference's line).
        code.line_forced(*line);
    }
    // The return of a call of an inline function without lambdas, which spans lines, is on its
    // closing line, not on the call's line that the expansion writes again (`StringBiDiMappings.locale`).
    if let Expr::Call {
        function,
        line,
        end_line,
        ..
    } = value
        && function.flags.inline
        && *end_line != 0
        && *end_line != *line
        && !function
            .params
            .iter()
            .any(|parameter| crate::lambda::is_function_type(&parameter.ty) && !parameter.noinline)
        && !code.has_insn_since_last_line()
        && let Some((_, last)) = code.lines.last_mut()
        && *last == *line
    {
        *last = *end_line;
    }
    // A return of an inline call with a lambda's value is on the call's line again, as kotlinc writes it
    // (an expansion without such a lambda writes it already).
    if let Expr::Call { function, line, .. } = value
        && function.flags.inline
        && function.flags.body_class.is_none()
        && function
            .params
            .iter()
            .any(|parameter| crate::lambda::is_function_type(&parameter.ty) && !parameter.noinline)
    {
        code.line_again(*line);
    }
}

pub(super) fn try_expression<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    parts: TryParts<'_, 'a>,
) -> Result<String, String> {
    let own = code.try_frames.len();
    code.try_seq += 1;
    let id = code.try_seq;
    code.try_frames.push(TryFrame {
        id,
        finally: parts.finally.cloned(),
        library_finally: None,
        open_base: code.open.len(),
    });
    code.try_gaps.insert(id, Vec::new());
    let lowered = try_expression_lowered(code, facades, parts, id, own);
    code.try_frames.truncate(own);
    code.try_gaps.remove(&id);
    lowered
}

/// Exchanges the line mapping of an inline expansion with the one the code has, while a return out of an inlined
/// lambda copies the `finally` blocks of the expansion (`expression_inner.rs`, `Expr::Return`): the lambda's body
/// is lowered with the caller's mapping, and the expansion's copies take the expansion's lines (kotlinc maps
/// them through the inline function's source map). Returns whether it exchanged; then call
/// `swap_expansion_lines` again to take them back.
/// Derived from kotlinc output, probe `userinline` of row 15h243b2 (`line 21` for the copy of `guardedU`'s `finally`).
pub(super) fn exchange_expansion_lines(code: &mut Code<'_>) -> bool {
    let Some(frame) = code.frames.last() else {
        return false;
    };
    if code.body_lines.is_some() || frame.body_lines.is_none() {
        return false;
    }
    swap_expansion_lines(code);
    true
}

/// Swaps the line mapping and the body's lines of the code with those of its innermost expansion frame.
pub(super) fn swap_expansion_lines(code: &mut Code<'_>) {
    let Some(frame) = code.frames.last_mut() else {
        return;
    };
    std::mem::swap(&mut code.body_lines, &mut frame.body_lines);
    std::mem::swap(&mut code.line_map, &mut frame.line_map);
}

/// The `InlineMarker.finallyStart(1)` or `finallyEnd(1)` call around a copy of a `finally` block, in the method of
/// an inline function itself. kotlinc marks the copies only there (`isFinallyMarkerRequired`: the function is
/// inline); an expansion of the function drops them (`library/expand_call.rs`, `is_finally_marker`), so the
/// expansions and the bodies of inlined lambdas write none. Derived from kotlinc output, probes `userinline`,
/// `wrapt`, `nested` (row 15h243b2); the depth is 1, as the copies are not nested here.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:genFinallyBlock
pub(super) fn finally_marker(code: &mut Code<'_>, start: bool) {
    if !code.inline_method
        || code.user_inline_depth > 0
        || code.body_depth > 0
        || code.library_depth > 0
    {
        return;
    }
    code.push_int(1);
    let name = if start { "finallyStart" } else { "finallyEnd" };
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/InlineMarker".to_owned(),
        name.to_owned(),
        "(I)V".to_owned(),
        false,
    ));
}

/// A `finally` block copied outside the `try` it belongs to (after its body, or at a handler's end):
/// a `return` or a jump in it is not inside that `try`, so the `try`s from its own frame up are hidden
/// while it is copied (kotlinc's `handleBlock` pops the `try`'s info).
pub(super) fn finally_copy_outside<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    finally: &Expr<'a>,
    own: usize,
) -> Result<(), String> {
    let hidden = code.try_frames.split_off(own);
    let copied = finally_copy(code, facades, finally);
    code.try_frames.extend(hidden);
    copied
}

/// The exception ranges of a handler over `start..end` that leave out the `gaps` (kotlinc's
/// `genTryCatchCover`): one range per part between two gaps, in order.
pub(crate) fn cover_handler(
    code: &mut Code<'_>,
    handler: usize,
    start: usize,
    end: usize,
    gaps: &[(usize, usize)],
    catch_type: Option<String>,
) {
    let mut from = start;
    for &(gap_start, gap_end) in gaps {
        code.handlers.push(TryCatchNode {
            start: from,
            end: gap_start,
            handler,
            catch_type: catch_type.clone(),
        });
        from = gap_end;
    }
    code.handlers.push(TryCatchNode {
        start: from,
        end,
        handler,
        catch_type,
    });
}

/// The descriptor that the function returns (the expansion's own result is not a function's).
pub(super) fn wanted_result_descriptor_of(code: &Code<'_>) -> Option<String> {
    code.function_descriptor
        .rfind(')')
        .map(|close| code.function_descriptor[close + 1..].to_owned())
}

/// The value of a return, cast to the declared result and boxed for it: a value of a subclass or an
/// implementation is cast, as an expression body's is (`return object : Base(..) {}`, `return sub` for `Base`);
/// a `null` is not (derived from kotlinc output). A primitive returned from a function whose result is
/// boxed (`Int?`) is boxed.
pub(super) fn cast_return_value(
    code: &mut Code<'_>,
    value: &Expr<'_>,
    mut descriptor: String,
) -> String {
    let declared = code
        .function_descriptor
        .rfind(')')
        .map(|close| code.function_descriptor[close + 1..].to_owned());
    if let Some(wanted) = &declared
        && descriptor.starts_with('L')
        && wanted.starts_with('L')
        && descriptor != *wanted
        && wanted != OBJECT_DESCRIPTOR
        && !matches!(
            value,
            Expr::Const {
                value: kt_front::fir::Constant::Null,
                ..
            }
        )
    {
        code.insn(Insn::Type(
            op::CHECKCAST,
            wanted[1..wanted.len() - 1].to_owned(),
        ));
        descriptor = wanted.clone();
    }
    // A primitive returned for a supertype of its box (`Any`, `Number`, `Comparable`, `Serializable`) is boxed to
    // its own box, as kotlinc's `materializeAt` does (`return n` of an `Int` in a function returning `Any`).
    if let Some(wanted) = declared
        && !descriptor.starts_with(['L', '['])
        && wanted.starts_with('L')
    {
        let boxed = crate::lambda::boxed(&descriptor);
        if boxed == wanted
            || matches!(
                wanted.as_str(),
                "Ljava/lang/Object;"
                    | "Ljava/lang/Number;"
                    | "Ljava/lang/Comparable;"
                    | "Ljava/io/Serializable;"
            )
        {
            crate::lambda::box_value(code, &descriptor);
            descriptor = boxed;
        }
    }
    descriptor
}

/// A return's value is stored in `temp`, then the `finally` blocks of the `try`s above `depth` are copied. Inside an
/// inlined body the locals split from the store (kotlinc's `generateFinallyBlocksIfNeeded` stores the value before
/// the copies, and the expansion's locals end at the store; derived from kotlinc output, probe `ref2`).
pub(super) fn copy_locals_from_store<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    descriptor: &str,
    temp: u16,
    depth: usize,
    end: usize,
) -> Result<(), String> {
    let inlined = code.inline_depth() > 0;
    let from = inlined.then(|| code.here());
    code.store(descriptor, temp);
    code.copy_local_start = from;
    let copied = unwind_finally(code, facades, depth, end);
    code.copy_local_start = None;
    copied
}

/// A `break` or a `continue` to the loop at `depth` of `try_frames`: the `finally` blocks of the `try`s it
/// leaves are copied before the jump, which ends at the label after it.
/// Pops the values that calls have pushed inside the loop, down to its depth, before a `break` or `continue`
/// jumps (kotlinc pops them too: `pop` for a one-word value, `pop2` for `Long` and `Double`).
// Kotlin: derived from kotlinc output (sweep `d12`, `chain`: `pop; pop; goto` for `out.add(x ?: continue)`).
pub(super) fn pop_jump_stack(code: &mut Code<'_>, loop_key: u32) {
    let base = code.loop_jump_base.get(&loop_key).copied().unwrap_or(0);
    let pending = code.jump_stack.split_off(base.min(code.jump_stack.len()));
    for descriptor in pending.iter().rev() {
        code.op(if width(descriptor) == 2 {
            op::POP2
        } else {
            op::POP
        });
    }
    code.jump_stack.extend(pending);
}

pub(super) fn jump_out_of_try<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    depth: usize,
    target: usize,
) -> Result<(), String> {
    if !code.finally_above(depth) {
        code.insn(Insn::Jump(op::GOTO, target));
        return Ok(());
    }
    let after = code.new_label();
    unwind_finally(code, facades, depth, after)?;
    code.insn(Insn::Jump(op::GOTO, target));
    code.mark(after);
    Ok(())
}

/// The `finally` blocks that a jump out of the `try`s above `depth` of `try_frames` runs, innermost first,
/// copied before the jump (kotlinc's `unwindBlockStack` and `genFinallyBlock`). Each copy's gap ends at `end`,
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:unwindBlockStack
/// the label after the jump, in its `try` and in the `try`s without a `finally` that the jump leaves before
/// the copy (`nestedTryWithoutFinally`). The local variables in scope split around each copy.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:genFinallyBlock
pub(super) fn unwind_finally<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    depth: usize,
    end: usize,
) -> Result<(), String> {
    let frames = code.try_frames.clone();
    let mut pending: Vec<u32> = Vec::new();
    let mut result = Ok(());
    for index in (depth.min(frames.len())..frames.len()).rev() {
        let frame = &frames[index];
        if frame.finally.is_none() && frame.library_finally.is_none() {
            pending.push(frame.id);
            continue;
        }
        let start = code.here();
        code.try_gaps
            .entry(frame.id)
            .or_default()
            .push((start, end));
        for id in pending.drain(..) {
            code.try_gaps.entry(id).or_default().push((start, end));
        }
        code.try_frames.truncate(index);
        let copied = match (frame.finally.clone(), frame.library_finally.clone()) {
            (Some(finally), _) => {
                finally_marker(code, true);
                let copied = finally_copy(code, facades, &finally);
                finally_marker(code, false);
                copied
            }
            // The body's own `finally` bytecode of a library `try` (`use`): kotlinc copies it without its
            // `InlineMarker` calls, as an expansion drops them (row 15h243b1).
            (None, Some(Ok(insns))) => {
                for insn in insns {
                    code.insn(insn);
                }
                Ok(())
            }
            (None, Some(Err(error))) => Err(error),
            (None, None) => Ok(()),
        };
        // Inside an expansion the locals of the copy's gap end after the jump (kotlinc's inlined return).
        let restart =
            if code.frames.is_empty() && code.inline_lambda_depth == 0 && code.library_depth == 0 {
                code.here()
            } else {
                end
            };
        let local_start = code.copy_local_start.unwrap_or(start);
        // A return out of an inlined lambda leaves the expansion, so the expansion's variables split too (`copy_split_base`).
        code.split_locals_at_copy(
            code.copy_split_base.unwrap_or(frame.open_base),
            local_start,
            restart,
        );
        code.split_library_locals_at_copy(frame.id, local_start, restart);
        if let Err(error) = copied {
            result = Err(error);
            break;
        }
    }
    code.try_frames = frames;
    result
}

pub(super) fn try_expression_lowered<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    parts: TryParts<'_, 'a>,
    id: u32,
    own: usize,
) -> Result<String, String> {
    let TryParts {
        body,
        catches,
        finally,
        result,
        line,
        copy_line,
        nothing,
        statement_value,
    } = parts;
    let start = code.new_label();
    code.mark(start);
    code.line_mark_again(line);
    code.op(op::NOP);
    // The body's locals end where its value is computed, and the value's temporary is taken after
    // them, in the first free slot (a local of the body's slot).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitTryWithInfo
    // The value's temporary is taken after the body's value is generated (see below), except for an
    // inline call as the body, which takes it first.
    // An `also` (or `apply`) as the body (`try { f().also(g) } catch ..`) keeps its receiver in a temporary,
    // which is the value: the expansion's locals end before the value's temporary is taken, and the
    // temporary takes the value's slot (derived from kotlinc output: `CredentialsProviderKt$Refreshing$2.refresh`,
    // `astore 6` at the receiver and again at the try's value). A `let` drops its receiver, so it keeps the
    // temporary first (`spillorder15g6bn`).
    fn ends_with_inline_call(body: &Expr) -> bool {
        match body {
            Expr::Call { function, .. } => {
                function.flags.inline && matches!(function.name.as_str(), "also" | "apply")
            }
            Expr::Block { statements, .. } => {
                matches!(statements.last(), Some(Statement::Expr(value)) if ends_with_inline_call(value))
            }
            _ => false,
        }
    }
    let block_body = result != "V"
        && (matches!(body, Expr::Block { statements, .. }
            if statements.iter().any(|statement| matches!(statement, Statement::Local { .. })))
            || ends_with_inline_call(body));
    // An inline call as the body (`next(it).let { }`) takes its temporary first: its dropped receiver
    // temporary is the one kotlinc keeps for the value (`spillorder15g6bn`).
    fn ends_with_any_inline(body: &Expr) -> bool {
        match body {
            Expr::Call { function, .. } => function.flags.inline,
            Expr::Block { statements, .. } => {
                matches!(statements.last(), Some(Statement::Expr(value)) if ends_with_any_inline(value))
            }
            _ => false,
        }
    }
    let inline_body = ends_with_any_inline(body);
    let mut value_slot =
        (result != "V" && !block_body && inline_body).then(|| code.temporary(result));
    let in_body = !catches.is_empty() && finally.is_none();
    if in_body {
        code.try_bodies += 1;
    }
    // The locals of a `try` body end with the body, so a `catch` takes their slots again: a statement's body
    // always, a value's only when it returns (derived from kotlinc output, `compslot15s4`, probes `h1`, `h2`).
    let body_scope = (result == "V" || ends_with_return(body)).then(|| code.open_scope());
    code.branch_block = block_body;
    let value = nothing_part_value(code, facades, body, result);
    code.branch_block = false;
    if in_body {
        code.try_bodies -= 1;
    }
    let value = value?;
    // The body's locals end with the body, before its value's temporary is taken: a body that returns
    // leaves the temporary the slot of its first local (derived from kotlinc output, probe `t4`: `left` in
    // slot 1, the catch parameter in slot 2, where the body's `nothing` temporary takes slot 1 after the block).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitTryWithInfo
    let body_end = code.new_label();
    if let Some(scope) = body_scope {
        code.close_scope(scope, body_end);
    }
    // The value's temporary is allocated once the body's value is generated, not before it
    // (Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitTryWithInfo,
    // `aTry.tryResult.accept(this, data)`, then `frameMap.enterTemp(tryAsmType)`). The body's own
    // temporaries are freed by then, so a `replaceFirstChar` receiver in the body keeps its slot
    // (derived from kotlinc output, `tryslot15s4j`: `parseSameSite` receiver in slot 2, value after).
    if result != "V" && value_slot.is_none() {
        value_slot = Some(code.temporary(result));
    }
    // A `try` of type `Nothing` (its body and handlers all leave) takes a slot for its value too, after its
    // body, as kotlinc's `visitTryWithInfo` does (`frameMap.enterTemp(tryAsmType)`), so the handlers' locals
    // come after it (derived from kotlinc output, probe `r3`: `e` in slot 2 after the body's return temporary).
    if nothing && result == "V" && value_slot.is_none() {
        value_slot = Some(code.temporary("Ljava/lang/Void;"));
    }
    store_value(code, body, &value, result, value_slot)?;
    // A body of type `Nothing` stores nothing into the value's temporary, and the code after it is unreachable,
    // so kotlinc's `removeUnusedLocalVariables` drops the temporary: its slot goes to the finally's temporaries
    // and to the catch parameters after it (derived from kotlinc output, row 15u49db, probe `a`: `astore_2` for
    // the finally's exception where the value temporary of `try { error("inner") } finally { .. }` had been slot 2).
    // A `throw` body (not an inline call) frees it too, inside an inline lambda: `runCatching { try { throw e }
    // finally { .. } }` has the handler's exception in slot 2 (derived from kotlinc output, row 15u49dbab,
    // probe `p4`, fixture `tryfinrun15u49dbab`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt (removeUnusedLocalVariables)
    if let Some(slot) = value_slot.filter(|slot| {
        !code.marker_scope.is_empty()
            && is_nothing(&body.ty())
            && code.next_slot() == slot + width("Ljava/lang/Void;")
    }) {
        code.free_temporaries(slot);
    }
    code.mark(body_end);
    // A statement `try` whose type is not `Unit` takes a temporary for its value after the body, as the
    // expression does (Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitTryWithInfo,
    // `savedValue = frameMap.enterTemp(tryAsmType)`). Its store is dead and kotlinc's optimizer drops it, so the
    // slot goes unless a later local takes it (`removeUnusedLocalVariables`, which the method's unused slots
    // go through); the catch parameters come after it. Derived from kotlinc output and `-Xno-optimize`:
    // `e1` (`try { eval(e3, env) } catch (ex: UnboundVar) { println(ex.message) }` after `val env`, a `try` of type
    // `Any`) has `astore 6` for `ex` in the unoptimized code, and `astore 5` after the optimizer when the slot
    // stays unused, `astore 6` when a later `istore 5` keeps it (`e2`, `f2`). The unused slot goes at the method
    // level, as kotlinc's `removeUnusedLocalVariables` drops it (compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt).
    let statement_saved = statement_value.as_deref().map(|value_descriptor| {
        let saved = code.save_slots();
        let slot = code.temporary(value_descriptor);
        // A `Long` or `Double` body of a `try` whose type is a reference (`Any`, a `Unit` catch) is boxed into the
        // value's temporary, and the store is dead. kotlinc's `RedundantBoxingMethodTransformer` removes the box and
        // widens the slot, so every slot above it moves up by one (`wide_box_shift`, as `inline.rs` does for a wide
        // primitive result). Derived from kotlinc output and `-Xno-optimize`: probe `p5` (`try { l.strict(6) }` with a
        // `Long` result and a `println` of a `Long` after it: the loop variable is `istore 4`, not `istore_3`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:buildVariablesRemapping
        if value_descriptor.starts_with('L')
            && descriptor(&body.ty()).is_ok_and(|d| d == "J" || d == "D")
        {
            code.wide_boxes.push(slot);
        }
        saved
    });
    // The gaps of the body's jumps out of its `finally`s: the catch clauses leave them out (kotlinc's
    // `tryBlockGaps`, taken before the normal exit's copy).
    let body_gaps = code.try_gaps.get(&id).cloned().unwrap_or_default();
    let end = code.new_label();
    if let Some(finally) = finally {
        finally_marker(code, true);
        finally_copy_outside(code, facades, finally, own)?;
        finally_marker(code, false);
        // In an expansion, a body that returns writes no line for the `finally`'s last line: kotlinc's source map of
        // the inline function has no line there (probe `wrapt`: `2#1,4:17` for `wrap`'s lines 2 to 5). The line is
        // mapped and dropped again, so the map leaves it out.
        let lines_before = code.lines.len();
        code.line_mark_again(finally_end(finally));
        if code.body_lines.is_some()
            && ends_with_return(body)
            && code.lines.len() > lines_before
            && let Some(&(_, virt)) = code.lines.last()
            && let Some(lines) = code.body_lines.as_mut()
        {
            lines.unmap(virt);
        }
    }
    // A body that returns leaves no path to the end, so kotlinc writes no jump there.
    if finally.is_some() || !ends_with_return(body) {
        code.insn(Insn::Jump(op::GOTO, end));
    }
    if finally.is_some() {
        let after = code.here();
        code.try_gaps.entry(id).or_default().push((body_end, after));
    }
    for (index, catch) in catches.iter().enumerate() {
        let handler = code.new_label();
        code.mark(handler);
        code.line_mark_reset_or_new(catch.line);
        let exception = descriptor(&catch.ty)?;
        cover_handler(
            code,
            handler,
            start,
            body_end,
            &body_gaps,
            Some(class_internal_name(&catch.ty)?),
        );
        let scope = code.open_scope();
        let caught = code.next_slot();
        code.store(&exception, caught);
        let after = code.here();
        // A catch parameter of an inline body is named with its `$iv`, as its other locals are (`e$iv`; derived from
        // kotlinc output, probe `b` of row 15h251d).
        name_inline_local(code, catch.parameter);
        code.declare(catch.parameter, &exception, after, false);
        // The locals of a catch body's block end where its value is computed, before the value is
        // stored or popped (derived from kotlinc output, rows 15u41k4 probes `p1`, `p4`, `p7`: `err` of
        // `catch (e: Exception) { val err = ..; list.add("a") }` ends before the `pop`, and before the
        // `istore` of a value try's catch value). The same as an `if` branch's block.
        code.branch_block = matches!(catch.body, Expr::Block { .. });
        let value = nothing_part_value(code, facades, &catch.body, result);
        code.branch_block = false;
        let value = value?;
        store_value(code, &catch.body, &value, result, value_slot)?;
        let catch_end = code.new_label();
        code.mark(catch_end);
        let close = code.here();
        code.close_scope(scope, close);
        if let Some(finally) = finally {
            finally_marker(code, true);
            finally_copy_outside(code, facades, finally, own)?;
            finally_marker(code, false);
            code.line_mark_again(finally_end(finally));
        }
        if finally.is_some() || (index + 1 < catches.len() && !ends_with_return(&catch.body)) {
            code.insn(Insn::Jump(op::GOTO, end));
        }
        if finally.is_some() {
            let after = code.here();
            code.try_gaps.entry(id).or_default().push((close, after));
        }
    }
    if let Some(finally) = finally {
        // The catch-all covers the body and the handlers, leaving out every gap so far (kotlinc's
        // `finallyGaps`, taken before the copy of its own `finally`).
        let all_gaps = code.try_gaps.get(&id).cloned().unwrap_or_default();
        let any = code.new_label();
        code.mark(any);
        code.line(finally_line(finally));
        // The exception is held in a temporary during the copy, which is freed after its load (kotlinc's
        // `enterTemp` and `leaveTemp` of `savedException`).
        let saved = code.save_slots();
        let caught = code.temporary("Ljava/lang/Throwable;");
        code.store("Ljava/lang/Throwable;", caught);
        let self_end = code.new_label();
        code.mark(self_end);
        cover_handler(code, any, start, self_end, &all_gaps, None);
        finally_marker(code, true);
        finally_copy_outside(code, facades, finally, own)?;
        finally_marker(code, false);
        code.load("Ljava/lang/Throwable;", caught);
        code.free_temporaries(saved);
        code.op(op::ATHROW);
    }
    code.mark(end);
    if let Some(slot) = value_slot {
        if copy_line {
            code.line_mark_again(line);
        }
        if result != "V" {
            code.load(result, slot);
        }
    }
    if let Some(saved) = statement_saved {
        code.free_temporaries(saved);
    }
    Ok(result.to_owned())
}
