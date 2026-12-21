use super::*;

/// `x is T` as a Boolean on the stack: `instanceof`, and for a nullable `T` a `null` is a match, as
/// kotlinc tests it (`dup; ifnonnull; pop; iconst_1`).
pub(super) fn instance_test<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operand: &Expr<'a>,
    target: &Type,
) -> Result<(), String> {
    let pushed = expression(code, facades, operand)?;
    // A primitive operand is boxed first, as kotlinc does (`1.isA<String>()` is `Integer.valueOf; instanceof String`,
    // probe `isa` of row 15u24). A literal whose check kotlinc folds (`1 is Number`) never gets here: it is folded
    // before (`constant_instance`, `primitive_literal_instance`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/ExpressionCodegen.kt:visitTypeOperator (derived from kotlinc output)
    if !pushed.starts_with('L') && !pushed.starts_with('[') {
        crate::lambda::box_value(code, &pushed);
    }
    // An array operand (`[[I` for an `Array<IntArray>`) is a reference too: `items is Array<*>` is `ifnull`
    // and `instanceof [Ljava/lang/Object;` (derived from kotlinc output, probe `15u48cabaab/p1`).
    // A call's erased result is tested as it is: kotlinc does not cast it to the call's type first
    // (`f(it) is Matched` on a `Function1.invoke` result).
    if matches!(operand, Expr::Call { .. }) {
        code.drop_checkcast();
    }
    match reified_operand(code, facades, target) {
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
        // (operation 3 is `IS`, the marker names the parameter; `instanceof Object` stays until inlining).
        Some(ReifiedOperand::Marker(name)) => {
            emit_reified_marker(code, 3, &name);
            let erased = reified_marker_erasure(code, facades, target);
            code.insn(Insn::Type(op::INSTANCEOF, erased));
            return Ok(());
        }
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:generateIsCheck
        // (derived from kotlinc output: a nullable argument tests `null` first, as `dup; ifnull; pop; iconst_1`).
        Some(ReifiedOperand::Bound(argument)) => {
            let class = bound_class(&argument)?;
            if is_nullable(&argument) {
                let otherwise = code.new_label();
                let end = code.new_label();
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNULL, otherwise));
                code.insn(Insn::Type(op::INSTANCEOF, class));
                code.insn(Insn::Jump(op::GOTO, end));
                code.mark(otherwise);
                code.op(op::POP);
                code.push_int(1);
                code.mark(end);
            } else {
                code.insn(Insn::Type(op::INSTANCEOF, class));
            }
            return Ok(());
        }
        None => {}
    }
    let class = class_internal_name(target)?;
    // A mutable collection is tested with `TypeIntrinsics.isMutableX`, not `instanceof` (derived from kotlinc output,
    // probe `target/probe-15u42a6b3baabaaaa/p2`: `x is MutableList<*>` on a read-only `listOf` is `true`).
    let mutable_check = match target {
        Type::Class { id, .. } => mutable_type_check(&id.internal_name()),
        _ => None,
    };
    let check = |code: &mut Code<'a>| match mutable_check {
        Some(method) => code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/TypeIntrinsics".to_owned(),
            method.to_owned(),
            format!("({OBJECT_DESCRIPTOR})Z"),
            false,
        )),
        None => code.insn(Insn::Type(op::INSTANCEOF, class.clone())),
    };
    if is_nullable(target) {
        let non_null = code.new_label();
        let end = code.new_label();
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, non_null));
        code.op(op::POP);
        code.push_int(1);
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(non_null);
        check(code);
        code.mark(end);
    } else {
        check(code);
    }
    Ok(())
}

/// The reified type parameter of an `is`/`as` target, or `None` for a type that is not reified (an
/// unchecked `as T` of a non-reified `T` stays as it was).
pub(super) fn reified_operand(
    code: &Code<'_>,
    facades: &Module<'_>,
    target: &Type,
) -> Option<ReifiedOperand> {
    let Type::Param { id, .. } = target else {
        return None;
    };
    let name_of = |param: &TypeParamId| {
        code.type_names
            .iter()
            .find(|(p, _)| p == param)
            .map_or_else(|| "T".to_owned(), |(_, name)| name.clone())
    };
    match code
        .reified
        .iter()
        .find(|(param, _)| param == id)
        .map(|(_, arg)| arg.clone())
    {
        // A reified parameter of the function being compiled, forwarded to the inlined call (`enum<T>()`).
        Some(Type::Param { id: outer, .. }) if facades.is_reified(outer) => {
            Some(ReifiedOperand::Marker(name_of(&outer)))
        }
        Some(argument @ Type::Class { .. }) => Some(ReifiedOperand::Bound(argument)),
        Some(_) => None,
        None if facades.is_reified(*id) => Some(ReifiedOperand::Marker(name_of(id))),
        None => None,
    }
}

/// The class of an `is` check on a marker-form reified type parameter. Inside a lambda's own class (a lambda of an
/// inline function's body, not copied at a call) the parameter has no type argument, so the check tests its erasure:
/// the first upper bound (`instanceof Event` for `E : Event`); elsewhere `Object`, which the inlining replaces.
/// Derived from kotlinc output, probe `m6` (`Bus$subscribe$1.invoke`: `instanceof Event`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
pub(super) fn reified_marker_erasure(
    code: &Code<'_>,
    facades: &Module<'_>,
    target: &Type,
) -> String {
    let Type::Param { id, .. } = target else {
        return "java/lang/Object".to_owned();
    };
    if !code.is_lambda || code.reified.iter().any(|(param, _)| param == id) {
        return "java/lang/Object".to_owned();
    }
    facades
        .type_param_bounds(*id)
        .iter()
        .find(|bound| {
            matches!(
                bound,
                Type::Class {
                    nullable: false,
                    ..
                }
            )
        })
        .and_then(|bound| bound_class(bound).ok())
        .filter(|class| class != "java/lang/Object")
        .unwrap_or_else(|| "java/lang/Object".to_owned())
}

/// `reifiedOperationMarker(operation, name)`: the operation id (`AS` 1, `SAFE_AS` 2, `IS` 3), then the
/// parameter's name (kotlinc's `ReifiedTypeInliner.kt:processReifyMarker`).
pub(super) fn emit_reified_marker(code: &mut Code<'_>, operation: i32, name: &str) {
    code.push_int(operation);
    code.reified_marker = true;
    code.insn(Insn::Ldc(Constant::String(name.to_owned())));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "reifiedOperationMarker".to_owned(),
        "(ILjava/lang/String;)V".to_owned(),
        false,
    ));
}

/// The name of the `Class` constant of a class literal of a type: a primitive is its wrapper, and a value
/// class is its own class.
pub(crate) fn class_literal_name(argument: &Type) -> Result<String, String> {
    match argument {
        Type::Class { id, .. } if value_class_underlying(id).is_some() => Ok(id.internal_name()),
        _ => Ok(class_constant_name(&descriptor(argument)?)),
    }
}

/// The class of a reified type argument: a primitive is its wrapper (`Int` is `java/lang/Integer`).
pub(crate) fn bound_class(argument: &Type) -> Result<String, String> {
    // A value class is its own class, boxed: `is T` with `T = Qty` is `instanceof Qty`, not its underlying `Integer`
    // (derived from kotlinc output, probe `k2`).
    if let Type::Class { id, .. } = argument
        && value_class_underlying(id).is_some()
    {
        return Ok(id.internal_name());
    }
    let descriptor = descriptor(argument)?;
    if descriptor.starts_with('L') {
        class_internal_name(argument)
    } else {
        Ok(class_constant_name(&descriptor))
    }
}

/// The check of an inlined `as` (`safe` false) or `as?` (`safe` true) to a reified type argument's class:
/// `as` throws on `null` for a non-null argument, `as?` pushes `null` for a value that is not one (derived
/// from kotlinc output; the exception's message names the type).
pub(super) fn reified_cast(
    code: &mut Code<'_>,
    facades: &Module<'_>,
    argument: &Type,
    safe: bool,
    operand_nullable: bool,
) -> Result<(), String> {
    let class = bound_class(argument)?;
    if class.contains('$') {
        code.reified_names.push(class.clone());
    }
    if safe {
        let found = code.new_label();
        code.op(op::DUP);
        code.insn(Insn::Type(op::INSTANCEOF, class.clone()));
        code.insn(Insn::Jump(op::IFNE, found));
        code.op(op::POP);
        code.op(op::ACONST_NULL);
        code.mark(found);
    } else if !is_nullable(argument) && operand_nullable {
        // The null check is written only for a nullable operand: `x: Any` is `checkcast` alone (derived from kotlinc
        // output, probes `as2` `a`/`b`: `aload_0; checkcast Logout`). For `x: Any?` it is `dup; ifnonnull`, then the
        // `NullPointerException` (probe `as3` `e`).
        let found = code.new_label();
        let message = format!(
            "null cannot be cast to non-null type {}",
            kotlin_name(argument, code, facades)?
        );
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, found));
        code.insn(Insn::Type(
            op::NEW,
            "java/lang/NullPointerException".to_owned(),
        ));
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(message)));
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            "java/lang/NullPointerException".to_owned(),
            "<init>".to_owned(),
            "(Ljava/lang/String;)V".to_owned(),
            false,
        ));
        code.op(op::ATHROW);
        code.mark(found);
    }
    code.insn(Insn::Type(op::CHECKCAST, class));
    Ok(())
}

/// Whether an operand of an equality is a reference: a class value, or the `null` constant.
/// A `==` of a reference and a primitive value (`Boolean?` and `true`): the primitive is boxed to
/// compare with `Intrinsics.areEqual`, as the reference is.
pub(super) fn is_mixed_equality(left: &Expr<'_>, right: &Expr<'_>) -> bool {
    let primitive = |expr: &Expr<'_>| matches!(descriptor(&expr.ty()), Ok(d) if !d.starts_with('L') && d != "V");
    (is_reference_operand(left) && primitive(right))
        || (primitive(left) && is_reference_operand(right))
}

/// An operand of a reference equality: a primitive is boxed to its type's wrapper.
pub(super) fn reference_operand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<(), String> {
    let pushed = expression(code, facades, expr)?;
    if !pushed.starts_with('L') {
        box_for(code, &pushed, &expr.ty());
    }
    Ok(())
}

pub(super) fn is_reference_operand(expr: &Expr<'_>) -> bool {
    matches!(
        expr,
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        }
    ) || matches!(descriptor(&expr.ty()), Ok(d) if d.starts_with('L'))
}

/// Whether an operand is a non-null value class over a primitive or an array: it is boxed to compare it as an
/// object (`box-impl`), as a `String`-based one already is a reference.
pub(super) fn is_boxed_value_operand(expr: &Expr<'_>) -> bool {
    is_value_class_type(&expr.ty()) && descriptor(&expr.ty()).is_ok_and(|d| !d.starts_with('L'))
}

/// The class and underlying descriptor of an equality of two non-null values of the same value class of the
/// module over a primitive (`Meters(val v: Double)`), or `None`.
pub(super) fn module_primitive_equality(
    left: &Expr<'_>,
    right: &Expr<'_>,
) -> Option<(String, String)> {
    match (left.ty(), right.ty()) {
        (
            Type::Class {
                id: left_id,
                nullable: false,
                ..
            },
            Type::Class {
                id: right_id,
                nullable: false,
                ..
            },
        ) if left_id.internal_name() == right_id.internal_name() => {
            let class = left_id.internal_name();
            let underlying = module_value_class_underlying(&class)?;
            (!underlying.starts_with(['L', '['])).then_some((class, underlying))
        }
        _ => None,
    }
}

/// Pushes both operands (their underlying values) and calls `equals-impl0` of their class on them, which leaves
/// the `boolean` on the stack. Refused when an operand is not its underlying value.
pub(super) fn expression_equals_impl0<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    right: &Expr<'a>,
    class: &str,
    underlying: &str,
) -> Result<(), String> {
    for operand in [left, right] {
        let pushed = expression(code, facades, operand)?;
        if pushed != underlying {
            return Err(format!(
                "line {}: an operand of `==` of the value class {class} is pushed as {pushed}, not {underlying} (row 15u39e8b)",
                operand.line()
            ));
        }
    }
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        class.to_owned(),
        "equals-impl0".to_owned(),
        format!("({underlying}{underlying})Z"),
        false,
    ));
    Ok(())
}

/// Whether an operand of an equality is the `null` constant.
pub(super) fn is_null_constant(expr: &Expr<'_>) -> bool {
    matches!(
        expr,
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        }
    )
}

/// A platform `Int!`/`Long!` receiver of a member of `Any` (`toString`, `hashCode`), pushed as its wrapper with no
/// check and no unboxing. A local is read as its wrapper; a Java call is not checked (`boxed_store`). Derived
/// from kotlinc output: `Integer.getInteger("p").toString()` is `invokestatic getInteger; invokestatic
/// String.valueOf(Object)` (row 15s4i17b; rmt had unboxed it, so a `null` threw a `NullPointerException`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Equals.kt (value kept as its type)
pub(super) fn platform_wrapper_operand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
) -> Result<String, String> {
    code.keep_platform_wrapper = matches!(receiver, Expr::GetLocal { .. });
    code.boxed_store = matches!(receiver, Expr::Call { function, .. }
        if matches!(function.origin, Origin::Java) && function.name != "valueOf");
    let pushed = expression(code, facades, receiver);
    code.keep_platform_wrapper = false;
    code.boxed_store = false;
    pushed
}

/// An expression pushed as a platform local's wrapper when it is one (a template part, a `toString()`
/// receiver): kotlinc does not unbox a platform local there, so `"$x"` appends the `Object`.
pub(super) fn expression_keeping_wrapper<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<String, String> {
    code.keep_platform_wrapper = matches!(expr, Expr::GetLocal { .. });
    let pushed = expression(code, facades, expr);
    code.keep_platform_wrapper = false;
    pushed
}

/// Two platform values compared as objects: both are pushed as their wrappers, then `Intrinsics.areEqual`
/// (derived from kotlinc output, fixture platop15r35aq8: `ai(n) == ai(n)` is `invokestatic ai;
/// invokestatic areEqual`). A local keeps its wrapper, as its `null` is the compared value.
pub(super) fn platform_object_equality<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    right: &Expr<'a>,
) -> Result<(), String> {
    for value in [left, right] {
        code.keep_platform_wrapper = matches!(value, Expr::GetLocal { .. });
        let pushed = expression(code, facades, value);
        code.keep_platform_wrapper = false;
        let pushed = pushed?;
        if !pushed.starts_with('L') {
            box_for(code, &pushed, &value.ty());
        }
    }
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "areEqual".to_owned(),
        "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
        false,
    ));
    Ok(())
}

/// A platform `Int!` operand read as its primitive (`ai(n)` of `Int`, or `Long!`): a wrapper pushed for it
/// is unboxed with the wrapper's accessor. An argument is checked under the call's text first (kotlinc:
/// `dup; ldc "ai(...)"; checkNotNullExpressionValue; checkcast Number; intValue`); a receiver is not
/// (`ai(n).toDouble()` is `intValue; i2d`). Derived from kotlinc output (fixtures platop15r35aq8,
/// platop15r35aq9). A platform operand without a check text is an error, not wrong bytes.
pub(crate) fn unbox_platform_operand<'a>(
    code: &mut Code<'a>,
    pushed: String,
    operand: &Expr<'a>,
    wanted: &str,
    check: bool,
) -> Result<String, String> {
    if pushed != crate::lambda::boxed(wanted) {
        return Ok(pushed);
    }
    if !matches!(operand.ty(), Type::Flexible(..)) {
        return Ok(unbox_wrapper(code, wanted));
    }
    if check {
        let text = platform_text(operand).ok_or_else(|| {
            "a platform value of this shape is not lowered yet (row 15r35aq17)".to_owned()
        })?;
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(text)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
        return crate::lambda::unbox_result(code, wanted);
    }
    // The wrapper of a call is known to be one, so its `checkcast` is dropped (kotlinc: `intValue` alone).
    let length = code.insns.len();
    unbox_wrapper(code, wanted);
    code.insns.remove(length);
    Ok(wanted.to_owned())
}

/// The primitive (`I` or `J`) of a platform `Int!`/`Long!` operand: a Java call or a local of a platform
/// type, which is pushed as its wrapper or, when it is known non-null (`Integer.valueOf(n)`), unboxed.
pub(super) fn platform_wrapper_primitive(expr: &Expr<'_>) -> Option<&'static str> {
    if !matches!(expr.ty(), Type::Flexible(..)) {
        return None;
    }
    match descriptor(&expr.ty()).ok()?.as_str() {
        "I" => Some("I"),
        "J" => Some("J"),
        _ => None,
    }
}

/// `x == null && x != 3` (or `||`) on a platform `Int!`/`Long!` local: kotlinc compiles the `==` right operand under
/// the left's null test with no test of its own (kotlinc output of probe t6, row 15r35aq15c), which this
/// lowering does not reproduce, so the pair is refused.
pub(super) fn null_test_then_compare(left: &Expr<'_>, right: &Expr<'_>, and: bool) -> bool {
    let Expr::Equality {
        left: test_left,
        right: test_right,
        ..
    } = left
    else {
        return false;
    };
    if !is_null_null_test(test_left, test_right) {
        return false;
    }
    let tested = if is_null_constant(test_left) {
        test_right
    } else {
        test_left
    };
    let (Expr::GetLocal { id: tested, .. }, compared) = (&**tested, right) else {
        return false;
    };
    // `x == null && x > 0` is a compile error in kotlinc (`x` is `Nothing?`); `||` with `x > 0` is identical
    // (fixture-free probe s22), so only `==` and a `&&` comparison are refused.
    let compared_left = match compared {
        Expr::Equality { left, .. } => left,
        Expr::Comparison { left, .. } if and => left,
        _ => return false,
    };
    matches!(unwrap_smart_cast(compared_left), Expr::GetLocal { id, .. } if id == tested)
}

/// Whether an equality compares a platform `Int!`/`Long!` operand with the `null` constant (either side).
/// The operator is any of `==`, `!=`, `===`, `!==`.
pub(super) fn is_null_null_test(left: &Expr<'_>, right: &Expr<'_>) -> bool {
    is_null_constant(left) != is_null_constant(right)
        && platform_wrapper_primitive(if is_null_constant(left) { right } else { left }).is_some()
}

/// `x == null`, `x != null`, `x === null` and `x !== null` (either side) on a platform `Int!`/`Long!` local
/// or Java call: the operand is pushed as its wrapper, with no check and no unboxing, and tested with
/// `ifnull`/`ifnonnull`. A local stored as a primitive (`val x = Integer.valueOf(n)`) is never null: its
/// read is dropped and the test is the constant `false` (`!=`: `true`). Other operands are refused.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Equals.kt:Equals.invoke
// (`BooleanNullCheck` tests the value's own type, and a primitive value is `BooleanConstant(false)`;
// derived from kotlinc output too: probes s1-s12, s16 of row 15r35aq15c, `aload_0; ifnonnull`, `invokestatic
// getInteger; ifnonnull`).
#[allow(clippy::too_many_arguments)]
pub(super) fn platform_null_test<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operator: kt_front::fir::EqualityOperator,
    operand: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    use kt_front::fir::EqualityOperator as Eq;
    let refused =
        || "a platform null test of this shape is not lowered yet (row 15r35aq15c)".to_owned();
    let start = code.insns.len();
    // A Java call of a value class of the module is tested as its erased `Object`, with no cast (`put(k, v) == null`
    // is `invokevirtual put; ifnonnull`; derived from kotlinc output, probe `b1`, sweep `h246d`; row 15u40c3).
    let java_value = java_value_class_call(operand);
    let outer_use = code.java_value_use;
    match operand {
        Expr::GetLocal { .. } => code.keep_platform_wrapper = true,
        Expr::Call { .. } if java_value => {
            code.java_value_use =
                Some((std::ptr::from_ref(operand) as usize, JavaValueUse::NullTest));
        }
        // A Kotlin function returning a platform wrapper (`fun ai(n: Int) = Integer.valueOf(n)`) is tested as
        // it returns (derived from kotlinc output, fixture platop15r35aq8x: `invokestatic ai; ifnonnull`).
        Expr::Call { function, .. } if !matches!(function.origin, Origin::Java) => {}
        // A Java call keeps its wrapper unchecked; `Integer.valueOf` is known non-null, so it is not tested here.
        Expr::Call { function, .. } if function.name != "valueOf" => {
            code.boxed_store = true;
        }
        _ => return Err(refused()),
    }
    let pushed = expression(code, facades, operand);
    code.keep_platform_wrapper = false;
    code.boxed_store = false;
    code.java_value_use = outer_use;
    let pushed = pushed?;
    let equal = matches!(operator, Eq::Equals | Eq::Identity);
    if !pushed.starts_with('L') {
        if matches!(operand, Expr::GetLocal { .. }) && matches!(pushed.as_str(), "I" | "J") {
            code.insns.truncate(start);
            if !equal == when_true {
                code.insn(Insn::Jump(op::GOTO, label));
            }
            return Ok(());
        }
        return Err(refused());
    }
    let jump_when_null = equal == when_true;
    code.insn(Insn::Jump(
        if jump_when_null {
            op::IFNULL
        } else {
            op::IFNONNULL
        },
        label,
    ));
    Ok(())
}

/// The value of a receiver read as the primitive `wanted`: a platform `Int!`/`Long!` Java call (not `valueOf`)
/// is pushed as its wrapper, unchecked, and the caller unboxes it with `unbox_platform_operand`, as kotlinc
/// reads it (`invokestatic getInteger; invokevirtual intValue; iconst_1; iadd`). Other receivers are pushed as
/// `expression` pushes them. Derived from kotlinc output, probes a3, a7 and l1-l7 of row 15r35aq17.
pub(super) fn platform_receiver<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    wanted: &str,
) -> Result<String, String> {
    let java_wrapper = matches!(receiver, Expr::Call { function, .. }
        if matches!(function.origin, Origin::Java) && function.name != "valueOf")
        && platform_wrapper_primitive(receiver) == Some(wanted);
    code.boxed_store = java_wrapper;
    let pushed = expression(code, facades, receiver);
    code.boxed_store = false;
    let pushed = pushed?;
    // A Java generic read of `E` (`items[i]` of `ArrayList<Int>`, `get` erased to `Object`) is cast to `Number` and read
    // with `intValue`, as kotlinc does, not cast to the wrapper first. Derived from kotlinc output, sweep
    // `s15u42a6b3baab` (`plusOne`: `get; checkcast Number; intValue; iconst_1; iadd`) and `s15u42a6b3baaba` (`Box.get`).
    if java_wrapper
        && pushed == crate::lambda::boxed(wanted)
        && matches!(receiver, Expr::Call { function, .. }
            if matches!(&function.return_type, Type::Flexible(lower, _) if matches!(lower.as_ref(), Type::Param { .. })))
        && matches!(code.insns.last(), Some(Insn::Type(op::CHECKCAST, class)) if class == "java/lang/Integer")
    {
        code.insns.pop();
        return crate::lambda::unbox_result(code, wanted);
    }
    if java_wrapper && pushed == crate::lambda::boxed(wanted) {
        return unbox_platform_operand(code, pushed, receiver, wanted, false);
    }
    Ok(pushed)
}

/// The primitive of an `==`/`!=` with a platform wrapper on one side and a primitive of its type on the
/// other (`ai(n) == 3`, `n == ai(n)`).
pub(super) fn platform_equality_primitive(
    left: &Expr<'_>,
    right: &Expr<'_>,
) -> Option<&'static str> {
    let primitive = |expr: &Expr<'_>| match descriptor(&expr.ty()).ok()?.as_str() {
        "I" if !matches!(expr.ty(), Type::Flexible(..)) => Some("I"),
        "J" if !matches!(expr.ty(), Type::Flexible(..)) => Some("J"),
        _ => None,
    };
    match (
        platform_wrapper_primitive(left),
        platform_wrapper_primitive(right),
    ) {
        (Some(_), Some(_)) => None,
        (Some(wanted), None) => (primitive(right) == Some(wanted)).then_some(wanted),
        (None, Some(wanted)) => (primitive(left) == Some(wanted)).then_some(wanted),
        (None, None) => None,
    }
}

/// `ai(n) == 3` with a platform `Int!` (or `Long!`) on one side, as kotlinc has it, derived from kotlinc
/// output (fixture platop15r35aq8). A platform left operand is pushed first, the primitive right operand
/// is saved in a temporary, and the wrapper is tested for `null` (a `null` is `false` for `==`) and unboxed
/// with its accessor (`intValue`). A value known non-null (`Integer.valueOf(n)`, already unboxed) has no
/// test. A platform right operand (`n == ai(n)`) is tested with the primitive left still on the stack,
/// so a `null` pops both.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen (derived from kotlinc output)
#[allow(clippy::too_many_arguments)]
pub(super) fn platform_equality<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operator: kt_front::fir::EqualityOperator,
    left: &Expr<'a>,
    right: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    let prim = platform_equality_primitive(left, right).ok_or_else(|| {
        "a platform equality of this shape is not lowered yet (row 15r35aq8)".to_owned()
    })?;
    // A generic Java member's wrapper (`it.next()` of a `ListIterator<Int>`) is kept, not unboxed, so the
    // `==` tests it for `null` (`dup; ifnonnull`) with no check of the call's text, as kotlinc does: an
    // `==` operand is not a not-null expected type (derived from kotlinc output, rows 15u3b1; probe e2).
    let generic_wrapper = matches!(left, Expr::Call { function, .. }
        if matches!(function.origin, Origin::Java | Origin::Builtin) && mentions_type_param(&function.return_type))
        && matches!(left.ty(), Type::Flexible(..));
    // A platform local already checked for `null` (`println(z)` before `z == 2`) is known non-null: its `==`
    // tests the unboxed value with no `dup; ifnonnull`. Derived from kotlinc output, probe `s15u40e1aaaa`
    // (`aload_2; iconst_2; istore_3; intValue; iload_3; if_icmpne`).
    let known_checked = matches!(left, Expr::GetLocal { id, .. }
        if matches!(left.ty(), Type::Flexible(..))
            && code.slots.get(id).is_some_and(|(slot, _)| code.checked_platform_slots.contains(&i32::from(*slot))));
    code.keep_platform_wrapper = matches!(left, Expr::GetLocal { .. });
    code.keep_generic_wrapper = generic_wrapper.then(|| std::ptr::from_ref(left) as usize);
    let pushed = expression(code, facades, left);
    code.keep_platform_wrapper = false;
    code.keep_generic_wrapper = None;
    let pushed = pushed?;
    if platform_wrapper_primitive(left).is_some() {
        return platform_left_tail(
            code,
            facades,
            operator,
            &pushed,
            prim,
            right,
            label,
            when_true,
            known_checked,
        );
    }
    platform_right_tail(
        code, facades, operator, &pushed, prim, right, label, when_true,
    )
}

/// The `==` of a left operand already pushed (`pushed`): a wrapper, or the primitive of a known non-null
/// value. The right primitive is saved in a temporary before the wrapper's test (`platform_equality`).
#[allow(clippy::too_many_arguments)]
pub(super) fn platform_left_tail<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operator: kt_front::fir::EqualityOperator,
    pushed: &str,
    prim: &str,
    right: &Expr<'a>,
    label: usize,
    when_true: bool,
    known_checked: bool,
) -> Result<(), String> {
    use kt_front::fir::EqualityOperator as Eq;
    let jump_when_equal = matches!(operator, Eq::Equals) == when_true;
    let unsupported =
        || "a platform equality of this shape is not lowered yet (row 15r35aq8)".to_owned();
    // `ai(n) == 0`: the unboxed value is tested itself, with no temporary (derived from kotlinc output,
    // fixture platop15r35aq8: `dup; ifnonnull; pop; goto; intValue; ifne`), as the `Int?` compare does.
    if prim == "I"
        && matches!(
            right,
            Expr::Const {
                value: kt_front::fir::Constant::Int(0),
                ..
            }
        )
    {
        if pushed == crate::lambda::boxed(prim) {
            let unboxed = code.new_label();
            let fallthrough = code.new_label();
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNONNULL, unboxed));
            code.op(op::POP);
            code.insn(Insn::Jump(
                op::GOTO,
                if jump_when_equal { fallthrough } else { label },
            ));
            code.mark(unboxed);
            unbox_primitive_wrapper(code, prim);
            code.insn(Insn::Jump(
                if jump_when_equal { op::IFEQ } else { op::IFNE },
                label,
            ));
            code.mark(fallthrough);
            return Ok(());
        }
        if pushed == prim {
            code.insn(Insn::Jump(
                if jump_when_equal { op::IFEQ } else { op::IFNE },
                label,
            ));
            return Ok(());
        }
        return Err(unsupported());
    }
    let saved = code.save_slots();
    let slot = code.temporary(prim);
    if right.line() != 0 {
        code.line(right.line());
    }
    if expression(code, facades, right)? != prim {
        return Err(unsupported());
    }
    code.store(prim, slot);
    if known_checked && pushed == crate::lambda::boxed(prim) {
        unbox_primitive_wrapper(code, prim);
        code.load(prim, slot);
        compare_primitives(code, prim, jump_when_equal, label);
    } else if pushed == crate::lambda::boxed(prim) {
        let unboxed = code.new_label();
        let fallthrough = code.new_label();
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, unboxed));
        code.op(op::POP);
        code.insn(Insn::Jump(
            op::GOTO,
            if jump_when_equal { fallthrough } else { label },
        ));
        code.mark(unboxed);
        unbox_primitive_wrapper(code, prim);
        code.load(prim, slot);
        compare_primitives(code, prim, jump_when_equal, label);
        code.mark(fallthrough);
    } else if pushed == prim {
        code.load(prim, slot);
        compare_primitives(code, prim, jump_when_equal, label);
    } else {
        return Err(unsupported());
    }
    code.free_temporaries(saved);
    Ok(())
}

/// The `==` of a primitive left operand and a platform right operand: the left stays on the stack, and
/// a `null` pops it (`pop` for `int`, `pop2` for `long`), as kotlinc has it.
#[allow(clippy::too_many_arguments)]
pub(super) fn platform_right_tail<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operator: kt_front::fir::EqualityOperator,
    pushed: &str,
    prim: &str,
    right: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    use kt_front::fir::EqualityOperator as Eq;
    let jump_when_equal = matches!(operator, Eq::Equals) == when_true;
    let unsupported =
        || "a platform equality of this shape is not lowered yet (row 15r35aq8)".to_owned();
    if pushed != prim {
        return Err(unsupported());
    }
    let right_pushed = expression_keeping_wrapper(code, facades, right)?;
    if right_pushed == crate::lambda::boxed(prim) {
        let unboxed = code.new_label();
        let fallthrough = code.new_label();
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, unboxed));
        code.op(op::POP);
        code.op(if prim == "J" { op::POP2 } else { op::POP });
        code.insn(Insn::Jump(
            op::GOTO,
            if jump_when_equal { fallthrough } else { label },
        ));
        code.mark(unboxed);
        unbox_primitive_wrapper(code, prim);
        compare_primitives(code, prim, jump_when_equal, label);
        code.mark(fallthrough);
    } else if right_pushed == prim {
        compare_primitives(code, prim, jump_when_equal, label);
    } else {
        return Err(unsupported());
    }
    Ok(())
}

/// The primitive (`C`, `I` or `J`) of a `==`/`!=` between a nullable box of it (`Char?` from a `Map` get,
/// `Int?`, `Long?`) and a non-null primitive of the same type, or `None`.
pub(super) fn nullable_box_equality_primitive(
    left: &Expr<'_>,
    right: &Expr<'_>,
) -> Option<&'static str> {
    // `a?.f() == v` is the safe-call compare (`safe_primitive_equality`), not this one.
    if is_safe_primitive_equality(left, right) {
        return None;
    }
    fn boxed_primitive(expr: &Expr<'_>) -> Option<&'static str> {
        if !matches!(expr.ty(), Type::Class { nullable: true, .. }) {
            return None;
        }
        match descriptor(&expr.ty()).ok()?.as_str() {
            "Ljava/lang/Character;" => Some("C"),
            "Ljava/lang/Integer;" => Some("I"),
            "Ljava/lang/Long;" => Some("J"),
            _ => None,
        }
    }
    fn primitive(expr: &Expr<'_>) -> Option<&'static str> {
        if matches!(expr.ty(), Type::Flexible(..)) {
            return None;
        }
        match descriptor(&expr.ty()).ok()?.as_str() {
            "C" => Some("C"),
            "I" => Some("I"),
            "J" => Some("J"),
            _ => None,
        }
    }
    match (boxed_primitive(left), boxed_primitive(right)) {
        (Some(_), Some(_)) => None,
        (Some(wanted), None) => (primitive(right) == Some(wanted)).then_some(wanted),
        (None, Some(wanted)) => (primitive(left) == Some(wanted)).then_some(wanted),
        (None, None) => None,
    }
}

/// `==` or `!=` of a nullable box (`Char?`, `Int?`, `Long?`) and a primitive of its type, as kotlinc has it,
/// derived from kotlinc output (probe `15u43k3`, fixture `nullcmp15u43k3`). A `null` box is never equal, so the
/// null path jumps on the constant. When the primitive is the right operand, the box is tested with the left
/// primitive still on the stack (a `null` pops it: `pop`, or `pop2` for `long`). When the primitive is the right
/// operand of a box on the left, it is saved in a temporary first, then the box is tested. A box from an erased
/// `Map` get is `checkcast` to its wrapper first. Upstream source not read: the rule is derived from kotlinc
/// output (no `Kotlin:` path cited).
#[allow(clippy::too_many_arguments)]
pub(super) fn nullable_box_equality<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operator: kt_front::fir::EqualityOperator,
    left: &Expr<'a>,
    right: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    use kt_front::fir::EqualityOperator as Eq;
    let prim = nullable_box_equality_primitive(left, right).ok_or_else(|| {
        "a nullable box equality of this shape is not lowered yet (row 15u43k3)".to_owned()
    })?;
    let wrapper = crate::lambda::boxed(prim);
    let jump_when_equal = matches!(operator, Eq::Equals) == when_true;
    let unsupported =
        || "a nullable box equality of this shape is not lowered yet (row 15u43k3)".to_owned();
    // The box is the nullable operand: a `Class` type that is nullable (the primitive is never one).
    let left_is_box = matches!(left.ty(), Type::Class { nullable: true, .. });
    let saved = code.save_slots();
    let fallthrough = code.new_label();
    let unboxed = code.new_label();
    if left_is_box {
        let pushed = expression(code, facades, left)?;
        if pushed != wrapper {
            if !pushed.starts_with('L') {
                return Err(unsupported());
            }
            code.insn(Insn::Type(op::CHECKCAST, wrapper_class(prim).to_owned()));
        }
        // `Int? == 0`: the unboxed value is tested itself, with no temporary (derived from kotlinc output, probe
        // `15u43k3` `zeroRight`: `checkcast; dup; ifnonnull; pop; goto; intValue; ifne`).
        if prim == "I"
            && matches!(
                right,
                Expr::Const {
                    value: kt_front::fir::Constant::Int(0),
                    ..
                }
            )
        {
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNONNULL, unboxed));
            code.op(op::POP);
            code.insn(Insn::Jump(
                op::GOTO,
                if jump_when_equal { fallthrough } else { label },
            ));
            code.mark(unboxed);
            unbox_primitive_wrapper(code, prim);
            code.insn(Insn::Jump(
                if jump_when_equal { op::IFEQ } else { op::IFNE },
                label,
            ));
            code.mark(fallthrough);
            code.free_temporaries(saved);
            return Ok(());
        }
        let slot = code.temporary(prim);
        if right.line() != 0 {
            code.line(right.line());
        }
        if expression(code, facades, right)? != prim {
            return Err(unsupported());
        }
        code.store(prim, slot);
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, unboxed));
        code.op(op::POP);
        code.insn(Insn::Jump(
            op::GOTO,
            if jump_when_equal { fallthrough } else { label },
        ));
        code.mark(unboxed);
        unbox_primitive_wrapper(code, prim);
        code.load(prim, slot);
        compare_primitives(code, prim, jump_when_equal, label);
    } else {
        let pushed = expression(code, facades, left)?;
        if pushed != prim {
            return Err(unsupported());
        }
        let right_pushed = expression(code, facades, right)?;
        if right_pushed != wrapper {
            if !right_pushed.starts_with('L') {
                return Err(unsupported());
            }
            code.insn(Insn::Type(op::CHECKCAST, wrapper_class(prim).to_owned()));
        }
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, unboxed));
        code.op(op::POP);
        code.op(if prim == "J" { op::POP2 } else { op::POP });
        code.insn(Insn::Jump(
            op::GOTO,
            if jump_when_equal { fallthrough } else { label },
        ));
        code.mark(unboxed);
        unbox_primitive_wrapper(code, prim);
        compare_primitives(code, prim, jump_when_equal, label);
    }
    code.mark(fallthrough);
    code.free_temporaries(saved);
    Ok(())
}

/// The internal name of the wrapper class of a primitive (`C`, `I` or `J`).
pub(super) fn wrapper_class(prim: &str) -> &'static str {
    match prim {
        "I" => "java/lang/Integer",
        "C" => "java/lang/Character",
        _ => "java/lang/Long",
    }
}

/// Unboxes a platform wrapper on the stack with its accessor (`intValue`, `longValue`, `charValue`).
pub(super) fn unbox_primitive_wrapper(code: &mut Code<'_>, prim: &str) {
    let wrapper = wrapper_class(prim);
    let method = match prim {
        "I" => "intValue",
        "C" => "charValue",
        _ => "longValue",
    };
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        wrapper.to_owned(),
        method.to_owned(),
        format!("(){prim}"),
        false,
    ));
}

/// Jumps to `target` on the primitive `==` of two `int`s or `long`s on the stack.
pub(super) fn compare_primitives(
    code: &mut Code<'_>,
    prim: &str,
    jump_when_equal: bool,
    target: usize,
) {
    if prim == "J" {
        code.op(op::LCMP);
        code.insn(Insn::Jump(
            if jump_when_equal { op::IFEQ } else { op::IFNE },
            target,
        ));
    } else {
        code.insn(Insn::Jump(
            if jump_when_equal {
                op::IF_ICMPEQ
            } else {
                op::IF_ICMPNE
            },
            target,
        ));
    }
}

/// `left == right` or `left === right` of references. A comparison with `null` is a null test;
/// `==` is `Intrinsics.areEqual`, and `===` compares the references.
#[allow(clippy::too_many_arguments)]
pub(super) fn reference_equality<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operator: kt_front::fir::EqualityOperator,
    left: &Expr<'a>,
    right: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    use kt_front::fir::EqualityOperator as Eq;
    let equal = matches!(operator, Eq::Equals | Eq::Identity);
    let jump_when_equal = equal == when_true;
    let is_null = |expr: &Expr<'_>| {
        matches!(
            expr,
            Expr::Const {
                value: kt_front::fir::Constant::Null,
                ..
            }
        )
    };
    if is_null(right) || is_null(left) {
        let value = if is_null(right) { left } else { right };
        // A Java call of a value class of the module tested for `null` is its erased `Object` (row 15u40c3).
        let outer_use = code.java_value_use;
        if java_value_class_call(value) {
            code.java_value_use =
                Some((std::ptr::from_ref(value) as usize, JavaValueUse::NullTest));
        }
        let pushed = expression(code, facades, value);
        code.java_value_use = outer_use;
        pushed?;
        // A generic call's value is tested as `Any?`: kotlinc does not cast it to the call's type
        // (`xs.find { .. } != null`, derived from kotlinc output), as for `is`.
        if matches!(value, Expr::Call { .. }) {
            code.drop_checkcast();
        }
        code.insn(Insn::Jump(
            if jump_when_equal {
                op::IFNULL
            } else {
                op::IFNONNULL
            },
            label,
        ));
        return Ok(());
    }
    // Comparing a nullable boxed `Int?` or `Long?` with a primitive of its type: kotlinc avoids
    // boxing the primitive by saving it in a temporary, checking the wrapper for null, and unboxing
    // it (`intValue` + `if_icmpne`/`if_icmpeq`, `longValue` + `lcmp`). An `Int` zero is not saved:
    // the unboxed value is tested itself (`count == 0` is `intValue; ifne`).
    let boxed = descriptor(&left.ty());
    let primitive = descriptor(&right.ty());
    if matches!(operator, Eq::Equals | Eq::NotEquals)
        && let (Ok(boxed), Ok(primitive)) = (boxed.as_deref(), primitive.as_deref())
        && let Some((wrapper, unbox_method)) = match (boxed, primitive) {
            ("Ljava/lang/Integer;", "I") => Some(("java/lang/Integer", "intValue")),
            ("Ljava/lang/Long;", "J") => Some(("java/lang/Long", "longValue")),
            _ => None,
        }
    {
        expression(code, facades, left)?;
        let saved = code.save_slots();
        let int_zero = primitive == "I"
            && matches!(
                right,
                Expr::Const {
                    value: kt_front::fir::Constant::Int(0),
                    ..
                }
            );
        let prim_slot = if int_zero {
            None
        } else {
            let slot = code.temporary(primitive);
            if right.line() != 0 {
                code.line(right.line());
            }
            expression(code, facades, right)?;
            code.store(primitive, slot);
            Some(slot)
        };
        let unbox = code.new_label();
        let compare = |code: &mut Code<'a>, equal_jump: bool, target: usize| {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                wrapper.to_owned(),
                unbox_method.to_owned(),
                format!("(){primitive}"),
                false,
            ));
            match prim_slot {
                None => code.insn(Insn::Jump(
                    if equal_jump { op::IFEQ } else { op::IFNE },
                    target,
                )),
                Some(slot) if primitive == "J" => {
                    code.load("J", slot);
                    code.op(op::LCMP);
                    code.insn(Insn::Jump(
                        if equal_jump { op::IFEQ } else { op::IFNE },
                        target,
                    ));
                }
                Some(slot) => {
                    code.load("I", slot);
                    code.insn(Insn::Jump(
                        if equal_jump {
                            op::IF_ICMPEQ
                        } else {
                            op::IF_ICMPNE
                        },
                        target,
                    ));
                }
            }
        };
        if jump_when_equal {
            let fallthrough = code.new_label();
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNONNULL, unbox));
            code.op(op::POP);
            code.insn(Insn::Jump(op::GOTO, fallthrough));
            code.mark(unbox);
            compare(code, true, label);
            code.mark(fallthrough);
        } else {
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNONNULL, unbox));
            code.op(op::POP);
            code.insn(Insn::Jump(op::GOTO, label));
            code.mark(unbox);
            compare(code, false, label);
        }
        code.free_temporaries(saved);
        return Ok(());
    }
    // A Java call of a value class of the module compared with `null` is tested as its erased `Object` (row 15u40c3).
    let outer_use = code.java_value_use;
    for (operand, other) in [(left, right), (right, left)] {
        if java_value_class_call(operand) && is_null_constant(other) {
            code.java_value_use =
                Some((std::ptr::from_ref(operand) as usize, JavaValueUse::NullTest));
        }
        reference_operand(code, facades, operand)?;
        code.java_value_use = outer_use;
    }
    // An enum value is compared by reference.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Equals.kt:isEnumValue
    let enum_value = |value: &Expr<'_>| matches!(value.ty(), Type::Class { id, .. } if facades.is_enum(&id.internal_name()));
    if matches!(operator, Eq::Identity | Eq::NotIdentity) || enum_value(left) || enum_value(right) {
        code.insn(Insn::Jump(
            if jump_when_equal {
                op::IF_ACMPEQ
            } else {
                op::IF_ACMPNE
            },
            label,
        ));
        return Ok(());
    }
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "areEqual".to_owned(),
        "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
        false,
    ));
    code.insn(Insn::Jump(
        if jump_when_equal { op::IFNE } else { op::IFEQ },
        label,
    ));
    Ok(())
}

/// Whether an expression is an `Int` value on the stack (a comparison with `0` is a jump on it).
pub(super) fn is_int_typed(expr: &Expr<'_>) -> bool {
    matches!(descriptor(&expr.ty()).as_deref(), Ok("I"))
}

pub(super) fn is_int_zero<'a>(expr: &Expr<'a>) -> bool {
    matches!(
        expr,
        Expr::Const {
            value: kt_front::fir::Constant::Int(0),
            ..
        }
    )
}

/// Pushes two `Int` (or `Boolean`) operands of a comparison.
pub(super) fn operands<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    right: &Expr<'a>,
) -> Result<String, String> {
    // An `Int` literal left operand of a `Long`, `Float` or `Double` right operand is that kind's constant, as
    // kotlinc folds it (`2 < x` is `ldc2_w 2l; lload; lcmp`, `2 < d` is `ldc2_w 2.0d; dload; dcmpg`; derived
    // from kotlinc output, probes grid15r44a1c).
    if let Expr::Const {
        value: kt_front::fir::Constant::Int(literal),
        ..
    } = left
        && let Ok(kind) = descriptor(&right.ty())
        && matches!(kind.as_str(), "J" | "F" | "D")
    {
        push_constant(code, &literal_constant(&kind, *literal), &kind);
        let second = expression(code, facades, right)?;
        let second = unbox_erased_operand(code, right, second)?;
        if second != kind {
            return Err("a comparison of other types is not lowered yet (row 15r44f)".to_owned());
        }
        return Ok(kind);
    }
    let first = match descriptor(&left.ty()) {
        Ok(kind) if matches!(kind.as_str(), "I" | "J") => {
            if keeps_wrapper(left, right) {
                push_compared_wrapper(code, facades, left, right)?
            } else {
                platform_receiver(code, facades, left, &kind)?
            }
        }
        _ => expression(code, facades, left)?,
    };
    operands_after(code, facades, left, first, right)
}

/// The constant of a `kind` (`J`, `F` or `D`) an `Int` literal is folded to in a comparison.
pub(super) fn literal_constant(kind: &str, literal: i32) -> kt_asm::symbols::Constant {
    match kind {
        "J" => kt_asm::symbols::Constant::Long(i64::from(literal)),
        "F" => kt_asm::symbols::Constant::Float(literal as f32),
        _ => kt_asm::symbols::Constant::Double(f64::from(literal)),
    }
}

/// The operands of a comparison once its left operand is pushed (`first`), see `operands`.
pub(super) fn operands_after<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    first: String,
    right: &Expr<'a>,
) -> Result<String, String> {
    // A platform `Int!` (or `Long!`) compared with another kind (`p < 3L`): kotlinc reads the wrapper through a
    // null-tested conversion, `dup; ifnull; intValue; i2l; Long.valueOf; goto; pop; aconst_null; Long.longValue`,
    // not the plain unboxing (derived from kotlinc output, fixture `platcmp15r44f2b`). The left wrapper is converted
    // here, before the right operand is pushed (row 15r44f2b).
    let target = match (descriptor(&left.ty()), descriptor(&right.ty())) {
        (Ok(left), Ok(right)) => promoted_kind(&left, &right),
        _ => None,
    };
    let flexible_left = matches!(left.ty(), Type::Flexible(..));
    let flexible_right = matches!(right.ty(), Type::Flexible(..));
    let mixed = (flexible_left || flexible_right)
        && descriptor(&left.ty()).ok() != descriptor(&right.ty()).ok();
    let refused = || {
        "a comparison of a platform boxed operand with another kind is not lowered yet (row 15r44f2b1)".to_owned()
    };
    if mixed && flexible_left && flexible_right {
        return Err(refused());
    }
    let left_null =
        target.and_then(|kind| null_tested_wrapper(left, &first, kind).map(|own| (own, kind)));
    // A platform wrapper left pushed boxed (`keeps_wrapper`) is converted by the null-tested conversion only.
    if mixed && flexible_left && left_null.is_none() && first.starts_with('L') {
        return Err(refused());
    }
    let first = match left_null {
        Some((own, kind)) => null_tested_conversion(code, own, kind),
        None => unbox_erased_operand(code, left, first)?,
    };
    // A `Long`, `Float` or `Double` compared with an `Int` literal (`seconds >= 0`, `x < 2`): kotlinc makes the
    // literal that kind's constant (`lconst_0`, `lcmp`; `ldc2_w 2.0d`, `dcmpg`), derived from kotlinc output.
    // An `Int` constant read (`Int.MAX_VALUE`, `Int.MIN_VALUE`) is folded the same way (`s > Int.MAX_VALUE` is
    // `ldc2_w 2147483647l; lcmp`, derived from kotlinc output, probe `e39`'s `checkedAdd`).
    let int_literal = match right {
        Expr::Const {
            value: kt_front::fir::Constant::Int(literal),
            ..
        } => Some(*literal),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } => match primitive_companion_constant(symbol) {
            Some(kt_asm::symbols::Constant::Int(literal)) => Some(literal),
            _ => None,
        },
        _ => None,
    };
    if matches!(first.as_str(), "J" | "F" | "D")
        && let Some(literal) = int_literal
    {
        push_constant(code, &literal_constant(&first, literal), &first);
        return Ok(first);
    }
    // Operands of different numeric kinds are converted to the wider one, the left one before the right is
    // pushed (`i < l` is `iload; i2l; lload; lcmp`; `Short` and `Byte` compare as `int`s). Derived from kotlinc
    // output, probes mix2 `b1`, `b2`, `d1`, mix4 `h9`.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Equals.kt:invoke
    let target = match (descriptor(&left.ty()), descriptor(&right.ty())) {
        (Ok(left), Ok(right)) => promoted_kind(&left, &right),
        _ => None,
    };
    let first = match target {
        Some(kind) if numeric_pushed(&first) => convert_to_kind(code, &first, kind),
        _ => first,
    };
    // A constant marks its line (`visitConst`), which is written again after an inline expansion
    // of the left operand forgot the current line (`x?.let(f) == true`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitConst
    if let Expr::Const { line, .. } = right
        && *line != 0
        && code.line_reset_at == Some(code.line_count())
    {
        code.line_mark(*line);
    }
    let second = push_compared_wrapper(code, facades, right, left)?;
    let second = match target
        .and_then(|kind| null_tested_wrapper(right, &second, kind).map(|own| (own, kind)))
    {
        Some((own, kind)) => null_tested_conversion(code, own, kind),
        None if mixed && flexible_right && second.starts_with('L') => return Err(refused()),
        None => unbox_erased_operand(code, right, second)?,
    };
    let second = match target {
        Some(kind) if numeric_pushed(&second) => convert_to_kind(code, &second, kind),
        _ => second,
    };
    if first != second || !matches!(first.as_str(), "I" | "Z" | "C" | "J" | "F" | "D") {
        return Err("a comparison of other types is not lowered yet (row 15r44f)".to_owned());
    }
    Ok(first)
}

/// Whether `expr`, a platform `Int!`/`Long!` local or Java call (not `valueOf`), is compared with `other` of a kind it
/// is converted to (`p < 3L`): it is pushed as its wrapper, for `null_tested_wrapper`.
fn keeps_wrapper(expr: &Expr<'_>, other: &Expr<'_>) -> bool {
    let Some(own) = platform_wrapper_primitive(expr) else {
        return false;
    };
    let is_local = matches!(expr, Expr::GetLocal { .. });
    let is_java_call = matches!(expr, Expr::Call { function, .. }
        if matches!(function.origin, Origin::Java) && function.name != "valueOf");
    let Ok(other) = descriptor(&other.ty()) else {
        return false;
    };
    (is_local || is_java_call) && promoted_kind(own, &other).is_some_and(|kind| kind != own)
}

/// Pushes a comparison operand; a platform wrapper that `keeps_wrapper` is pushed as its wrapper (a local is read
/// without its unboxing, a Java call without `platform_receiver`'s unboxing), so `null_tested_wrapper` converts it.
fn push_compared_wrapper<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
    other: &Expr<'a>,
) -> Result<String, String> {
    if !keeps_wrapper(expr, other) {
        return expression(code, facades, expr);
    }
    code.keep_platform_wrapper = matches!(expr, Expr::GetLocal { .. });
    code.boxed_store = matches!(expr, Expr::Call { .. });
    let pushed = expression(code, facades, expr);
    code.keep_platform_wrapper = false;
    code.boxed_store = false;
    pushed
}

/// The primitive (`I` or `J`) of a platform operand pushed as its wrapper, when a comparison converts it to a
/// different kind `target` (`J`, `F` or `D`): that conversion is null-tested (`null_tested_conversion`).
fn null_tested_wrapper(expr: &Expr<'_>, pushed: &str, target: &str) -> Option<&'static str> {
    let own = platform_wrapper_primitive(expr)?;
    (pushed == crate::lambda::boxed(own) && own != target && matches!(target, "J" | "F" | "D"))
        .then_some(own)
}

/// Converts the platform wrapper `own` on the stack to the compared kind `kind` as kotlinc does (derived from
/// kotlinc output, fixture `platcmp15r44f2b`):`dup; ifnull L; intValue; i2l; Long.valueOf; goto E; L: pop; aconst_null;
/// E: longValue`. The wrapper is read without a `checkcast`, as a call's wrapper is. A `null` throws at the
/// accessor of `kind`, as kotlinc's does.
fn null_tested_conversion<'a>(
    code: &mut Code<'a>,
    own: &'static str,
    kind: &'static str,
) -> String {
    let null = code.new_label();
    let end = code.new_label();
    code.op(op::DUP);
    code.insn(Insn::Jump(op::IFNULL, null));
    wrapper_value(code, own);
    convert_to_kind(code, own, kind);
    crate::lambda::box_value(code, kind);
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(null);
    code.op(op::POP);
    code.op(op::ACONST_NULL);
    code.mark(end);
    wrapper_value(code, kind);
    kind.to_owned()
}

/// `intValue`, `longValue`, `floatValue` or `doubleValue` of the wrapper of the primitive `prim`, on the stack.
fn wrapper_value<'a>(code: &mut Code<'a>, prim: &str) {
    let (owner, method, descriptor) = match prim {
        "I" => ("java/lang/Integer", "intValue", "()I"),
        "J" => ("java/lang/Long", "longValue", "()J"),
        "F" => ("java/lang/Float", "floatValue", "()F"),
        _ => ("java/lang/Double", "doubleValue", "()D"),
    };
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        owner.to_owned(),
        method.to_owned(),
        descriptor.to_owned(),
        false,
    ));
}

/// An operand of a comparison read from an erased generic (`p.first` of a `Pair<Int, String?>`,
/// whose value is an `Object`, or a boxed wrapper): unboxed to its primitive type, as kotlinc does
/// before the compare. kotlinc writes `getFirst; checkcast Number; intValue` for an `Int`, and
/// `checkcast Long; longValue` for a boxed `Long`. Derived from kotlinc output (`paireq15s4bt`); the
/// same unboxing as `int_operation`. The primitive `==` takes its operands at their primitive types
/// (`materializedAt`), so the erased read is unboxed before the compare.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Equals.kt:invoke
pub(super) fn unbox_erased_operand<'a>(
    code: &mut Code<'a>,
    expr: &Expr<'a>,
    operand: String,
) -> Result<String, String> {
    let Ok(wanted) = descriptor(&expr.ty()) else {
        return Ok(operand);
    };
    if !matches!(wanted.as_str(), "I" | "Z" | "C" | "J" | "F" | "D") {
        return Ok(operand);
    }
    // The erasure may be a bound (`Comparable` of `T : Comparable<T>`, row 15u37l2m, probe `ex`).
    let erased = operand == OBJECT_DESCRIPTOR
        || (operand.starts_with('L') && (is_erased_call(expr) || is_erased_property(expr)));
    if erased {
        crate::lambda::unbox_result(code, &wanted)
    } else if operand == crate::lambda::boxed(&wanted) {
        Ok(unbox_wrapper(code, &wanted))
    } else {
        Ok(operand)
    }
}

/// A generic member's erased value (`Object`, `p.second` of a `Pair<String, Int>`) that has the primitive
/// type `wanted` is unboxed to it, as kotlinc materializes a call at its type. Other values are unchanged.
/// Unboxes a receiver on the stack that is the wrapper of its own primitive `wanted` (`Integer` for `I`), with the
/// wrapper's accessor and no `checkcast`, as kotlinc reads a boxed safe-call temporary or smart-cast local (derived
/// from kotlinc output, probe `safeprim15u41e5a`: `dup; ifnull; invokevirtual Integer.intValue`). Returns the
/// primitive descriptor, or the pushed descriptor unchanged when it is not that wrapper.
pub(super) fn unbox_wrapper_receiver(
    code: &mut Code<'_>,
    pushed: String,
    ty: &Type,
    wanted: &str,
) -> String {
    let (wrapper, method) = match wanted {
        "I" => ("java/lang/Integer", "intValue"),
        "Z" => ("java/lang/Boolean", "booleanValue"),
        "C" => ("java/lang/Character", "charValue"),
        "J" => ("java/lang/Long", "longValue"),
        "D" => ("java/lang/Double", "doubleValue"),
        "F" => ("java/lang/Float", "floatValue"),
        _ => return pushed,
    };
    if pushed != format!("L{wrapper};") || descriptor(ty).as_deref() != Ok(wanted) {
        return pushed;
    }
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        wrapper.to_owned(),
        method.to_owned(),
        format!("(){wanted}"),
        false,
    ));
    wanted.to_owned()
}

pub(super) fn unbox_erased_part<'a>(
    code: &mut Code<'a>,
    expr: &Expr<'a>,
    pushed: String,
    wanted: &str,
) -> Result<String, String> {
    unbox_erased_checked(code, expr, pushed, wanted, true)
}

/// The left operand of a primitive operator (`it.value * 2.0`) is unboxed without the `<get-value>` check: kotlinc
/// checks only the operands that are arguments or extension receivers (derived from kotlinc output, probe `p2`, `b`
/// and `e` of row 15u39e10a2b2aaaaa: `getValue; checkcast Number; doubleValue; ldc 2.0; dmul`).
pub(super) fn unbox_operator_left<'a>(
    code: &mut Code<'a>,
    expr: &Expr<'a>,
    pushed: String,
    wanted: &str,
) -> Result<String, String> {
    unbox_erased_checked(code, expr, pushed, wanted, false)
}

pub(super) fn unbox_erased_checked<'a>(
    code: &mut Code<'a>,
    expr: &Expr<'a>,
    pushed: String,
    wanted: &str,
    check: bool,
) -> Result<String, String> {
    // The erasure of a type parameter is `Object` or its bound (`Comparable` of `T : Comparable<T>`, row 15u37l2m).
    let erased = pushed == OBJECT_DESCRIPTOR
        || (pushed.starts_with('L') && (is_erased_call(expr) || is_erased_property(expr)));
    if !erased
        || !matches!(expr, Expr::Call { .. } | Expr::GetProperty { .. })
        || !matches!(wanted, "I" | "Z" | "C" | "J" | "D" | "F")
        || self::descriptor(&expr.ty()).as_deref() != Ok(wanted)
    {
        return Ok(pushed);
    }
    if check {
        entry_value_check(code, expr);
    }
    crate::lambda::unbox_result(code, wanted)
}

/// The `value` of a `Map.Entry` of a Java map is a platform value (`V!`), read by its getter: it is checked under
/// `<get-value>(...)` before the `Number` read (derived from kotlinc output, fixture `mapentry15u39e10a2b2aaaa`:
/// `dup; ldc "<get-value>(...)"; checkNotNullExpressionValue; checkcast Number; intValue; iadd`). The same as the
/// `<get-key>` check of `Map.Entry` keys (`platform_entry_locals`).
pub(super) fn entry_value_check(code: &mut Code<'_>, expr: &Expr<'_>) {
    if let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        ..
    } = expr
        && symbol.name == "value"
        && matches!(symbol.ty, Type::Param { .. })
        && matches!(receiver_entry(expr), Some(id) if code.platform_entry_locals.contains(&id))
    {
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String("<get-value>(...)".to_owned())));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
}

/// The compare instruction of two `long`, `float` or `double` operands, which leaves an `int` for
/// the jump: `lcmp`, or `fcmpl`/`fcmpg` and `dcmpl`/`dcmpg`. kotlinc takes the `g` form for `<`,
/// `<=`, `==` and `!=`, and the `l` form for `>` and `>=`, so that a NaN compares as false.
pub(super) fn wide_compare(descriptor: &str, greater: bool) -> Option<i32> {
    match (descriptor, greater) {
        ("J", _) => Some(op::LCMP),
        ("F", false) => Some(op::FCMPG),
        ("F", true) => Some(op::FCMPL),
        ("D", false) => Some(op::DCMPG),
        ("D", true) => Some(op::DCMPL),
        _ => None,
    }
}

/// A statement of a block. Each one starts a line; temporaries of a statement are freed after it.
/// The statements of one block, in order: each one sees whether the statement before it in the same
/// block is a `Unit` expression.
pub fn block_statements<'a, 'b>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    list: impl IntoIterator<Item = &'b Statement<'a>>,
) -> Result<(), String>
where
    'a: 'b,
{
    code.after_unit = false;
    code.after_call_statement = false;
    let list: Vec<&Statement<'a>> = list.into_iter().collect();
    for (index, statement_) in list.iter().enumerate() {
        let next = list.get(index + 1).copied();
        statement_in_order(code, facades, statement_, next, None)?;
    }
    Ok(())
}

/// `block_statements` of an inlined lambda's body: a `println` reset marks the next statement's line
/// (`in_inline_lambda_body`).
pub fn lambda_statements<'a, 'b>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    list: impl IntoIterator<Item = &'b Statement<'a>>,
) -> Result<(), String>
where
    'a: 'b,
{
    let saved = std::mem::replace(&mut code.in_inline_lambda_body, true);
    let lowered = block_statements(code, facades, list);
    code.in_inline_lambda_body = saved;
    lowered
}

/// Lowers the statements of a body in order. `end_line` is the line of the body's closing brace, which is the line
/// of the last statement's next instruction.
pub fn statements_in_order<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    statements: &[Statement<'a>],
    end_line: Option<u32>,
) -> Result<(), String> {
    for (index, statement_) in statements.iter().enumerate() {
        let next = statements.get(index + 1);
        statement_in_order(code, facades, statement_, next, end_line)?;
    }
    Ok(())
}

/// Lowers one statement, with the line of the statement after it (or of the body's end) for a discarded safe inline
/// call's null path `nop`, which kotlinc writes only when that next line is another line (derived from kotlinc output,
/// probe `fa` and `fk` of row 15u43j1a).
pub(super) fn statement_in_order<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    statement_: &Statement<'a>,
    next: Option<&Statement<'a>>,
    end_line: Option<u32>,
) -> Result<(), String> {
    let saved = code.next_statement_line.take();
    code.next_statement_line = match next {
        Some(Statement::Expr(next)) => Some(next.line()).filter(|line| *line != 0),
        Some(_) => None,
        None => end_line,
    };
    let result = self::statement(code, facades, statement_);
    code.next_statement_line = saved;
    result
}

pub fn statement<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    statement: &Statement<'a>,
) -> Result<(), String> {
    let after_unit = std::mem::take(&mut code.after_unit);
    let after_inline = std::mem::take(&mut code.after_inline_call);
    code.statement_after_inline = after_inline;
    // A declaration or a `return` (not an assignment) whose value starts with an empty array takes its line at the call.
    code.declaring_local = matches!(
        statement,
        Statement::Local { .. } | Statement::Expr(Expr::Return { .. })
    );
    let writes = code.lateinit_writes;
    let result = statement_after(code, facades, statement, after_unit);
    code.statement_after_inline = false;
    // `println` is an `@InlineOnly` intrinsic, lowered in place with no reset of the line: the next statement does not mark its line
    // (derived from kotlinc output, fixture `fin15u22f1`: the finally copy's `println("fin")` after `println("body")`).
    // Inside an inlined lambda body (`run { println(1); println(2) }`) the `println` reset counts too: kotlinc writes
    // the next statement's line again, and `line()` would drop it as a repeat of the line before it
    // (derived from kotlinc output, probe `c`: `line 2: 12` at the second `iconst_2`).
    let in_inline_body = code.in_inline_lambda_body;
    code.after_inline_call = matches!(
        statement,
        Statement::Expr(Expr::Call { function, .. })
            if function.flags.inline
                && ((function.name != "println" && function.name != "print") || in_inline_body)
    );
    let stored = code.lateinit_writes - writes;
    if result.is_ok() && stored > 0 && !lateinit_stores_allowed(code, statement, stored) {
        return Err(
            "a store to a lateinit local in this statement is not lowered yet (row 15u40k2)"
                .to_owned(),
        );
    }
    code.declaring_local = false;
    code.pending_invoke_line = None;
    code.after_unit = matches!(statement, Statement::Expr(expr) if is_unit(&expr.ty()));
    code.after_call_statement = matches!(
        statement,
        Statement::Expr(expr) if is_unit(&expr.ty())
            && !matches!(expr, Expr::SetLocal { .. } | Expr::SetProperty { .. } | Expr::IncDec { .. })
    );
    result
}

/// Whether a statement may store a `lateinit` local (row 15u40k2): an `if`, a block, a store of an `if` or a block
/// (its branches are statements, checked one by one), and a store of a value that stores nothing else.
pub(super) fn lateinit_stores_allowed(
    code: &Code<'_>,
    statement: &Statement<'_>,
    stored: u32,
) -> bool {
    match statement {
        Statement::Expr(Expr::If { .. } | Expr::Block { .. }) => true,
        Statement::Local {
            value: Some(value), ..
        } => matches!(value, Expr::If { .. } | Expr::Block { .. }),
        Statement::Expr(Expr::SetLocal { id, value, .. }) => {
            matches!(value.as_ref(), Expr::If { .. } | Expr::Block { .. })
                || (stored == 1 && code.lateinit_locals.contains(id))
        }
        _ => false,
    }
}

/// The property of a `Delegates.observable` or `vetoable` local delegate (`n$delegate` holding the call), whose
/// inline markers are named `n` (row 15u35a1ab). Derived from kotlinc output (probe `obslocal15u35a1ab`).
pub(super) fn observable_delegate_local(name: Option<&String>, value: &Expr<'_>) -> Option<String> {
    let property = name?.strip_suffix("$delegate")?;
    let is_observable = matches!(
        value,
        Expr::Call { function, .. }
            if matches!(function.name.as_str(), "observable" | "vetoable")
                && matches!(&function.owner, Owner::Class(owner)
                    if owner.package == "kotlin.properties" && owner.relative == "Delegates")
    );
    is_observable.then(|| property.to_owned())
}

/// Whether an `if` with `else`, written as a statement, joins its branches' values (one `pop` after the join) rather than
/// popping each branch: its type is not `Unit` or `Nothing`, and neither branch is `Unit`, nor are two primitive branches of
/// different types (`if (c) f(x) else l(x)`, `Int` and `Long`, is per branch), nor is a branch an inline call (`else
/// body.use { .. }`, which kotlinc pops per branch; fixture `ifuse15s7i`), nor a postfix increment (fixture
/// `pullsink15u41jabbaa`). Derived from kotlinc output (probes `m1`, `b1`, `p5`, `t1`, `t4`).
fn value_statement_if(ty: &Type, then: &Expr<'_>, otherwise: &Expr<'_>) -> bool {
    let (then_ty, otherwise_ty) = (then.ty(), otherwise.ty());
    !is_unit(ty)
        && !is_nothing(ty)
        && !is_unit(&then_ty)
        && !is_unit(&otherwise_ty)
        && !(super::jump::primitive_result(&then_ty)
            && super::jump::primitive_result(&otherwise_ty)
            && descriptor(&then_ty).ok() != descriptor(&otherwise_ty).ok())
        && ![then, otherwise]
            .iter()
            .any(|branch| inline_branch(branch) || super::jump::increment_branch(branch))
}

/// Whether a branch of an `if` is an inline call, or a block whose last statement is one.
fn inline_branch(branch: &Expr<'_>) -> bool {
    match branch {
        Expr::Block { statements, .. } => {
            matches!(statements.last(), Some(Statement::Expr(last)) if inline_branch(last))
        }
        other => matches!(other, Expr::Call { function, .. } if function.flags.inline),
    }
}

pub(super) fn statement_after<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    statement: &Statement<'a>,
    after_unit: bool,
) -> Result<(), String> {
    match statement {
        // An `if` with `else` whose branches are values (`Int`, `String`, `Int?`, `Any` joined from `Int` and `String`) as a
        // statement: the branches join with their values on the stack and one `pop` follows the join, as an expression of
        // that type is discarded. Derived from kotlinc output (probes `b1`, `b2`, `p4`, `p5`, `p6`, `p8`, `q2`, `m1`):
        // `if (c) it.next() else it.next()` is `intValue` in each branch, `goto`, then one `pop`. The exceptions of
        // `value_statement_if` (a `Unit` branch, two primitive branches of different types, an inline call or an increment
        // as a branch) keep the per-branch `pop`.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
        Statement::Expr(
            expr @ Expr::If {
                then,
                otherwise: Some(otherwise),
                line,
                ty,
                ..
            },
        ) if value_statement_if(ty, then, otherwise) => {
            code.line(*line);
            code.value_statement_block = matches!(expr, Expr::If { then, .. } if matches!(then.as_ref(), Expr::Block { .. }));
            let start = code.insns().len();
            let pushed = expression(code, facades, expr);
            code.value_statement_block = false;
            let pushed = pushed?;
            // The join's pop goes when kotlinc's pop-backward propagation removes it (`pop_backward.rs`).
            if !join_pop_backward(code, start, &pushed, then, otherwise) {
                discard(code, &pushed);
            }
            Ok(())
        }
        Statement::Expr(Expr::If {
            condition,
            then,
            otherwise,
            line,
            ty,
        }) => {
            code.line(*line);
            let discards = otherwise.is_none() || !super::jump::primitive_result(ty);
            if_statement(
                code,
                facades,
                condition,
                then,
                otherwise.as_deref(),
                *line,
                discards,
            )
        }
        // The getter of a local delegated property is a method of the facade, written before the lambdas
        // (kotlinc's method order: `main$lambda$1` before `main$lambda$0`, derived from kotlinc output, row 15u35a).
        Statement::DelegatedGetter {
            function,
            line,
            user,
            map,
            interface,
        } => {
            let method = crate::lambda::delegate_getter(
                code,
                facades,
                function,
                *line,
                user.as_ref(),
                *map,
                *interface,
            )?;
            code.lambdas.insert(code.delegate_getters, method);
            code.delegate_getters += 1;
            Ok(())
        }
        // The setter of a local delegated `var` follows its getter (row 15u35a1).
        Statement::DelegatedSetter {
            function,
            line,
            user,
            map,
            interface,
        } => {
            let method = crate::lambda::delegate_setter(
                code,
                facades,
                function,
                *line,
                user.as_ref(),
                *map,
                *interface,
            )?;
            code.lambdas.insert(code.delegate_getters, method);
            code.delegate_getters += 1;
            Ok(())
        }
        // A block statement's locals end with it: the temporaries of an indexed compound assignment (`h.arr[0] += 9`)
        // are free for the locals after it (derived from kotlinc output, probe `i1`, `istore_1` after the statement).
        Statement::Expr(Expr::Block { statements, .. }) => {
            let scope = code.open_scope();
            block_statements(code, facades, statements)?;
            let end = code.here();
            code.close_scope(scope, end);
            Ok(())
        }
        Statement::Expr(Expr::Try {
            body,
            catches,
            finally,
            ty,
            line,
            ..
        }) => try_expression(
            code,
            facades,
            TryParts {
                body,
                catches,
                finally: finally.as_deref(),
                result: "V",
                line: *line,
                copy_line: false,
                nothing: is_nothing(ty),
                statement_value: (!is_unit(ty) && !is_nothing(ty))
                    .then(|| descriptor(ty))
                    .transpose()?,
            },
        )
        .map(|_| ()),
        // A local function is lowered with its file's methods, before the body that calls it.
        Statement::Function { .. } | Statement::LocalClass => Ok(()),
        // A `Unit` object that nothing uses is not evaluated: `{ Unit }`, `{ side(); Unit }` and a
        // `Unit` branch of an `if` statement write no instruction (derived from kotlinc output,
        // row 15r19q5).
        Statement::Expr(expr) if is_unit_object(expr) => Ok(()),
        Statement::Expr(expr) => {
            // A statement after a discarded inline call's value marks its line again, even on the same line.
            let after_discard = code.discarded_expansion_at.take() == Some(code.line_count());
            // A `println` of an empty vararg call after an expansion reset the last line writes no statement
            // mark: the call's invoke is the first mark (`println(1); println(sum())`, row 15u45b1).
            let reset_empty_vararg_print = code.line_reset_at == Some(code.line_count())
                && matches!(expr, Expr::Call { function, dispatch: None, args, .. }
                    if is_println(function) && matches!(args.as_slice(), [Argument::Value(arg)] if is_empty_vararg_call(arg)));
            if !is_empty_vararg_call(expr)
                && !is_unbound_class_return(expr)
                && !reset_empty_vararg_print
            {
                // A call after an iterator loop is marked again even on the loop's line (a `return` is not:
                // derived from kotlinc output, probes ln and forslot15s4l `fun a`).
                if code.loop_exit_at == Some(code.line_count())
                    && !matches!(expr, Expr::Return { .. })
                {
                    let mapped = code.map_line(expr.line());
                    code.line_forced(mapped);
                } else if after_unit || after_discard {
                    code.statement_line(expr.line());
                } else if code.statement_after_inline {
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
                    // The inline call's expansion reset the last line, so the next statement's line is written again.
                    let mapped = code.map_line(expr.line());
                    code.line_replace_here(mapped);
                } else {
                    code.line(expr.line());
                }
            }
            let saved = code.save_slots();
            // The value of a call that is a statement is discarded, which its expansion does not load.
            code.statement_call = matches!(expr, Expr::Call { .. });
            code.discarded_java_call = std::ptr::from_ref(expr) as usize;
            code.statement_increment =
                matches!(expr, Expr::IncDec { .. } | Expr::SafeIncDec { .. })
                    && !code
                        .value_popped_bodies
                        .contains(&(std::ptr::from_ref(expr) as usize));
            // A safe inline call is nullable, so a wide value of its lambda is boxed (`body?.use { it.copyTo(o) }`).
            // A discarded safe inline call is not boxed: its value is popped where it is (see `safe_call_with`).
            // A discarded safe link after a `String.plus` link (`p?.plus("b")?.length`) boxes its value before the `pop`:
            // refused until lowered (row 15u36ah4c).
            if string_plus_chain_statement(expr) {
                return Err(
                    "a discarded safe call on a `String.plus` link is not lowered yet (row 15u36ah4c)".to_owned(),
                );
            }
            code.safe_statement =
                matches!(expr, Expr::Call { safe: true, function, .. } if function.flags.inline);
            code.boxed_branch |= !code.safe_statement
                && matches!(expr, Expr::Call { safe: true, function, .. } if function.flags.inline);
            code.elvis_statement = matches!(expr, Expr::Elvis { .. });
            code.as_statement = matches!(
                expr,
                Expr::TypeOp {
                    operator: kt_front::fir::TypeOperator::As,
                    ..
                }
            );
            code.discarded_when = matches!(expr, Expr::When { .. });
            let pushed = expression(code, facades, expr);
            code.as_statement = false;
            code.discarded_when = false;
            code.statement_call = false;
            code.discarded_java_call = 0;
            code.statement_increment = false;
            code.boxed_branch = false;
            code.elvis_statement = false;
            code.safe_statement = false;
            let pushed = pushed?;
            // A discarded `!!` of a primitive read from its `Object` cell is popped after its check, with no unboxing
            // (`n!!;` of a captured `Int?`: `getfield; dup; checkNotNull; pop`, row 15r44g1a, probe `all`).
            let pushed = if matches!(expr, Expr::NotNull { .. })
                && !pushed.starts_with(['L', '['])
                && code.drop_checked_unbox()
            {
                "Ljava/lang/Object;".to_owned()
            } else {
                pushed
            };
            let pushed = if matches!(expr, Expr::Call { function, .. } if !function.flags.inline) {
                // The discarded result of a function value's `invoke` is popped as its erased `Object`:
                // kotlinc does not unbox it (`f()` with `val f = { 5 }`, `g()` with `g: () -> Int`,
                // `h(1)`, `prop()`, `f.invoke()`; derived from kotlinc output, row 15r19q4).
                // A call that returns its wrapper (`it.next()` of an `Iterator<Int>` class, `Integer` returned) is popped
                // without its `intValue` (fixture `discard15u35d2ea`, derived from kotlinc output).
                let unboxed = !pushed.starts_with(['L', '['])
                    && ((is_function_invoke(expr) || is_generic_discard(expr))
                        && code.drop_unbox()
                        || code.drop_wrapper_unbox());
                code.drop_discarded_result_cast();
                if unboxed {
                    "Ljava/lang/Object;".to_owned()
                } else {
                    pushed
                }
            } else {
                pushed
            };
            // An inlined lambda whose value is discarded left no value (row 15r44c).
            let pushed = if std::mem::take(&mut code.no_value_expansion) {
                "V".to_owned()
            } else {
                pushed
            };
            // A safe call whose `Unit` value is discarded pushes nothing on either path.
            let pushed = if matches!(expr, Expr::Call { safe: true, .. })
                && pushed == "Lkotlin/Unit;"
                && code.drop_safe_unit_value()
            {
                "V".to_owned()
            } else {
                pushed
            };
            // An inlined call that never returns (`error(..)`) leaves no value to drop.
            let inlined_nothing = is_nothing(&expr.ty())
                && matches!(expr, Expr::Call { function, .. } if function.flags.inline && function.flags.body_class.is_some());
            if !inlined_nothing {
                if pushed != "V" {
                    code.optional_expansion_nop();
                }
                // A discarded inline call's value is popped with no line of its own: the line the
                // expansion ended on (written after its `nop`) is not marked again before the `pop`
                // (derived from kotlinc output, probe `x2`: `listOf(3).map { it }` as a statement).
                if pushed != "V"
                    && matches!(expr, Expr::Call { function, .. } if function.flags.inline)
                    && std::mem::take(&mut code.line_after_expansion)
                    && let Some(line) = code.last_line()
                {
                    code.drop_line_at_end(line);
                }
                // A discarded user inline call whose expansion ends with a pure load of a narrow value (`return this`,
                // `aload_1`) is `nop` for the load and no `pop`: kotlinc's TemporaryVariablesElimination turns `aload; pop`
                // into `nop` (simplifyTrivialInstructions), and PopBackwardPropagation's combineWithPop is the same
                // pure-push rule. Derived from kotlinc output, probe `v11` of row 15u48bba (`x.tap { it.show("a") }`
                // as a statement, `tap` returns its receiver). The `nop` stays only where the debugger range needs it
                // (RedundantNopsCleanup), which the nop before the `return` keeps here.
                let pure_load = pushed != "V"
                    && !matches!(pushed.as_str(), "J" | "D")
                    && matches!(expr, Expr::Call { function, .. } if function.flags.inline);
                if pure_load
                    && let Some(index) = code
                        .insns()
                        .iter()
                        .rposition(|insn| !matches!(insn, Insn::Label(_)))
                    && matches!(code.insns()[index], Insn::Var(op::ALOAD | op::ILOAD, _))
                {
                    code.replace_insn(index, Insn::Op(op::NOP));
                } else {
                    discard(code, &pushed);
                }
                if pushed != "V"
                    && matches!(expr, Expr::Call { function, .. } if function.flags.inline)
                {
                    code.discarded_expansion_at = Some(code.line_count());
                }
            }
            // A call of a function that returns `Nothing` is followed by kotlinc's exception for a
            // value that cannot come back, which ends the path.
            // An inlined call (`error(..)`) ends with its own `athrow`; one that returns its `Nothing` value without
            // throwing (`getOrThrow()` of a `Result<Nothing>`) is followed by the exception too.
            if matches!(expr, Expr::Call { function, .. } if !(function.flags.inline && function.flags.body_class.is_some()) || !ends_with_athrow(code))
                && is_nothing(&expr.ty())
            {
                nothing_value_exception(code);
            }
            // An element increment (`a[i]++`) keeps its temporaries to the end of the block, as its statement does
            // not free them (see `increment_element`).
            if !matches!(expr, Expr::IncDec { target, .. } if matches!(&**target, Expr::Call { function, .. } if function.name == "get"))
            {
                code.free_temporaries(saved);
            }
            Ok(())
        }
        // A `lateinit var` declaration stores `null` (kotlinc's `LateinitLowering` sets its initializer to `null`,
        // derived from kotlinc output, fixture `lateinitlocal15u40k`).
        Statement::Local {
            id,
            value: None,
            line,
        } if code.lateinit_locals.contains(id) => {
            code.line(*line);
            // A `lateinit` local that a closure captures is a `Ref` cell with no value stored (row 15u40k1).
            if code.shared_locals.contains(id) {
                return shared_declaration(code, facades, *id, None, 0);
            }
            let descriptor = descriptor(
                code.types
                    .get(id)
                    .ok_or("a lateinit local without a type")?,
            )?;
            code.op(op::ACONST_NULL);
            let slot = code.next_slot();
            code.store(&descriptor, slot);
            let start = code.here();
            code.declare(*id, &descriptor, start, false);
            code.lateinit_bits.insert(*id, LATE_NULL);
            Ok(())
        }
        Statement::Local {
            id,
            value: Some(value),
            line: declaration_line,
        } => {
            // Only a call's value: a constant initializer makes the `val` a smart cast to its type, so the cast is no
            // check (`val s: Any = "str"; s as String`, sweep `s75`).
            if code.val_locals.contains(id) && matches!(value, Expr::Call { .. }) {
                code.call_vals.insert(*id);
            }
            // A value class stored in a local of another class type (`val a: Any = l`) is boxed by kotlinc, which is
            // not lowered yet (row 15u40f). A local of the value class (or of a type parameter) is not boxed.
            if is_any_value_class(&value.ty())
                && !is_primitive_value_class(&value.ty())
                && !is_array_value_class(&value.ty())
                && !is_non_null_result(&value.ty())
                && code.types.get(id).is_some_and(|declared| {
                    !matches!(declared, Type::Param { .. })
                        && !same_value_class(declared, &value.ty())
                        && !descriptor(declared)
                            .is_ok_and(|wanted| value_boxed_as(&value.ty(), &wanted))
                })
            {
                return Err(format!(
                    "line {declaration_line}: a value class stored in a local of another type is not boxed yet (row 15u40f)"
                ));
            }
            // `val r: IntProgression = 0..n`: the declared type is wider than the initializer's `IntRange`, which
            // kotlinc iterates through (`DefaultProgressionHandler` takes the initializer's type). Not lowered yet.
            // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/DefaultProgressionHandler.kt:DefaultProgressionHandler
            // A member of a generic Java class whose declared result has a type parameter (`ArrayList.get`,
            // `removeAt`, `iterator`, `listIterator`, `subList`) is checked when stored in a local, an inferred
            // one too, whose type is then its non-null bound (`val g = al.get(1)`): the local is an `int` for an
            // `Int` member, not a wrapper. A Java member whose result has no type parameter (`Properties.getProperty`,
            // `String.valueOf`) keeps its platform type when inferred. Derived from kotlinc output (rows 15u3b1,
            // 15u30b1; probes a1, v2, v3, v4, v5, w1, v7).
            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:visitTypeOperator (IMPLICIT_NOTNULL)
            let generic_member = matches!(value, Expr::Call { function, dispatch: Some(receiver), .. }
                if matches!(function.origin, Origin::Java | Origin::Builtin)
                    && mentions_type_param(&function.return_type)
                    && receiver_class(receiver).is_some_and(|class| class.internal_name() == "java/util/ArrayList"))
                // A `keys` (or `values`, `entries`) read of a `HashMap` is a platform value of a generic type
                // (`val ks = hm.keys` is `<get-keys>(...)` checked, then a non-null `MutableSet`; probe w2).
                || matches!(value, Expr::GetProperty { property: kt_front::fir::PropertyTarget::Property(symbol), dispatch: Some(receiver), .. }
                if matches!(symbol.origin, Origin::Builtin)
                    && mentions_type_param(&symbol.ty)
                    && receiver_class(receiver).is_some_and(|class| class.internal_name() == "java/util/HashMap"));
            if generic_member
                && let Some(Type::Flexible(lower, _)) = code.types.get(id).cloned()
                && matches!(
                    lower.as_ref(),
                    Type::Class {
                        nullable: false,
                        ..
                    }
                )
            {
                code.types.insert(*id, *lower);
            }
            if let Some(declared) = code.types.get(id).and_then(|ty| descriptor(ty).ok())
                && let Some(initial) = descriptor(&value.ty()).ok()
                && WIDENED_PROGRESSIONS.contains(&(declared.as_str(), initial.as_str()))
            {
                code.widened_progressions.insert(*id);
            }
            if code.shared_locals.contains(id) {
                return shared_declaration(code, facades, *id, Some(value), *declaration_line);
            }
            // A `T::class` value takes its line after the value is computed, at the store (see
            // `is_unbound_class_return`), not at the statement's start.
            // After an expansion reset, a declaration of an empty vararg call writes no statement mark: the call's
            // invoke is the first mark (`println(1); val x = sum()`, row 15u45b1).
            let reset_empty_vararg =
                code.line_reset_at == Some(code.line_count()) && is_empty_vararg_call(value);
            if !is_unbound_class(value)
                && !is_empty_type_parameter_array(value)
                && !reset_empty_vararg
            {
                if after_unit {
                    code.statement_line(value.line());
                } else if code.statement_after_inline {
                    // The declaration after an inline call's expansion on its line marks the line again (row 15r35aq12b).
                    let mapped = code.map_line(value.line());
                    code.line_replace_here(mapped);
                } else {
                    code.line(value.line());
                }
            }
            // A local without a declared function type takes the reference's own `KFunction` type.
            let inferred = matches!(code.types.get(id), Some(Type::Class { id, .. }) if id.package == "kotlin.reflect");
            let reference_local = match value {
                Expr::CallableReference { .. } => code.names.get(id).cloned(),
                _ => None,
            };
            code.reference_local = reference_local;
            code.marker_local = code.names.get(id).cloned();
            // A `Delegates.observable` local delegate names its inline markers after the property, and its first
            // number is taken by the property reference (`$i$a$-observable-MainKt$main$n$2`, row 15u35a1ab).
            if let Some(property) = observable_delegate_local(code.names.get(id), value) {
                code.marker_local = Some(property);
                let base = code.marker_base();
                code.marker_counts.insert(base, 1);
            }
            let reflect_value = inferred && matches!(value, Expr::CallableReference { .. });
            code.reference_reflect = reflect_value;
            // A `try` takes its temporary after the local's slot, as kotlinc allocates it. So does an
            // inline call, whose body's locals come after the local.
            // A `$default` call with a `vararg` (`split("/", limit = 2)`) keeps its array's slot below its
            // local: the array comes first, the local after it, and the array's slot is freed after the
            // store (`hole_local`), in an inlined lambda, whose locals kotlinc remaps. In a plain
            // function body the local's slot comes first. Derived from kotlinc output (`InspectionKt`,
            // `ParserKt.parseStatus`).
            let array_call = !(code.marker_scope.is_empty() && code.lambda_scope.is_empty())
                && matches!(value, Expr::Call { function, args, .. }
                if !function.flags.inline
                    && args.iter().any(|argument| matches!(argument, Argument::Vararg(..)))
                    && args.iter().any(|argument| matches!(argument, Argument::Default)));
            // A Java call of a value class of the module stored in a local: a nullable local keeps the box (`checkcast`
            // only), a non-null one reads it unboxed (row 15u40c3; derived from kotlinc output, probes `a1`, `a3`). An
            // inferred platform local is not lowered yet.
            if java_value_class_call(value) {
                code.java_value_use = match code.types.get(id) {
                    // A nullable local over a reference is stored as its underlying value, null-safely (row 15u40c3c).
                    Some(
                        ty @ Type::Class {
                            id, nullable: true, ..
                        },
                    ) if is_module_value_class(ty) => {
                        let reference = value_class_underlying(id)
                            .is_some_and(|underlying| underlying.starts_with(['L', '[']));
                        let kind = if reference {
                            JavaValueUse::NullableStored
                        } else {
                            JavaValueUse::Stored
                        };
                        Some((std::ptr::from_ref(value) as usize, kind))
                    }
                    Some(
                        ty @ Type::Class {
                            nullable: false, ..
                        },
                    ) if is_module_value_class(ty) => {
                        Some((std::ptr::from_ref(value) as usize, JavaValueUse::NonNull))
                    }
                    // An inferred local of a platform type (`val p = dq.poll()`, `Id!`) keeps the box, as a nullable
                    // one does (row 15u40c3b; derived from kotlinc output, probe `b1`).
                    Some(Type::Flexible(lower, _)) if is_module_value_class(lower) => {
                        Some((std::ptr::from_ref(value) as usize, JavaValueUse::Stored))
                    }
                    _ => None,
                };
            }
            // A local whose initializer is a call of a function returning `Nothing` (`val x: Int = runCatching { .. }
            // .getOrThrow()`): the call ends the path with kotlinc's exception (or its own `athrow`), and the store after
            // it is dead, so no store is written. The local's slot is still taken: kotlinc's `$i$a` of the call's
            // expansion is one slot above it, and the slot stays in `locals` (derived from kotlinc output, probe `p4` of
            // row 15h246b3a).
            if is_nothing(&value.ty()) && matches!(value, Expr::Call { .. }) {
                let declared = code
                    .types
                    .get(id)
                    .map_or(Ok("Ljava/lang/Object;".to_owned()), descriptor)?;
                let slot = code.reserve(u32::from(width(&declared)));
                let pushed = expression(code, facades, value)?;
                nothing_call_end(code, value, &pushed);
                // The local is declared after its (absent) store, so that the code after it, which is dead as the path
                // ends here, lowers its reads; the dead-code pass removes them with their entries.
                let start = code.here();
                code.declare_at(*id, &declared, slot as u16, start);
                return Ok(());
            }
            let array_start = code.save_slots();
            let reserved = match value {
                _ if array_call => None,
                Expr::Try { ty, .. } => Some(code.temporary(&descriptor(ty)?)),
                // A `Unit` inline call (`val r = run { Unit }`) takes its object's slot before the marker,
                // as its local does (derived from kotlinc output, probes `r19q5b1`, `p3`).
                Expr::Call { function, ty, .. } if function.flags.inline => {
                    let stored = if is_unit(ty) {
                        UNIT_OBJECT.to_owned()
                    } else {
                        descriptor(ty)?
                    };
                    Some(code.temporary(&stored))
                }
                // A call whose arguments are reordered into temporaries (`Block`) has them after
                // the local; in an inlined lambda, whose locals kotlinc remaps, after them.
                Expr::Block { ty, .. } => {
                    if code.marker_scope.is_empty() && code.lambda_scope.is_empty() {
                        Some(code.temporary(&descriptor(ty)?))
                    } else {
                        None
                    }
                }
                // Any other value's temporaries come after the local's slot, as kotlinc allocates it first.
                _ => match code.types.get(id).cloned() {
                    // A call of a lambda is expanded in place, and its body's locals come first.
                    Some(local_ty)
                        if !matches!(value, Expr::Const { .. })
                            && !matches!(value, Expr::Call { dispatch: Some(dispatch), function, .. }
                                if function.name == "invoke" && matches!(dispatch.as_ref(), Expr::GetLocal { .. })) =>
                    {
                        // A `Unit` local is stored as its object (`val v = Unit` is `Lkotlin/Unit;`), so it
                        // takes a slot, which its `V` descriptor would not (derived from kotlinc output,
                        // row 15r19q5).
                        let stored = if is_unit(&local_ty) {
                            UNIT_OBJECT.to_owned()
                        } else {
                            descriptor(&local_ty)?
                        };
                        Some(code.temporary(&stored))
                    }
                    _ => None,
                },
            };
            // A `var` written in an inlined lambda is zero-initialized before its initializer, in the slot the
            // local takes: the slot is taken first, so the initializer's temporaries come after it (derived from
            // kotlinc output, `var x = 3; run { x++ }`: `iconst_0; istore_0; iconst_3; istore_0`, row 15r44c1).
            // An `if` initializer with an inline call in a branch (`val r = if (c) with("abc") { length } else 0`): kotlinc
            // lowers the branch with one more slot taken after the local's, so the call's temporaries start at the slot
            // after it. Derived from kotlinc output (fixture `ifwith15u49dda`, `-Xno-optimize`: `r` is slot 1, the `with`
            // argument temporary slot 2, its receiver slot 3 and its marker slot 4; the optimized output keeps slot 2
            // empty). The slot is freed at the store (`free_temporaries(slot + kept)`), so the next local takes it.
            if let Some(local) = reserved
                && code.next_slot() == local + 1
                && matches!(value, Expr::If { then, otherwise: Some(otherwise), .. }
                    if inline_call_with_value_argument(then) || inline_call_with_value_argument(otherwise))
            {
                code.temporary(OBJECT_DESCRIPTOR);
            }
            let defaulted = if code.defaulted_locals.contains(id) {
                if matches!(value, Expr::Block { .. }) || array_call {
                    return Err(format!(
                        "line {declaration_line}: a `var` written in an inlined lambda with this initializer is not lowered yet (row 15r44c2)"
                    ));
                }
                let zero = match code.types.get(id) {
                    Some(ty) => descriptor(ty)?,
                    None => {
                        return Err(format!(
                            "line {declaration_line}: a local without a type (row 15r44c2)"
                        ));
                    }
                };
                // The `Ref` cell class of the local's kind is listed in the `InnerClasses` (derived from kotlinc
                // output for `Int`, `Long`, `Double` and a reference; other kinds are not measured, row 15r44c3).
                let cell = match zero.as_str() {
                    "I" => "IntRef",
                    "J" => "LongRef",
                    "D" => "DoubleRef",
                    "F" => "FloatRef",
                    "Z" => "BooleanRef",
                    "B" => "ByteRef",
                    "S" => "ShortRef",
                    "C" => "CharRef",
                    d if d.starts_with('L') || d.starts_with('[') => "ObjectRef",
                    _ => {
                        return Err(format!(
                            "line {declaration_line}: a `var` of this type written or read in an inlined lambda is not lowered yet (row 15r44c3)"
                        ));
                    }
                };
                let object_cell = cell == "ObjectRef";
                let cell = format!("kotlin/jvm/internal/Ref${cell}");
                if !code.inline_refs.contains(&cell) {
                    code.inline_refs.push(cell);
                }
                let slot = match reserved {
                    Some(slot) => slot,
                    // A wide `var` takes its slot after `maxLocals` (`place_captured_wide`).
                    None if matches!(zero.as_str(), "J" | "D") => code.captured_wide_slot()?,
                    None => code.temporary(&zero),
                };
                // An `Int` or `Long` `var` initialized with zero keeps one store: kotlinc writes the zero store and the
                // initializer's identical pair once (derived from kotlinc output: `var r = 0` in `repeat { r = r + 2 }`
                // and `var x = 0` in `sumOf { x += it }`, sweep `v28`; `var r = 0L`, probe `q5`).
                if !zero_store_once(&zero, value) {
                    match zero.as_str() {
                        "J" => code.op(op::LCONST_0),
                        "F" => code.op(op::FCONST_0),
                        "D" => code.op(op::DCONST_0),
                        "I" | "Z" | "B" | "S" | "C" => code.push_int(0),
                        _ => code.op(op::ACONST_NULL),
                    }
                    code.store(&zero, slot);
                }
                let start = code.here();
                code.declare_at(*id, &zero, slot, start);
                // The table describes a reference `var` as its `Ref` cell's element, `Object`
                // (`CapturedVarsOptimizationMethodTransformer.rewriteRefValue`).
                if object_cell && let Some(node) = code.open.last_mut() {
                    node.descriptor = OBJECT_DESCRIPTOR.to_owned();
                }
                Some((slot, zero))
            } else {
                None
            };
            // A platform local copied from one already checked (`val z = y` after `println(y)`) is known non-null,
            // so the copy is not checked on its own loads. Derived from kotlinc output, probe `s15u40e1aaaa`
            // (`aload_1; astore_2; aload_2; intValue`: no `checkNotNull` on `z`).
            let checked_copy = matches!(value, Expr::GetLocal { id: source, .. }
                if matches!(code.types.get(id), Some(Type::Flexible(..)))
                    && code.slots.get(source).is_some_and(|(slot, _)| code.checked_platform_slots.contains(&i32::from(*slot))));
            // An inline call that returns a platform `String` (`val r = with(StringBuilder()) { toString() }`, `val r = run
            // { .. }`) is checked under its text, and its local keeps the platform type. Derived from kotlinc output (probes
            // `p3`, `pa`, `pc` of row 15u49dd: `dup; ldc "with(...)"; checkNotNullExpressionValue; astore_0`). A platform
            // `StringBuilder` result of `with` (`append` as the last call) is not checked by kotlinc, so only `String` is.
            let inline_platform = matches!(value, Expr::Call { function, .. }
                    if function.flags.inline && function.flags.body_class.is_some())
                && matches!(value.ty(), Type::Flexible(..))
                && matches!(code.types.get(id), Some(Type::Flexible(lower, _))
                    if matches!(lower.as_ref(), Type::Class { nullable: false, .. })
                        && descriptor(lower).is_ok_and(|d| d == "Ljava/lang/String;"));
            // kotlinc's IR holds the platform value in a temporary declared before the initializer (`irLetS`, as
            // `reserve_platform_check`), so the call's own temporaries come after it. Derived from kotlinc output with
            // `-Xno-optimize` (row 15u49daaa): `astore_1; aload_1; ldc "with(...)"; checkNotNullExpressionValue; aload_1;
            // checkcast String; astore_0` after `with`'s receiver in slot 2. The temporary is freed once checked.
            let inline_check_slots = inline_platform.then(|| {
                let saved = code.save_slots();
                code.temporary(OBJECT_DESCRIPTOR);
                saved
            });
            let mut pushed = match value {
                Expr::Try {
                    body,
                    catches,
                    finally,
                    ty,
                    line,
                    ..
                } => try_expression(
                    code,
                    facades,
                    TryParts {
                        body,
                        catches,
                        finally: finally.as_deref(),
                        result: &descriptor(ty)?,
                        line: *line,
                        copy_line: true,
                        nothing: false,
                        statement_value: None,
                    },
                )?,
                _ => {
                    // An inline call stored in a local is a statement's expression, which kotlinc
                    // marks with its line again after the expansion's return (`library::expand`).
                    code.stored_expansion =
                        matches!(value, Expr::Call { function, .. } if function.flags.inline);
                    code.stored_unit_call = code.stored_expansion && is_unit(&value.ty());
                    code.initializer_expansion = code.stored_expansion;
                    code.local_elvis = matches!(value, Expr::Elvis { left, .. } if matches!(left.as_ref(), Expr::Call { safe: true, .. }));
                    code.store_value = true;
                    code.boxed_store = boxed_platform_elvis(value)
                        || matches!(value, Expr::Call { function, .. }
                        if !function.flags.inline
                            && matches!(function.origin, Origin::Java)
                            && (matches!(code.types.get(id), Some(Type::Flexible(lower, _))
                                if descriptor(lower).is_ok_and(|d| crate::lambda::boxed(&d) != d))
                                // A platform `Int!`/`Long!` Java call stored in a nullable `Int?`/`Long?` local
                                // is stored as its wrapper, unchecked (row 15r35aq15c; derived from kotlinc
                                // output: `val x: Int? = Integer.getInteger("p")` is `invokestatic; astore_0`).
                                || (matches!(value.ty(), Type::Flexible(..))
                                    && platform_wrapper_primitive(value).is_some_and(|prim| {
                                        code.types.get(id).is_some_and(|ty| {
                                            descriptor(ty).is_ok_and(|d| d == crate::lambda::boxed(prim))
                                        })
                                    }))));
                    // A platform primitive of a Java generic call stored in an `Object` local (`val a: Any = l.get(0)`) is
                    // stored unread, as the `Object` it is: no check, no unbox, no rebox (`raw_generic_argument`; derived
                    // from kotlinc output, probe `store15u39g2`: `invokevirtual get; astore_1`).
                    // A generic Kotlin call of such a value (`val a: Any = id(l.get(0))`) is checked under its text and stored
                    // unboxed-free (`object_store_call`; derived from kotlinc output, probe `store15u39g2`: `dup; ldc "id(...)";
                    // checkNotNullExpressionValue; astore`).
                    let object_local = code
                        .types
                        .get(id)
                        .is_some_and(|ty| descriptor(ty).is_ok_and(|d| d == OBJECT_DESCRIPTOR));
                    let platform_primitive = matches!(value, Expr::Call { .. })
                        && matches!(value.ty(), Type::Flexible(..))
                        && descriptor(&value.ty()).is_ok_and(|d| !d.starts_with('L'));
                    code.raw_generic_argument = (object_local
                        && platform_primitive
                        && matches!(value, Expr::Call { function, .. } if matches!(function.origin, Origin::Java)))
                    .then(|| std::ptr::from_ref(value) as usize);
                    code.object_store_call = (object_local
                        && platform_primitive
                        && matches!(value, Expr::Call { function, .. } if !matches!(function.origin, Origin::Java)
                            && matches!(function.return_type, Type::Param { .. })))
                    .then(|| std::ptr::from_ref(value) as usize);
                    // A platform local copied into another platform local (`val y = x`) keeps its wrapper, as
                    // kotlinc stores it (row 15r35aq15c; derived from kotlinc output: `aload_0; astore_1`).
                    // An inferred local of a platform parameter (`val y = it`) is stored as the wrapper too (row 15u40e1aa).
                    code.keep_platform_wrapper = matches!(value, Expr::GetLocal { .. })
                        && matches!(code.types.get(id), Some(Type::Flexible(..)))
                        && platform_wrapper_primitive(value).is_some();
                    // The local holds the wrapper, so it is a platform local: its uses are checked and unboxed as a
                    // platform parameter's are (`println(y)`: `aload_1; checkNotNull; aload_1; intValue`).
                    if code.keep_platform_wrapper {
                        code.platform_parameters.insert(*id);
                        code.boxed_locals.insert(*id);
                    }
                    // A platform wrapper parameter stored in a primitive `Int` local is checked before its unboxing
                    // (`aload_0; checkNotNull; aload_0; intValue; istore_1`), once per slot; a `val y = it` keeps the
                    // wrapper and is not checked. Derived from kotlinc output, probe `a2` of row 15u40e1a.
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:generateNonNullAssertion
                    code.check_platform_load = code.types.get(id).is_some_and(|ty| {
                        !matches!(ty, Type::Flexible(..)) && descriptor(ty).is_ok_and(|d| d == "I")
                    }) && matches!(unwrap_smart_cast(value), Expr::GetLocal { id: read, .. } if code.platform_parameters.contains(read));
                    // A primitive `apply`/`with` stored in a reference local (`val r: Any = 7.apply { }`) is boxed
                    // twice by this lowering (a VerifyError or a wrong box); not lowered (row 15u22c6c).
                    // A `Long` or `Double` receiver stored in a reference local keeps its wide slot, where kotlinc boxes it
                    // first (row 15u22c6ca); `Int` and `Char` receivers are lowered (row 15u22c6c).
                    if let Expr::Call { function, .. } = value
                        && function.flags.inline
                        && matches!(function.name.as_str(), "apply" | "with")
                        && code.types.get(id).is_some_and(|declared| {
                            descriptor(declared).is_ok_and(|d| d.starts_with('L'))
                        })
                        && descriptor(&value.ty()).is_ok_and(|d| matches!(d.as_str(), "J" | "D"))
                    {
                        return Err(format!(
                            "a primitive `{}` stored in a reference local is not lowered yet (row 15u22c6ca)",
                            function.name
                        ));
                    }
                    code.local_initializer = code.stored_expansion;
                    code.chain_inline_receiver = chain_on_inline(value);
                    code.return_value_at = std::ptr::from_ref::<Expr<'_>>(value) as usize;
                    code.inline_value_sink = code
                        .types
                        .get(id)
                        .is_some_and(|declared| same_value_class(declared, &value.ty()))
                        && is_inline_value(facades, value);
                    // The local has the call's own primitive type, so the call's value is not boxed for a consumer
                    // (`val b = both(6) { .. }`, row 15u21a5aa).
                    code.inline_result_primitive = crate::inline::is_primitive_inline_call(value)
                        && code.types.get(id).is_some_and(|declared| {
                            descriptor(declared)
                                .is_ok_and(|d| descriptor(&value.ty()).is_ok_and(|v| v == d))
                        });
                    let pushed = if array_call {
                        expression_value(code, facades, value)
                    } else if matches!(
                        value,
                        Expr::Elvis { .. }
                            | Expr::If { .. }
                            | Expr::TypeOp {
                                operator: kt_front::fir::TypeOperator::SmartCast,
                                ..
                            }
                    ) && let Some(declared) =
                        code.types.get(id).and_then(|ty| descriptor(ty).ok())
                    {
                        // An elvis of a supertype declared for the local casts each branch (see `expression_returning`).
                        // A platform branch of an `if` stored in a non-null declared local is checked (`check_platform_branch`).
                        code.join_sink_non_null = matches!(
                            code.types.get(id),
                            Some(Type::Class {
                                nullable: false,
                                ..
                            })
                        );
                        let lowered = expression_returning(code, facades, value, &declared);
                        code.join_sink_non_null = false;
                        lowered
                    } else if matches!(value, Expr::GetLocal { .. })
                        && lambda_box_local(code, value).is_some()
                        && code
                            .types
                            .get(id)
                            .and_then(|ty| descriptor(ty).ok())
                            .as_deref()
                            == Some(OBJECT_DESCRIPTOR)
                    {
                        // A lambda's box stored in an `Object` local is stored as it is (derived from kotlinc output,
                        // probe `s15u40e4a`: `val o: Any = it` is `aload_0; astore_1`).
                        Ok(push_lambda_box(code, value))
                    } else if matches!(value, Expr::Call { function, .. } if matches!(function.return_type, Type::Param { .. }))
                        && code
                            .types
                            .get(id)
                            .and_then(|ty| descriptor(ty).ok())
                            .as_deref()
                            == Some(OBJECT_DESCRIPTOR)
                    {
                        // A generic call's erased result stored in an `Object` local gets no cast to its inferred type
                        // (derived from kotlinc output, probe `a.kt` of row 15u49aabbaaab: `val first: Any? =
                        // xs.filterIsInstance<String>().firstOrNull { .. }` is `aload 5; goto; aconst_null; astore_1`).
                        let pushed = expression(code, facades, value)
                            .and_then(|pushed| cast_erased_array_call(code, value, pushed));
                        if pushed.is_ok()
                            && let Some(last) = code
                                .insns()
                                .iter()
                                .rposition(|insn| !matches!(insn, Insn::Label(_)))
                            && matches!(&code.insns()[last], Insn::Type(op::CHECKCAST, _))
                            && descriptor(&value.ty())
                                .is_ok_and(|own| own.starts_with('L') && own != OBJECT_DESCRIPTOR)
                        {
                            code.insns.remove(last);
                        }
                        pushed
                    } else {
                        code.not_null_store = code
                            .types
                            .get(id)
                            .and_then(|ty| descriptor(ty).ok())
                            .map(|d| (std::ptr::from_ref::<Expr<'_>>(value) as usize, d));
                        let lowered = expression(code, facades, value)
                            .and_then(|pushed| cast_erased_array_call(code, value, pushed));
                        code.not_null_store = None;
                        lowered
                    };
                    code.inline_value_sink = false;
                    code.inline_result_primitive = false;
                    code.local_initializer = false;
                    code.chain_inline_receiver = false;
                    code.return_value_at = 0;
                    code.keep_platform_wrapper = false;
                    code.check_platform_load = false;
                    code.stored_expansion = false;
                    code.local_elvis = false;
                    code.stored_unit_call = false;
                    code.store_value = false;
                    code.boxed_store = false;
                    code.raw_generic_argument = None;
                    code.object_store_call = None;
                    code.initializer_expansion = false;
                    pushed?
                }
            };
            code.marker_local = None;
            if is_unbound_class(value) || is_empty_type_parameter_array(value) {
                code.line(value.line());
            } else if matches!(value, Expr::Call { function, .. } if function.flags.inline)
                && code.source_reset_at != Some(code.line_count())
                && descriptor(&value.ty()).is_ok_and(|d| d.len() == 1)
                // A `Unit` inline call's line is marked before its `Unit` push, not at the store (`library`).
                && !is_unit(&value.ty())
            {
                // `visitVariable` marks the initializer's line after its value, before the store (kotlinc's
                // `initializer.markLineNumber`), which an inline expansion of the value has reset.
                code.line_mark_again(value.line());
            }
            // A reordered argument's temporary of a non-null type checks a platform value (`named =
            // Duration.between(..)`), as kotlinc's temporary holds it with its not-null cast.
            // A JDK member's enhanced non-null result (`Optional.of`) stored in a local is checked as well, under
            // its text (derived from kotlinc output, `optsam15s4i6`); an ordinary platform value is not.
            let enhanced_value = matches!(
                value.ty(),
                Type::Class { nullable: false, ref meta, .. } if meta.is_enhanced()
            );
            // A Java call stored in a declared non-null reference local is checked too (`val s: IntStream =
            // IntStream.of(1)`, `val s: String = String.valueOf(1)`; derived from kotlinc output, row 15u30b1).
            let java_call = !is_java_to_string(value)
                && matches!(value, Expr::Call { function, .. }
                    if matches!(function.origin, Origin::Java) && function.name != "toString");
            let declared_reference = code
                .types
                .get(id)
                .and_then(|ty| descriptor(ty).ok())
                .is_some_and(|d| d.starts_with('L') || d.starts_with('['));
            if (enhanced_value
                || generic_member
                || java_call
                || inline_platform
                || code
                    .names
                    .get(id)
                    .is_some_and(|name| name.starts_with("<tmp>")))
                && declared_reference
                && (inline_platform
                    || matches!(
                        code.types.get(id),
                        Some(Type::Class {
                            nullable: false,
                            ..
                        })
                    ))
                && (pushed.starts_with('L') || pushed.starts_with('['))
                && let Some(text) = platform_text(value)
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
            if let Some(saved) = inline_check_slots {
                code.free_temporaries(saved);
            }
            if is_java_to_string(value) && pushed.starts_with('L') {
                code.op(op::DUP);
                code.insn(Insn::Ldc(Constant::String("toString(...)".to_owned())));
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNullExpressionValue".to_owned(),
                    "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                    false,
                ));
            }
            if is_control_flow(value) {
                code.line(value.line());
            }
            // A platform `Int!` value stored in a local of a primitive type is checked and unboxed first, as
            // kotlinc does (`val x: Int = ai(n)` is `dup; ldc; checkNotNullExpressionValue; checkcast Number;
            // intValue; istore`; derived from kotlinc output, row 15r35aq9).
            // An inferred local of a platform type (`val v = ai(n)`) keeps the wrapper: its type is `Flexible`.
            if let Some(declared) = code.types.get(id).cloned()
                && !matches!(declared, Type::Flexible(..))
                && let Ok(wanted) = descriptor(&declared)
                && !wanted.starts_with('L')
                && pushed == crate::lambda::boxed(&wanted)
                && matches!(value.ty(), Type::Flexible(..))
                && !boxed_platform_elvis(value)
            {
                pushed = unbox_platform_operand(code, pushed, value, &wanted, true)?;
            }
            // A generic member's erased `Object` of a primitive type, stored in a local of that type
            // (`val x = pair.second` of a `Pair<String, Int>`), is unboxed first: kotlinc reads it as
            // `checkcast Number; intValue; istore`.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
            if let Some(declared) = code.types.get(id).cloned()
                && let Ok(wanted) = descriptor(&declared)
                && !boxed_platform_elvis(value)
            {
                pushed = unbox_erased_part(code, value, pushed, &wanted)?;
            }
            // A non-null `kotlin.Result` stored in a local of another type is boxed by its `box-impl` (`val a: Any? = r` is
            // `aload_0; box-impl; astore_1`; derived from kotlinc output, row 15u39c3). A local of type `Result` is not boxed.
            if is_non_null_result(&value.ty())
                && code
                    .types
                    .get(id)
                    .is_some_and(|declared| !is_non_null_result(declared))
            {
                pushed = box_for(code, &pushed, &value.ty());
            }
            // A local of a supertype of the value's class is checked to that type, and has it.
            // An inline `apply` on a primitive receiver leaves the receiver's box on the stack (the expansion loads the
            // box stored in its `$this$apply` slot), so a reference local takes it as it is, with no second box
            // (derived from kotlinc output, probe `e1` of row 15u22c6c: `val r: Any = 7.apply { }` is `aload_1; astore_0`).
            if matches!(value, Expr::Call { function, .. } if function.flags.inline && function.name == "apply")
                && matches!(pushed.as_str(), "I" | "C")
                && code
                    .types
                    .get(id)
                    .and_then(|ty| descriptor(ty).ok())
                    .is_some_and(|d| d.starts_with('L'))
            {
                pushed = crate::lambda::boxed(&pushed);
            }
            let descriptor = match code.types.get(id).cloned() {
                _ if reflect_value => pushed,
                // A value class of the module stored in a local of another reference type is boxed by its `box-impl`
                // (`val a: Any = s` of a `String`-based `Sku`; derived from kotlinc output, probe grid, row 15u40f).
                Some(declared)
                    if descriptor(&declared)
                        .is_ok_and(|wanted| value_boxed_as(&value.ty(), &wanted)) =>
                {
                    box_checked(code, &pushed, &value.ty());
                    descriptor(&declared)?
                }
                // A primitive stored in a local of a reference type (`val n: Int? = 5`, `val a: Any = 3`,
                // `val n: Number = 3.7`) is boxed, and the local has the declared type. `remove_boxed_locals`
                // takes the box away where every use unboxes it, as kotlinc's boxing optimization does.
                // Derived from kotlinc output (`val n: Int? = 5` stores `istore`, `val a: Any = 3` boxes).
                Some(declared)
                    if (matches!(
                        pushed.as_str(),
                        "I" | "Z" | "C" | "J" | "D" | "F" | "B" | "S"
                    ) || is_boxed_value_operand(value))
                        && descriptor(&declared)?.starts_with('L') =>
                {
                    // A value class of the module is boxed by its `box-impl` (`val boxed: Any = cents`).
                    // An inline `with` on a primitive is boxed before the expansion's trailing `nop` (derived from kotlinc
                    // output, probe `e2` of row 15u22c6c: `iadd; Integer.valueOf; nop; astore_0`), so the `nop` is taken off,
                    // the box is written, and the `nop` is put back.
                    // An inline `with` on a primitive is boxed before the expansion's trailing `nop` (derived from kotlinc
                    // output, probe `e2` of row 15u22c6c: `iadd; Integer.valueOf; nop; astore_0`): the `nop` is split off,
                    // the box is written, and the `nop` follows it again.
                    let nop_at = code
                        .insns()
                        .iter()
                        .rposition(|insn| !matches!(insn, Insn::Label(_)))
                        .filter(|&at| {
                            matches!(&code.insns()[at], Insn::Op(op) if *op == op::NOP || *op == OPTIONAL_NOP)
                        })
                        .filter(|_| matches!(value, Expr::Call { function, .. } if function.flags.inline && function.name == "with"));
                    // The label just before the `nop` is the value's line, which kotlinc marks after the box; the scope
                    // ends before it (derived from kotlinc output, probe `e2`: LVT `$this$with` ends at the box).
                    let tail = nop_at.map(|at| {
                        let start = if at > 0 && matches!(code.insns()[at - 1], Insn::Label(_)) {
                            at - 1
                        } else {
                            at
                        };
                        code.insns.split_off(start)
                    });
                    let boxed = box_checked(code, &pushed, &value.ty());
                    // The box is cast to a declared supertype of its wrapper (`val n: Number = 6` is `bipush 6;
                    // Integer.valueOf; checkcast Number; astore_1`; `Comparable<Char>` of a `Char` is `checkcast
                    // Comparable`), as a class value is. A declared `Any`/`Object` or the wrapper itself gets no cast.
                    // Derived from kotlinc output (probe `e` of row 15u35a5aaaa).
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
                    checkcast_parameter(code, value, &boxed, &declared)?;
                    if let Some(tail) = tail {
                        code.insns.extend(tail);
                    }
                    descriptor(&declared)?
                }
                Some(declared)
                    if pushed.starts_with('L') && descriptor(&declared)?.starts_with('L') =>
                {
                    // The erased value of an inline call is cast on the line that follows the
                    // expansion, even when it repeats the last line, as kotlinc's last line is unknown
                    // after inlining (derived from kotlinc output: `val best = routes.minOf { it }`).
                    let wanted = descriptor(&declared)?;
                    if pushed != wanted
                        && matches!(value, Expr::Call { function, .. } if function.flags.inline)
                        && code.line_reset_at == Some(code.line_count())
                        && value.line() != 0
                    {
                        let mapped = code.map_line(value.line());
                        code.line_mark(mapped);
                        code.line_after_expansion = false;
                    }
                    checkcast_parameter(code, value, &pushed, &declared)?;
                    wanted
                }
                // A property of a type parameter read as a primitive array (`val a = box.value` of `Box<IntArray>`) is
                // erased to `Object` and is cast to the array before the store (derived from kotlinc output, probe `i16`:
                // `getValue; checkcast [I; astore`).
                Some(declared)
                    if pushed == OBJECT_DESCRIPTOR
                        && descriptor(&declared)?.starts_with('[')
                        && is_erased_property(value) =>
                {
                    let wanted = descriptor(&declared)?;
                    checkcast_array_parameter(code, value, &pushed, &wanted)?;
                    wanted
                }
                _ => cast_nested_inline_result(code, value, pushed),
            };
            // The declaration's line is marked again at the store, which a value on other lines
            // (`val r =\n f()`, `val r = a\n.b()`) has left.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
            // The initializer's line, marked just before it after an inline call, stays at the
            // same offset (kotlinc writes both entries).
            // After an expansion that reset kotlinc's last line (`val k = c.code`), the declaration's
            // line is written again at the store, as kotlinc's `markLineNumber` does.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
            // A `Unit` inline call's line is marked before its `Unit` push, and not again at the store (`library`).
            let unit_expansion = matches!(value, Expr::Call { function, .. } if function.flags.inline)
                && is_unit(&value.ty());
            if *declaration_line != 0
                && !unit_expansion
                && code.char_code_reset_at == Some(code.line_count())
            {
                let mapped = code.map_line(*declaration_line);
                code.line_mark(mapped);
            } else if *declaration_line != 0 && !unit_expansion {
                code.line_keeping(*declaration_line);
            }
            // The zero value was stored with the local's type before the initializer, so the initializer's own
            // type must match it (a boxed or widened initializer is not lowered yet, row 15r44c2).
            if let Some((_, zero)) = &defaulted
                && *zero != descriptor
            {
                return Err(format!(
                    "line {declaration_line}: a `var` written in an inlined lambda with an initializer of another type is not lowered yet (row 15r44c2)"
                ));
            }
            name_inline_local(code, *id);
            // In an inlined lambda the local of a reordered call takes the slot after its
            // temporaries, and is listed as a reserved one is.
            let reserved = match (reserved, value) {
                (None, Expr::Block { .. }) => Some(code.temporary(&descriptor)),
                (reserved, _) => reserved,
            };
            match (defaulted, reserved) {
                (Some((slot, zero)), _) => {
                    code.store(&descriptor, slot);
                    // The one store of a zero-initialized `var` is the initializer's, so its live range starts after it.
                    if zero_store_once(&zero, value) {
                        let start = code.here();
                        if let Some(node) = code
                            .open
                            .iter_mut()
                            .rev()
                            .find(|node| node.index == i32::from(slot))
                        {
                            node.start = start;
                        }
                    }
                }
                (None, Some(slot)) => {
                    code.store(&descriptor, slot);
                    // A platform value checked at its store is known non-null (`return r` after `val r = with(..)` has no check).
                    if checked_copy || inline_platform {
                        code.checked_platform_slots.insert(i32::from(slot));
                    }
                    let start = code.here();
                    code.declare_at(*id, &descriptor, slot, start);
                    // The initializer's temporaries (the array a `vararg` builds, `arrayOf(...)`) are
                    // freed at the store: the next local takes their slot. Derived from kotlinc output
                    // (`val arr = arrayOf("x", "y"); val ia = IntArray(3)`: `ia` is slot 1, the array's
                    // temporary slot 1 is free after `astore_0`, sweep `s33`).
                    // A `Unit` inline call's local is its object's slot (`val r = run { Unit }`), one slot wide.
                    let kept = if descriptor == "V"
                        && matches!(value, Expr::Call { function, .. } if function.flags.inline)
                    {
                        1
                    } else {
                        width(&descriptor)
                    };
                    code.free_temporaries(slot + kept);
                }
                (None, None) => {
                    // A lambda's value in an inlined body: the local takes the slot after the lambda's marker, which
                    // kotlinc keeps reserved (derived from kotlinc output, `guard`: `$i$a` slot 2, `r$iv` slot 3).
                    let lambda_value = !code.frames.is_empty()
                        && matches!(code.types.get(id), Some(Type::Param { .. }))
                        && matches!(value, Expr::Call { function, dispatch: Some(dispatch), .. }
                            if function.name == "invoke" && matches!(dispatch.as_ref(), Expr::GetLocal { .. }));
                    // A lambda with no captured local takes the marker's slot: kotlinc frees the marker before the
                    // store (derived from kotlinc output, probes `p1`/`p3`/`p6`: `measure("sum") { 5 }` stores
                    // `result` in the marker's slot 3; with `v` captured (`guard { v + 1 }`), slot 3 is past the marker).
                    let captures_local = matches!(value, Expr::Call { dispatch: Some(dispatch), .. }
                        if matches!(dispatch.as_ref(), Expr::GetLocal { id, .. }
                            if code.params.get(id).is_some_and(|(_, lambda)| !lambda.captures.is_empty())));
                    let slot = if lambda_value && captures_local {
                        code.lambda_value_local(&descriptor)
                    } else {
                        code.skip_holes()
                    };
                    code.store(&descriptor, slot);
                    if checked_copy {
                        code.checked_platform_slots.insert(i32::from(slot));
                    }
                    let start = code.here();
                    if lambda_value {
                        code.declare_at(*id, &descriptor, slot, start);
                    } else {
                        code.declare(*id, &descriptor, start, false);
                    }
                    if array_call {
                        code.hole_local(slot);
                        code.free_temporaries(array_start);
                    }
                }
            }
            Ok(())
        }
        Statement::While {
            loop_key,
            condition,
            body,
            line,
        } => {
            let lines_before = code.line_count();
            let head = code.line(*line);
            let end = code.new_label();
            code.set_loop(*loop_key, head, end);
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhileLoop
            // A constant `true` condition has no test: kotlinc's `markLineNumber` leaves a `nop` at the
            // head (the line entry), and the `iconst_1; ifeq` of the test is removed by its
            // `ConstantConditionEliminationMethodTransformer` (derived from kotlinc output, fixture
            // `whiletrue15u14b8`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/ConstantConditionEliminationMethodTransformer.kt
            if matches!(
                condition,
                Expr::Const {
                    value: kt_front::fir::Constant::Boolean(true),
                    ..
                }
            ) {
                // The `nop` comes with the head's line entry: a loop on the line of the statement before
                // it has none (sweep `w28`, all on line 1). It is also not written when the body's first
                // statement is on the head's line: that statement's line entry takes the head's offset,
                // and the head's own entry is dropped (`while (true) { n++; if (n > 3) break }` on one
                // line, derived from kotlinc output: probes `c2`, `c3`, `c6`, `d29`, `d05`, `d40`).
                if code.line_count() != lines_before && body_first_line(body) != Some(*line) {
                    code.insn(Insn::Op(op::NOP));
                }
            } else {
                code.in_loop_condition = matches!(condition, Expr::Call { .. });
                let jumped = jump(code, facades, condition, end, false);
                code.in_loop_condition = false;
                jumped?;
            }
            if let Some(tail) = tail_if(body) {
                while_tail_if(code, facades, tail, head)?;
            } else {
                // A body that is one increment on its own line is a statement, marked with its line (`while (k > 0)`
                // then `k--`, derived from kotlinc output: `down` in fixture `whileinc15u14a1` has `line 5: 6`).
                if matches!(body, Expr::IncDec { .. }) {
                    code.line(body.line());
                }
                // A `while` body is `Unit`: its discarded call that returns a wrapper is popped without `intValue` (fixture
                // `discard15u35d2eb`, `while (it.hasNext()) it.next()`).
                code.discard_wrapper_branch = true;
                branch(code, facades, body)?;
                code.insn(Insn::Jump(op::GOTO, head));
            }
            code.mark(end);
            Ok(())
        }
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitDoWhileLoop
        // The body starts at the head, which the condition jumps back to when it holds. `continue`
        // goes to the condition, `break` past the loop. A body local that the condition reads ends with
        // the loop, the others end where the condition starts (see `close_scope_split`).
        Statement::DoWhile {
            loop_key,
            body,
            condition,
            line,
        } => {
            // The loop starts on its `do` line, written when it differs from the last line or an
            // inline call reset it (`s03`: `println(i)` is inline, so `do` on line 1 is written again).
            let head = code.here();
            code.line_mark(*line);
            let cont = code.new_label();
            let end = code.new_label();
            code.set_loop(*loop_key, cont, end);
            let scope = match body {
                Expr::Block { statements, .. } => {
                    let scope = code.open_scope();
                    block_statements(code, facades, statements)?;
                    Some(scope)
                }
                // A body that is one expression (`do i++ while (..)`) is a statement: its value is
                // not used, as in a block.
                other => {
                    self::statement(code, facades, &Statement::Expr(other.clone()))?;
                    None
                }
            };
            code.mark(cont);
            // The condition's line is written when it differs from the last line, as kotlinc's
            // `markLineNumber` does: `jump` writes it, and an entry that repeats the last line is dropped
            // (derived from kotlinc output: `do i++ while (i < 3)` on one line, sweep `s03`).
            // A local condition (`} while (flag)`) has no line of its own in `jump`: its mark is written here.
            if let Expr::GetLocal { line, .. } = condition
                && *line != 0
            {
                code.line_mark(*line);
            }
            let before = code.lines.len();
            let last = code.lines.last().map(|&(_, line)| line);
            let reset = code.line_reset_at == Some(code.line_count());
            let condition_start = code.insns.len();
            code.in_loop_condition = matches!(condition, Expr::Call { .. });
            let jumped = jump(code, facades, condition, head, true);
            code.in_loop_condition = false;
            jumped?;
            if code.lines.len() == before + 1
                && !reset
                && last.is_some_and(|last| last == code.lines[before].1)
            {
                code.lines.pop();
            }
            // The body's locals that the condition reads end with the loop; the others end where the
            // condition starts (kotlinc's `endUnreferencedDoWhileLocals`, derived from kotlinc output:
            // `val a = i + 1` in a body whose condition is `i < n` ends before the condition).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:endUnreferencedDoWhileLocals
            let read: Vec<i32> = code.insns[condition_start..]
                .iter()
                .filter_map(|insn| match insn {
                    Insn::Var(_, slot) => Some(*slot),
                    _ => None,
                })
                .collect();
            code.mark(end);
            if let Some(scope) = scope {
                code.close_scope_split(scope, cont, end, &read);
            }
            Ok(())
        }
        Statement::For {
            loop_key,
            variable,
            destructured,
            discard,
            iterable,
            iterator,
            body,
            line,
            ..
        } => {
            // `for ((i, v) in (a..b).withIndex())` over an `Int` progression: the progression's loop with the index.
            if let Expr::Call {
                function,
                extension: Some(receiver),
                ..
            } = iterable
                && function.name == "withIndex"
                && let Some(progression) = progression(code, facades, receiver).ok().flatten()
                && with_index_progression_shape(
                    iterable,
                    &progression,
                    destructured,
                    *discard,
                    facades,
                )
            {
                return with_index_progression_loop(
                    code,
                    facades,
                    *loop_key,
                    &progression,
                    destructured,
                    body,
                    *line,
                );
            }
            let Some(progression) = progression(code, facades, iterable)? else {
                return element_loop(
                    code,
                    facades,
                    *loop_key,
                    *variable,
                    iterable,
                    iterator,
                    destructured,
                    *discard,
                    body,
                    *line,
                );
            };
            if *discard {
                return Err(
                    "a for loop over a progression that destructures only `_` is not lowered yet (row 15u11d2)"
                        .to_owned(),
                );
            }
            if !destructured.is_empty() {
                return Err(
                    "destructuring a progression in a for loop is not lowered yet (row 15u11b)"
                        .to_owned(),
                );
            }
            progression_loop(
                code,
                facades,
                *loop_key,
                *variable,
                &progression,
                body,
                *line,
            )
        }
        Statement::Destructuring {
            temporary,
            value,
            components,
        } => {
            // A destructured lambda parameter (line 0) has no line entry of its own.
            // After an inline expansion reset kotlinc's last line, the value (a local read) marks its line again
            // (`visitGetValue`), even when it repeats the last one (`val (a, b) = q` after `println`, `s05`).
            if value.line() != 0 {
                if code.line_reset_at == Some(code.line_count()) {
                    code.line_again(value.line());
                } else {
                    code.line(value.line());
                }
            }
            // A value that is a local is read in place; any other is stored in a temporary first.
            let mut first_component: Option<u16> = None;
            match value {
                Expr::GetLocal { id, ty, .. }
                    if *id != STACKED
                        && code.slots.contains_key(id)
                        && !code.shared_locals.contains(id)
                        && code.slots.get(id).map(|(_, held)| held.as_str())
                            == Some(descriptor(ty)?.as_str()) =>
                {
                    let slot = code.slot_of(*id)?;
                    code.slots.insert(*temporary, slot);
                }
                _ => {
                    // The temporary is declared before its value is computed, so the value's own
                    // locals (an `if`'s branches) come after it; once the value is computed, its line
                    // and the declaration's are marked again (`line 75` at the store after an `else`
                    // branch on line 80; derived from kotlinc output, `DefaultCookieStorage.store`).
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
                    let slot = code.temporary("Ljava/lang/Object;");
                    // An inline initializer (`d.length.let { Parts(d, it) }`) leaves the slot after the
                    // temporary to the first component: the inlined lambda's locals come after it, and
                    // the component is stored there. Derived from kotlinc output (probes
                    // `destrdata15u41k2a`, `destrprobe15u41k2a`: `it` is one slot above rmt's, as a local
                    // initialized by an inline call is; `Holder.viaLet`, `Holder.viaRun`).
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
                    // Not for a receiver that is an inline call (`d.let { }.also { }`) or a `vararg` (`split(..).let`):
                    // kotlinc's slots there are the ones rmt already gives (derived from kotlinc output).
                    // A receiver makes temporaries when it is an inline call or has a `vararg`.
                    let makes_temporaries = |receiver: &Expr| match receiver {
                        Expr::Call { function, args, .. } => {
                            function.flags.inline
                                || args.iter().any(|a| matches!(a, Argument::Vararg(..)))
                        }
                        _ => false,
                    };
                    first_component = match (value, components.first()) {
                        (
                            Expr::Call {
                                function,
                                dispatch,
                                extension,
                                args,
                                ..
                            },
                            Some((_, call)),
                        ) if function.flags.inline
                            // `with(d) { }` (a plain parameter, no extension receiver) gets no slot: its receiver is `$this$with`.
                            && extension.is_some()
                            && !dispatch.as_deref().is_some_and(makes_temporaries)
                            && !extension.as_deref().is_some_and(makes_temporaries)
                            && !args.iter().any(|a| matches!(a, Argument::Vararg(..))) =>
                        {
                            Some(code.temporary(&descriptor(&call.ty())?))
                        }
                        _ => None,
                    };
                    code.destructuring_inline_call =
                        matches!(value, Expr::Call { function, .. } if function.flags.inline);
                    let pushed = expression(code, facades, value);
                    code.destructuring_inline_call = false;
                    let mut value_descriptor = pushed?;
                    if !value_descriptor.starts_with(['L', '[']) {
                        return Err("destructuring a primitive is not lowered yet".to_owned());
                    }
                    // The erased result of a generic call (`List<Triple<..>>.get(1)`) is cast to the value's class
                    // before its components are read: kotlinc writes `invokeinterface get; checkcast kotlin/Triple;
                    // astore_1`, rmt wrote no cast and failed verification (probe `p3`, derived from kotlinc output).
                    if value_descriptor == OBJECT_DESCRIPTOR
                        && let Ok(wanted) = self::descriptor(&value.ty())
                        && wanted.starts_with('L')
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
                        value_descriptor = wanted;
                    }
                    let descriptor = value_descriptor;
                    // The declaration's line is marked again at the temporary's store, as a
                    // local's is (`val (a, b) = m?.destructured ?: throw ..`, a value that ends on
                    // another line).
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
                    // After an inline expansion (`text.split('.').let { .. }`) the line is written again even when
                    // it is the last one's (`line 4: 96`, the store of the temporary; derived from kotlinc output,
                    // `tests/sweep/e14.kt` `Money$Companion.parse`, row 15u41k2).
                    if value.line() != 0 {
                        code.line_mark_again(value.line());
                    }
                    code.store(&descriptor, slot);
                    code.slots.insert(*temporary, (slot, descriptor));
                }
            }
            // The components of a destructured lambda parameter have no line entries: kotlinc
            // generates their variables (`IR_DESTRUCTURED_PARAMETER_VARIABLE`) in a scope without
            // line numbers, where the inliner skips the lines of an inlined `component1()` too.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
            let lines_before = (value.line() == 0).then_some(code.lines.len());
            // The parameter's class is the lambda's own: a nested one (`Map.Entry`) has its
            // `InnerClasses` entry, though only the inlined `component1()` reads it (derived from
            // kotlinc output).
            if value.line() == 0
                && let Ok(parameter) = descriptor(&value.ty())
                && let Some(internal) = parameter
                    .strip_prefix('L')
                    .and_then(|d| d.strip_suffix(';'))
                && internal.contains('$')
            {
                facades.note_source_reference(&code.owner, internal);
            }
            let entry = code.slot_of(*temporary)?;
            // A destructured parameter that is a platform entry (`entries` of a Java map, `platform_entries_receiver`):
            // kotlinc checks the entry once, then each component as the inline `getKey`/`getValue` is checked, and keeps
            // a primitive value boxed. Derived from kotlinc output, probe `target/probe-15u19aaaaa/p1` (`associate { (k, v) -> }`
            // over a `LinkedHashMap`): `aload; checkNotNull; aload; getKey; dup; ldc "component1(...)";
            // checkNotNullExpressionValue; checkcast String; astore`, and `getValue` the same with `checkcast Integer`.
            let platform_entry = value.line() == 0
                && matches!(value, Expr::GetLocal { id, .. } if code.platform_entry_locals.contains(id))
                && descriptor(&value.ty())? == "Ljava/util/Map$Entry;";
            if platform_entry {
                code.load("Ljava/util/Map$Entry;", entry.0);
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNull".to_owned(),
                    "(Ljava/lang/Object;)V".to_owned(),
                    false,
                ));
            }
            for (index, (id, call)) in components.iter().enumerate() {
                let reserved = if index == 0 {
                    first_component.take()
                } else {
                    None
                };
                // The wrapper of a primitive `getValue` component, kept as the local's type (`mark_platform_component`).
                let mut stored_wrapper: Option<String> = None;
                if platform_entry
                    && let Expr::Call { function, .. } = call
                    && matches!(function.name.as_str(), "component1" | "component2")
                {
                    let method = if function.name == "component1" {
                        "getKey"
                    } else {
                        "getValue"
                    };
                    code.load("Ljava/util/Map$Entry;", entry.0);
                    code.insn(Insn::Method(
                        op::INVOKEINTERFACE,
                        "java/util/Map$Entry".to_owned(),
                        method.to_owned(),
                        "()Ljava/lang/Object;".to_owned(),
                        true,
                    ));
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
                    let saved = std::mem::replace(&mut code.platform_entry_values, true);
                    let cast = platform_entry_wrapper(code, method, call);
                    code.platform_entry_values = saved;
                    let cast = cast?;
                    match &cast {
                        Some(wrapper) => code.insn(Insn::Type(
                            op::CHECKCAST,
                            wrapper[1..wrapper.len() - 1].to_owned(),
                        )),
                        None => element_cast(code, &descriptor(&call.ty())?)?,
                    }
                    stored_wrapper = cast;
                } else if !map_entry_component(code, entry.clone(), call)? {
                    // A component that is an inline call (`List.component1()`) is a variable's initializer for kotlinc's
                    // line marks, as a local's is.
                    code.initializer_expansion =
                        matches!(call, Expr::Call { function, .. } if function.flags.inline);
                    let pushed = expression(code, facades, call);
                    code.initializer_expansion = false;
                    let pushed = pushed?;
                    // A generic component (`K` of a `Map.Entry`) is cast to its type, as it is stored.
                    checkcast_parameter(code, call, &pushed, &call.ty())?;
                }
                let descriptor = stored_wrapper
                    .clone()
                    .map_or_else(|| descriptor(&call.ty()), Ok)?;
                let slot = reserved.unwrap_or_else(|| code.next_slot());
                code.store(&descriptor, slot);
                let start = code.here();
                // A reserved slot was counted by `temporary` already, so it is declared in place.
                match reserved {
                    Some(slot) => code.declare_at(*id, &descriptor, slot, start),
                    None => {
                        code.declare(*id, &descriptor, start, false);
                    }
                }
                mark_platform_component(code, *id, stored_wrapper.is_some());
            }
            if let Some(before) = lines_before {
                code.lines.truncate(before);
            }
            Ok(())
        }
        _ => Err("this statement is not lowered yet".to_owned()),
    }
}
