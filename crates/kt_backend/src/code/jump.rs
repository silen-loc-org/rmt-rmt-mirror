use super::*;

/// Whether an `if` or `when` of this type leaves a primitive value in its branches (`Int`, `Boolean`, ...). Its branches
/// are coerced to that type, so a call's wrapper is unboxed; a `Unit` or reference type pops the wrapper as it is
/// (derived from kotlinc output, probes `b1`, `b5` of row 15u35d2eb: `if (c) it.next() else it.next()` of `Int` is
/// `intValue; pop` in each branch).
pub(super) fn primitive_result(ty: &Type) -> bool {
    matches!(
        descriptor(ty).as_deref(),
        Ok("I" | "J" | "D" | "F" | "Z" | "C" | "B" | "S")
    )
}

/// The arity `N` of a standard function type `FunctionN` (`(Double, Double) -> Double` is `2`).
pub(super) fn function_type_arity(ty: &Type) -> Option<i32> {
    if !crate::lambda::is_function_type(ty) {
        return None;
    }
    let Type::Class { id, .. } = ty else {
        return None;
    };
    id.relative.strip_prefix("Function")?.parse::<i32>().ok()
}

pub(super) fn class_internal_name(ty: &Type) -> Result<String, String> {
    // A primitive type is tested as its wrapper: `x is Int` is `instanceof java/lang/Integer` (derived
    // from kotlinc output: `when (x) { is Int -> .. }` over an `Any` in fixture isprim15u9).
    let descriptor = descriptor(ty)?;
    // An array is tested by its descriptor, as `instanceof [I` for an `IntArray` and `instanceof [Ljava/lang/Object;`
    // for an `Array<*>` (derived from kotlinc output, row 15u36n: `when (x: Any) { is IntArray -> .. }`, fixture `isarr15u36n`).
    if descriptor.starts_with('[') {
        return Ok(descriptor);
    }
    // A value class is tested by its own class, its boxed form: `x is Label` is `instanceof Label`, not the
    // `instanceof String` of its underlying value (derived from kotlinc 2.4.21 output, probe `t1`).
    if let Type::Class { id, .. } = ty
        && value_class_underlying(id).is_some()
    {
        return Ok(jvm_name(&id.internal_name()));
    }
    let descriptor = crate::lambda::boxed(&descriptor);
    descriptor
        .strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .map(str::to_owned)
        .ok_or_else(|| "a type check of a non-class type is not lowered yet".to_owned())
}

pub(super) fn instance_check<'r, 'a>(
    condition: &'r Expr<'a>,
    temporary: LocalId,
) -> Result<InstanceCheck<'r, 'a>, String> {
    match condition {
        Expr::TypeOp {
            operator,
            operand,
            target,
            ..
        } if matches!(&**operand, Expr::GetLocal { id, .. } if *id == temporary) => {
            let negated = match operator {
                kt_front::fir::TypeOperator::Is => false,
                kt_front::fir::TypeOperator::NotIs => true,
                _ => return Err("a when condition other than `is` is not lowered yet".to_owned()),
            };
            if let Type::Param { .. } = target {
                return Ok(InstanceCheck::Param(target.clone(), negated));
            }
            Ok(InstanceCheck::Type(class_internal_name(target)?, negated))
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if matches!(&**left, Expr::GetLocal { id, .. } if *id == temporary)
            && matches!(
                operator,
                kt_front::fir::EqualityOperator::Equals
                    | kt_front::fir::EqualityOperator::NotEquals
            ) =>
        {
            let negated = *operator == kt_front::fir::EqualityOperator::NotEquals;
            Ok(InstanceCheck::Equals(right, negated))
        }
        _ => Err(
            "a when condition other than a constant, a type check or an object is not lowered yet"
                .to_owned(),
        ),
    }
}

/// `if (condition) then else otherwise` as a value: each branch leaves its value on the stack, and
/// the `then` branch jumps to the end unless it does not complete (a `Nothing` branch).
/// A value returned for a declared class that is a supertype of the `if`'s own class (`String` for a
/// `CharSequence` return): the `if` takes the declared class as its result, so each branch is cast
/// to it before the merge, as kotlinc casts them (derived from kotlinc output: `if (c) s else f(s)`
/// returned as `CharSequence` has `checkcast CharSequence` at the end of both branches).
pub fn expression_returning<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
    wanted: &str,
) -> Result<String, String> {
    // A lambda's box of a value class over a primitive returned as an `Object` is returned as it is, not unboxed and
    // boxed again (derived from kotlinc output, probe `s15u40e4a`: `(Qty) -> Any = { it }` is `aload_0; areturn`).
    if wanted == OBJECT_DESCRIPTOR
        && matches!(expr, Expr::GetLocal { .. })
        && lambda_box_local(code, expr).is_some()
    {
        return Ok(push_lambda_box(code, expr));
    }
    // A primitive `if` returned or stored as a box (`fun f(): Double? = if (c) a.toDouble() else b.toDouble()`): each branch
    // is boxed before its `goto`, as kotlinc does (derived from kotlinc output, sweep `d14` `median` and probe `boxif15u40o2a`:
    // `Double.valueOf; goto`). An `Object` return keeps the old lowering.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
    if let Expr::If {
        condition,
        then,
        otherwise: Some(otherwise),
        ty,
        ..
    } = expr
        && !is_unit(ty)
        && wanted.starts_with('L')
        && let Ok(own) = descriptor(ty)
        && (own.starts_with('L')
            || (!own.starts_with('[')
                && own != "V"
                // A non-null result boxed only for the JVM (`override fun pick(a: Long, b: Long): Long` of a
                // generic `T`, a lambda's `Qty`) is boxed once after the join (derived from kotlinc output, sweeps
                // `z09` `Chooser.pick`, `d32` `boolMapper`, `s15u40e4` `main$lambda$6`).
                && !code.returns_non_null
                && !code.lambda_returns_non_null))
        && (wanted != OBJECT_DESCRIPTOR || !own.starts_with('L'))
        && (own != wanted
            || matches!(
                then.as_ref(),
                Expr::TypeOp {
                    operator: kt_front::fir::TypeOperator::SmartCast,
                    ..
                }
            )
            || matches!(
                otherwise.as_ref(),
                Expr::TypeOp {
                    operator: kt_front::fir::TypeOperator::SmartCast,
                    ..
                }
            ))
    {
        return if_value(code, facades, condition, then, otherwise, wanted, ty);
    }
    // An elvis returned, or initializing a local, as a supertype of its own class casts each branch (kotlinc's
    // `ifnull; checkcast; goto; pop; ldc; checkcast`; derived from kotlinc output, `nest` and `callRight` of fixture
    // `elviscs15u41e4b`). An elvis passed as an argument keeps its one cast after the join, as before.
    if let Expr::Elvis {
        left, right, ty, ..
    } = expr
        && wanted.starts_with('L')
        && wanted != OBJECT_DESCRIPTOR
        && let Ok(own) = descriptor(ty)
        && own.starts_with('L')
        && own != wanted
        && !elvis_has_safe_left(expr)
    {
        return elvis_value(code, facades, left, right, wanted, &own, None);
    }
    // An elvis of a safe call returned as a supertype of its own class: the safe access casts each branch on its own path,
    // as kotlinc does (row 15u41e5). Only the plain access takes the flag; any other lowering leaves the cast to the caller.
    if let Expr::Elvis {
        left, right, ty, ..
    } = expr
        && wanted.starts_with('L')
        && wanted != OBJECT_DESCRIPTOR
        && let Expr::Call { safe: true, .. } = left.as_ref()
        && let Ok(own) = descriptor(ty)
        && own.starts_with('L')
        && own != wanted
        && !elvis_boxes_left(left, right, ty)
    {
        code.safe_elvis_cast = Some(wanted.to_owned());
        let lowered = expression(code, facades, expr);
        code.safe_elvis_cast = None;
        return lowered;
    }
    // An elvis of a nullable primitive box (`it.score ?: -1` of `Int?`) returned as a reference supertype (a `Comparable`
    // selector result) keeps each branch a reference: the box is cast on its path, the right value is boxed and cast
    // after its computation (derived from kotlinc output, fixture cmpsel15u43c: `dup; ifnull; checkcast Comparable;
    // goto; pop; iconst_m1; Integer.valueOf; checkcast Comparable`).
    if let Expr::Elvis {
        left, right, ty, ..
    } = expr
        && wanted.starts_with('L')
        && wanted != OBJECT_DESCRIPTOR
        && let Ok(own) = descriptor(ty)
        && !own.starts_with('L')
        && own != "V"
        && descriptor(&left.ty()).is_ok_and(|d| d == crate::lambda::boxed(&own))
        && wanted != crate::lambda::boxed(&own)
        && !elvis_has_safe_left(expr)
    {
        return elvis_boxed_value(code, facades, left, right, wanted, &own);
    }
    // A smart cast of a source class value to a subtype of the wanted supertype (`if (n is A) return n` in a function
    // of `N`) is read as its own value, with no `checkcast` back to the supertype. Derived from kotlinc output (probe
    // smartret15u41i5e: `pickOne` is `aload_0; areturn`, `pickLocal` is `astore_1; aload_1; areturn` for `val x: N = n`).
    // A smart cast of a smart cast (the elvis of a smart-cast left, see the checker's elvis fold) keeps both casts.
    if let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = expr
        && !matches!(
            operand.as_ref(),
            Expr::TypeOp {
                operator: kt_front::fir::TypeOperator::SmartCast,
                ..
            }
        )
        && wanted.starts_with('L')
        && wanted != OBJECT_DESCRIPTOR
        && let Type::Class { id, .. } = operand.ty()
        && (format!("L{};", id.internal_name()) == wanted
            || source_has_supertype(facades, &id, &wanted[1..wanted.len() - 1]))
    {
        let own = format!("L{};", id.internal_name());
        let pushed = expression(code, facades, operand)?;
        if pushed != wanted && pushed != own {
            code.insn(Insn::Type(
                op::CHECKCAST,
                wanted[1..wanted.len() - 1].to_owned(),
            ));
            return Ok(wanted.to_owned());
        }
        return Ok(pushed);
    }
    // A smart cast of a nullable box to its non-null primitive, returned as the box (`val x: Int? = if (c) 1 else 2;
    // return x`, the initializer's type makes `x` an `Int`): the value is read as the box, with no unbox and box
    // pair. Derived from kotlinc output (probe `pr2`, `lB`: `aload_1; areturn`).
    if let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = expr
        && wanted.starts_with('L')
        && descriptor(&operand.ty()).is_ok_and(|d| d == wanted)
    {
        return expression(code, facades, operand);
    }
    // An erased primitive read returned as a reference (`fun f(items: ArrayList<Int>, i: Int): Any = items[i]`) is cast
    // to its wrapper here, not unboxed and boxed by the caller.
    if wanted.starts_with('L') && erased_value_read(expr) && descriptor(&expr.ty()).is_ok() {
        let pushed = expression(code, facades, expr)?;
        return Ok(erased_read_as_wrapper(code, expr, &pushed, wanted).unwrap_or(pushed));
    }
    expression(code, facades, expr)
}

/// A read whose erased result is a type parameter, as a platform value (`items[i]` of `ArrayList<Int>` is a call of
/// `get` returning `Flexible(E, E?)`), or a call or property typed by a type parameter.
pub(super) fn erased_value_read(expr: &Expr<'_>) -> bool {
    is_erased_call(expr)
        || is_erased_property(expr)
        || matches!(expr, Expr::Call { function, .. }
            if matches!(&function.return_type, Type::Flexible(lower, _) if matches!(lower.as_ref(), Type::Param { .. })))
}

/// An erased primitive read (`items[i]` of `ArrayList<Int>`: `checkcast Number; intValue`) of a reference `wanted`
/// result is cast to its wrapper instead (`checkcast Integer`), with no unbox and box pair. Returns the wrapper's
/// descriptor when the read was rewritten. Derived from kotlinc output (probe `15u42a6b3baab`:
/// `fun f(items: ArrayList<Int>, i: Int): Any = items[i]` is `checkcast Integer; areturn`).
pub(super) fn erased_read_as_wrapper(
    code: &mut Code<'_>,
    expr: &Expr<'_>,
    pushed: &str,
    wanted: &str,
) -> Option<String> {
    if !erased_value_read(expr) {
        return None;
    }
    let (wrapper, method) = match pushed {
        "I" => ("java/lang/Integer", "intValue"),
        "J" => ("java/lang/Long", "longValue"),
        "F" => ("java/lang/Float", "floatValue"),
        "D" => ("java/lang/Double", "doubleValue"),
        _ => return None,
    };
    // An `Object` result takes no cast; the wrapper's own result (`fun get(i: Int): Int` of `AbstractMutableList<Int>`,
    // descriptor `(I)Ljava/lang/Integer;`) takes `checkcast` to it. Other results keep the unbox and box pair.
    let cast = match wanted {
        OBJECT_DESCRIPTOR => false,
        _ if wanted == format!("L{wrapper};") => true,
        _ => return None,
    };
    let length = code.insns.len();
    if length < 2
        || !matches!(&code.insns[length - 2], Insn::Type(op::CHECKCAST, class) if class == "java/lang/Number")
        || !matches!(&code.insns[length - 1], Insn::Method(op::INVOKEVIRTUAL, owner, name, _, _) if owner == "java/lang/Number" && name == method)
    {
        return None;
    }
    // The value is already checked under its text (`dup; ldc "get(...)"; checkNotNullExpressionValue`) before the
    // read; the return does not check it again.
    let checked = length >= 5
        && matches!(&code.insns[length - 5], Insn::Op(op::DUP))
        && matches!(&code.insns[length - 3], Insn::Method(op::INVOKESTATIC, owner, name, _, _)
            if owner == "kotlin/jvm/internal/Intrinsics" && name == "checkNotNullExpressionValue");
    code.insns.pop();
    code.insns.pop();
    if checked {
        code.checked_before_cast = true;
    }
    if cast {
        code.insn(Insn::Type(op::CHECKCAST, wrapper.to_owned()));
    }
    Some(wanted.to_owned())
}

/// Whether an elvis, or an elvis nested in it, has a safe call or a safe property read on a left side. Those keep the
/// generic lowering, which the cast-per-branch lowering does not cover.
pub(super) fn elvis_has_safe_left(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Elvis { left, right, .. } => {
            matches!(
                left.as_ref(),
                Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
            ) || elvis_has_safe_left(left)
                || elvis_has_safe_left(right)
        }
        _ => false,
    }
}

/// `left ?: right` as a value of the supertype `wanted`: the non-null left value is cast on its path, the right value
/// after its computation, and the join has no cast. Nested elvises on the right are lowered the same way. Derived from
/// kotlinc output (fixture `elviscs15u41e4b`): `dup; ifnull; checkcast; goto; pop; <right>; checkcast`.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
pub(super) fn elvis_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    right: &Expr<'a>,
    wanted: &str,
    own: &str,
    outer_end: Option<usize>,
) -> Result<String, String> {
    // `(a ?: b) ?: right` is tested as `a ?: (b ?: right)`: the first test is on `a` (derived from kotlinc output,
    // `nest` of fixture `elviscs15u41e4b`).
    if let Expr::Elvis {
        left: first,
        right: second,
        ty,
        line,
    } = left
        && descriptor(ty).is_ok_and(|d| d == own)
    {
        let inner = Expr::Elvis {
            left: second.clone(),
            right: Box::new(right.clone()),
            ty: ty.clone(),
            line: *line,
        };
        return elvis_value(code, facades, first, &inner, wanted, own, outer_end);
    }
    if matches!(
        left,
        Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
    ) {
        return Err(format!(
            "line {}: an elvis of this left side as a {wanted} value is not lowered yet",
            left.line()
        ));
    }
    let start = expr_start_line(left);
    if start != 0 {
        code.line(start);
    }
    // An elvis whose left side holds an inline call keeps a temporary for the left value while the call is lowered
    // (derived from kotlinc output with `-Xno-optimize`, row 15u49aabbaa, probe `b10`: `val first: Any = values
    // .firstOrNull { .. } ?: "x"` after a `map` statement; the elvis temporary is slot 2, the call's receiver 3 and
    // marker 4, and `TemporaryVariablesElimination` folds the temporary into `dup; ifnonnull`). The slot is freed
    // after, so `remove_unused_local_variables` compacts it when nothing else uses it.
    let elvis_slots = has_inline_lambda_call(facades, left).then(|| {
        let saved = code.save_slots();
        code.temporary(OBJECT_DESCRIPTOR);
        saved
    });
    let inside_condition = std::mem::replace(&mut code.inside_condition, true);
    let lowered = expression(code, facades, left);
    code.inside_condition = inside_condition;
    if let Some(saved) = elvis_slots {
        code.free_temporaries(saved);
    }
    let left_descriptor = lowered?;
    if left_descriptor != own {
        return Err(format!(
            "line {}: an elvis whose left side is erased is not lowered yet",
            left.line()
        ));
    }
    if start != 0 {
        code.line(start);
    }
    let null = code.new_label();
    let end = outer_end.unwrap_or_else(|| code.new_label());
    code.op(op::DUP);
    code.insn(Insn::Jump(op::IFNULL, null));
    if left_descriptor != wanted {
        code.insn(Insn::Type(
            op::CHECKCAST,
            wanted[1..wanted.len() - 1].to_owned(),
        ));
    }
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(null);
    code.op(op::POP);
    if right.line() != 0 {
        code.line(right.line());
    }
    match right {
        // A nested elvis on the right joins at this elvis's end, and casts its own branches.
        Expr::Elvis {
            left: inner_left,
            right: inner_right,
            ty,
            ..
        } if descriptor(ty).is_ok_and(|d| d == own) => {
            elvis_value(
                code,
                facades,
                inner_left,
                inner_right,
                wanted,
                own,
                Some(end),
            )?;
        }
        _ => {
            let right_descriptor = elvis_right_expression(code, facades, right)?;
            if right_descriptor != wanted && !is_nothing(&right.ty()) {
                if !right_descriptor.starts_with('L') {
                    return Err(format!(
                        "line {}: an elvis's right side is not a reference",
                        right.line()
                    ));
                }
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    wanted[1..wanted.len() - 1].to_owned(),
                ));
            }
        }
    }
    if outer_end.is_none() {
        code.mark(end);
    }
    Ok(wanted.to_owned())
}

/// `left ?: right` of a nullable primitive box `left` (`Integer`) as a reference supertype `wanted`: the non-null box is
/// cast on its path, the right primitive is boxed and cast after its computation, and the join has no cast. Derived from
/// kotlinc output (fixture cmpsel15u43c, `compareBy { it.score ?: -1 }`, which kotlinc lowers as `dup; ifnull; checkcast;
/// goto; pop; iconst_m1; valueOf; checkcast`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
pub(super) fn elvis_boxed_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    right: &Expr<'a>,
    wanted: &str,
    own: &str,
) -> Result<String, String> {
    let start = expr_start_line(left);
    if start != 0 {
        code.line(start);
    }
    let inside_condition = std::mem::replace(&mut code.inside_condition, true);
    let lowered = expression(code, facades, left);
    code.inside_condition = inside_condition;
    let mut left_descriptor = lowered?;
    // An erased left side (`dist[it]` of a `Map<String, Int>`, read as `Object`) is cast to its box first.
    if left_descriptor == OBJECT_DESCRIPTOR {
        code.insn(Insn::Type(
            op::CHECKCAST,
            crate::lambda::boxed(own)[1..]
                .trim_end_matches(';')
                .to_owned(),
        ));
        left_descriptor = crate::lambda::boxed(own);
    }
    if left_descriptor != crate::lambda::boxed(own) {
        return Err(format!(
            "line {}: an elvis whose left side is erased is not lowered yet",
            left.line()
        ));
    }
    if start != 0 {
        code.line(start);
    }
    let null = code.new_label();
    let end = code.new_label();
    code.op(op::DUP);
    code.insn(Insn::Jump(op::IFNULL, null));
    crate::lambda::checkcast_result(code, &left_descriptor, wanted)?;
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(null);
    code.op(op::POP);
    if right.line() != 0 {
        code.line(right.line());
    }
    let right_descriptor = elvis_right_expression(code, facades, right)?;
    if !is_nothing(&right.ty()) {
        crate::lambda::checkcast_result(code, &right_descriptor, wanted)?;
    }
    code.mark(end);
    Ok(wanted.to_owned())
}

pub(super) fn if_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    condition: &Expr<'a>,
    then: &Expr<'a>,
    otherwise: &Expr<'a>,
    result: &str,
    if_ty: &Type,
) -> Result<String, String> {
    // The sink flag belongs to this `if` only (`join_sink_non_null`).
    let sink_non_null = std::mem::take(&mut code.join_sink_non_null);
    let else_label = code.new_label();
    jump(code, facades, condition, else_label, false)?;
    if !matches!(then, Expr::Block { .. }) {
        code.line(then.line());
    }
    code.branch_block = matches!(then, Expr::Block { .. });
    let reset_before = code.line_reset_at;
    let mut split = lateinit_split(code);
    // A smart-cast branch to a subtype of the `if`'s type is read with no cast back (see `expression_returning`).
    let pushed = if matches!(
        then,
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            ..
        }
    ) {
        expression_returning(code, facades, then, result)
    } else {
        expression(code, facades, then)
    };
    lateinit_then_done(code, &mut split, then);
    code.branch_block = false;
    // A `Nothing` branch leaves no value: an inlined `error(..)` ends with its `athrow`, and its
    // expansion's descriptor (`java.lang.Void`) is not a value of the `if`'s type.
    let pushed = nothing_branch_end(code, then, pushed?);
    // An erased read of a type parameter as the primitive `if` (`if (w.v > 1) w.v else 0` of `W<Int>`) is unboxed
    // in its branch, as kotlinc reads it (derived from kotlinc output, row 15u37l2ma).
    let pushed = unbox_erased_checked(code, then, pushed, result, false)?;
    let pushed = box_branch(code, pushed, result, &then.ty(), if_ty);
    check_branch(&pushed, result)?;
    check_platform_branch(code, facades, then, &pushed, result, sink_non_null);
    cast_generic_branch(code, facades, then, &pushed, result);
    let end = code.new_label();
    // An inline expansion that ends the `then` branch leaves kotlinc's last line unknown
    // (`lastLineNumber = -1`), so the `else` marks its line again even when it is the same line
    // (`if (..) payload.array().inputStream() else stream`, `elseline15s7`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
    // A `Nothing` branch (`error(..)` inlined to `athrow`) leaves kotlinc's last line known: its `else` on the
    // same line is not marked again (derived from kotlinc output, fixture `nothingif15u39f`: `val v = if (c)
    // error(..) else n` has one line entry for the statement).
    let then_reset = !is_nothing(&then.ty())
        && code.line_reset_at != reset_before
        && code.line_reset_at == Some(code.line_count());
    if !is_nothing(&then.ty()) {
        // The line an inline call's expansion left for its value is not marked at the branch's
        // `goto`: kotlinc's `when` marks no line after a branch, so its next mark is the `else`'s
        // (derived from kotlinc output: `if (c) split(..).map(..) else listOf()`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
        // A source inline call without lambdas writes its line again after its expansion too.
        if (std::mem::take(&mut code.line_after_expansion) || is_source_expansion(facades, then))
            && let Some(last) = code.last_line()
        {
            code.drop_line_at_end(last);
        }
        code.insn(Insn::Jump(op::GOTO, end));
    }
    code.mark(else_label);
    if !matches!(otherwise, Expr::Block { .. }) {
        if then_reset {
            let mapped = code.map_line(otherwise.line());
            code.line_forced(mapped);
        } else {
            code.line(otherwise.line());
        }
    }
    // An `else if` is a branch of the same `when` in FIR (the raw FIR builder flattens the chain),
    // so its own branches are cast (derived from kotlinc output: `if (a) "x$v" else if (b) "y$v"
    // else "z$v"` returned as a `CharSequence` casts all three).
    if let Expr::If {
        condition,
        then,
        otherwise: Some(nested),
        ty,
        ..
    } = otherwise
        && !is_unit(ty)
    {
        if_value(code, facades, condition, then, nested, result, if_ty)?;
        lateinit_join(code, split, is_nothing(&nested.ty()));
        code.mark(end);
        return Ok(result.to_owned());
    }
    code.branch_block = matches!(otherwise, Expr::Block { .. });
    let pushed = if matches!(
        otherwise,
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            ..
        }
    ) {
        expression_returning(code, facades, otherwise, result)
    } else {
        expression(code, facades, otherwise)
    };
    lateinit_join(code, split, is_nothing(&otherwise.ty()));
    code.branch_block = false;
    let pushed = nothing_branch_end(code, otherwise, pushed?);
    let pushed = unbox_erased_checked(code, otherwise, pushed, result, false)?;
    let pushed = box_branch(code, pushed, result, &otherwise.ty(), if_ty);
    check_branch(&pushed, result)?;
    check_platform_branch(code, facades, otherwise, &pushed, result, sink_non_null);
    cast_generic_branch(code, facades, otherwise, &pushed, result);
    // The line a source expansion writes again after itself is kotlinc's next mark, after the join:
    // it stays when the `else` is dead code (a folded constant condition).
    let again = match code.last_line() {
        Some(last) if is_source_expansion(facades, otherwise) => {
            let before = code.line_count();
            code.drop_line_at_end(last);
            (code.line_count() != before).then_some(last)
        }
        _ => None,
    };
    code.mark(end);
    if let Some(line) = again {
        code.line_forced(line);
    }
    Ok(result.to_owned())
}

/// Whether a value is a call of a source inline function without inlined lambdas, whose expansion
/// writes the call's line again at its end (`inline::expand`).
pub(super) fn is_source_expansion(facades: &Module<'_>, value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call { function, .. }
    if facades.inline(function).is_some()
        && !is_array_of_intrinsic(function)
        && !function.params.iter().any(|parameter| {
            crate::lambda::is_function_type(&parameter.ty) && !parameter.noinline
        }))
}

/// A platform branch of an `if` or `when` value (`sb.append("a")`, `StringBuilder!`) that is cast to a declared
/// supertype is checked under its call's text before the cast: `dup; ldc "append(...)";
/// checkNotNullExpressionValue; checkcast Serializable` (derived from kotlinc output, probe 15u35d2ebab1 `r1`:
/// `val v: java.io.Serializable = if (c) sb.append("a") else x.toLong()`). The `Object` join keeps no check.
pub(super) fn check_platform_branch(
    code: &mut Code<'_>,
    facades: &Module<'_>,
    branch: &Expr<'_>,
    pushed: &str,
    wanted: &str,
    non_null_sink: bool,
) {
    if non_null_sink
        && wanted.starts_with('L')
        && wanted != OBJECT_DESCRIPTOR
        && pushed.starts_with('L')
        && pushed != wanted
        && matches!(branch.ty(), Type::Flexible(..))
        && let Some(text) = platform_text_in(facades, branch)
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
}

/// A branch of an `if` value whose stack type differs from the `if`'s non-`Object` result class
/// (a generic call returning `Object`, or a subclass like `Matched`/`NotMatched` for `RoutingResult`)
/// is cast to the `if`'s class at the end of the branch, as kotlinc casts it.
///
/// In a method with a reified marker, the value of an inline call with reified type parameters
/// keeps its cast to the result class too: kotlinc's redundant-cast elimination does not run there
/// (derived from kotlinc output: `if (caseSensitive) StringBiDiMappings.enum<T>() else ..` of
/// `Header.enum` casts each branch to `BiDiMapping`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantCheckCastElimination.kt:transform
pub(super) fn cast_generic_branch(
    code: &mut Code<'_>,
    facades: &Module<'_>,
    branch: &Expr<'_>,
    pushed: &str,
    result: &str,
) {
    let tail = match branch {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => branch,
        },
        other => other,
    };
    if !is_nothing(&branch.ty())
        && !matches!(
            tail,
            Expr::Const {
                value: kt_front::fir::Constant::Null,
                ..
            }
        )
        && pushed.starts_with('L')
        && result.starts_with('L')
        && result != OBJECT_DESCRIPTOR
    {
        let reified = pushed == result
            && code.reified_marker
            && matches!(tail, Expr::Call { function, .. }
                if function.flags.inline
                    && function.type_params.iter().any(|param| facades.is_reified(*param)));
        if pushed == result && !reified {
            return;
        }
        // The kept cast has no line: kotlinc writes the line after an expansion at its next mark only
        // (`markLineNumberAfterInlineIfNeeded`), the `else`'s.
        if reified && let Some(last) = code.last_line() {
            code.drop_line_at_end(last);
        }
        code.insn(Insn::Type(
            op::CHECKCAST,
            result[1..result.len() - 1].to_owned(),
        ));
    }
}

/// A primitive branch of an `if` value of a reference type (`if (c) null else s.length` of `Int?`)
/// is boxed, as kotlinc coerces each branch to the `if`'s type; a value class by its `box-impl`
/// (`if (c) null else Duration.parse(s)`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
pub(super) fn box_branch(
    code: &mut Code<'_>,
    pushed: String,
    result: &str,
    ty: &Type,
    if_ty: &Type,
) -> String {
    // A non-null `kotlin.Result` branch of an `if` of another type (`Any`, `Result?`) is boxed by its `box-impl`, as
    // kotlinc coerces it to the `if`'s type (`if (c) r else 1` of `Any` is `box-impl` in the `then` branch; derived
    // from kotlinc output, row 15u39c2 and row 15u39c3).
    if is_non_null_result(ty) && !is_non_null_result(if_ty) && pushed == OBJECT_DESCRIPTOR {
        return box_for(code, &pushed, ty);
    }
    // A value class branch of an `if` of another reference type (`if (c) s else "x"` of `Any`, `Sku` over `String`) is
    // boxed by its `box-impl` in the branch (derived from kotlinc output, probe grid, row 15u40f).
    if value_boxed_as(ty, result)
        && matches!(ty, Type::Class { id, .. } if value_class_underlying(id).as_deref() == Some(pushed.as_str()))
    {
        return box_checked(code, &pushed, ty);
    }
    if !pushed.starts_with(['L', '[']) && pushed != "V" && result.starts_with('L') {
        box_for(code, &pushed, ty)
    } else {
        pushed
    }
}

/// The end of a `Nothing` call that is a branch of an `if` value (`if (c) stop() else 3`, `if (true) stop() else 3`):
/// the call's value is dropped and kotlinc's `KotlinNothingValueException` ends the branch, with no `goto` to the join
/// (`nothing_call_end`). Derived from kotlinc output, probes `x1` (`q5`, `r1`, `r4`, `r5`) and `x2` (`r6`) of row
/// 15h246b3a1: `invokestatic stop; pop; new KotlinNothingValueException; dup; invokespecial; athrow` in the branch.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
pub(super) fn nothing_branch_end(code: &mut Code<'_>, branch: &Expr<'_>, pushed: String) -> String {
    if is_nothing(&branch.ty()) {
        // A block branch ends with its last statement's call (`if (c) { stop() } else 3`): the block's code is the
        // call's, kotlinc writes the same bytes as for the bare call (probe `b3`).
        let tail = match branch {
            Expr::Block { statements, .. } => match statements.last() {
                Some(Statement::Expr(last)) => last,
                _ => branch,
            },
            other => other,
        };
        nothing_call_end(code, tail, &pushed);
    }
    nothing_branch_pushes_nothing(branch, pushed)
}

/// The value a branch of an `if` leaves: none for a `Nothing` branch, whatever its expansion's descriptor
/// (`error(..)` inlined to `athrow` gives `java.lang.Void`). The join then takes the other branch's type
/// (derived from kotlinc output, fixture `nothingif15u39f`: `if (n > 20) error(..) else n` is an `int`, with no `goto`
/// after the `athrow`).
pub(super) fn nothing_branch_pushes_nothing(branch: &Expr<'_>, pushed: String) -> String {
    if is_nothing(&branch.ty()) {
        "V".to_owned()
    } else {
        pushed
    }
}

/// The branches of an `if` or a `when` value have the same type, or both are references.
pub(super) fn check_branch(pushed: &str, result: &str) -> Result<(), String> {
    if pushed == "V" || pushed == result || (pushed.starts_with('L') && result.starts_with('L')) {
        Ok(())
    } else {
        Err("the branches of an if have different types".to_owned())
    }
}

/// A branch that writes no code of its own: the `Unit` object, or a block whose only statement is the `Unit` object
/// (`{ Unit }`). Derived from kotlinc output, probe `u1`: `if (c) { Unit } else { Unit }` as a value is
/// `ifeq 4; 4: getstatic kotlin/Unit.INSTANCE; astore_1`, the same as the plain form.
pub(super) fn is_unit_value_branch(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Block { statements, .. } => {
            matches!(statements.as_slice(), [Statement::Expr(tail)] if is_unit_object(tail))
        }
        _ => is_unit_object(expr),
    }
}

/// An `if` of type `Unit` lowered by `unit_if_branches`: its branches are written as statements, and a value
/// branch that is a block (`{ println(1) }`, `{ Unit }`) is written as its statements (probes `x2`, `x3`).
pub(super) fn is_unit_if_shape(ty: &Type, then: &Expr<'_>, otherwise: &Expr<'_>) -> bool {
    is_unit(ty)
        // A branch that jumps (`continue`, `break`, `return`) is lowered by its `if`'s own path.
        && !is_nothing(&then.ty())
        && !is_nothing(&otherwise.ty())
}

/// The branches of a `Unit` `if` written as statements, with the join's `Unit` line (derived from kotlinc output,
/// probes `a1`, `a2`, `r19a`): the condition jumps to the `else`, the `then` branch ends with a `goto` unless it
/// returns, and the join's entry for the `if`'s line is written before the join label, so the `goto` to it stays.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
pub(crate) fn unit_if_parts<'b, 'a>(
    expr: &'b Expr<'a>,
) -> Option<(&'b Expr<'a>, &'b Expr<'a>, &'b Expr<'a>, u32)> {
    match expr {
        Expr::If {
            condition,
            then,
            otherwise: Some(otherwise),
            ty,
            line,
        } if is_unit_if_shape(ty, then, otherwise) => Some((condition, then, otherwise, *line)),
        _ => None,
    }
}

pub(crate) fn unit_if_branches<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    condition: &Expr<'a>,
    then: &Expr<'a>,
    otherwise: &Expr<'a>,
    line: u32,
    join_line: bool,
) -> Result<(), String> {
    let else_label = code.new_label();
    jump(code, facades, condition, else_label, false)?;
    branch_line(code, then, None);
    let mut split = lateinit_split(code);
    branch(code, facades, then)?;
    lateinit_then_done(code, &mut split, then);
    let end = code.new_label();
    if !ends_with_return(then) {
        code.insn(Insn::Jump(op::GOTO, end));
    }
    code.mark(else_label);
    branch_line(code, otherwise, Some(then_inline_call(then)));
    branch(code, facades, otherwise)?;
    lateinit_join(code, split, is_nothing(&otherwise.ty()));
    // Two `Unit` branches write no code, so kotlinc has no entry at the join (`val w = if (c) Unit else Unit`).
    if join_line && !(is_unit_value_branch(then) && is_unit_value_branch(otherwise)) {
        code.line_again(line);
    }
    code.mark(end);
    Ok(())
}

/// `if (condition) then else otherwise` as a statement. The condition jumps to the `else` (or the
/// end) on its negation; the `then` branch ends with a `goto` unless it returns.
/// The local an `if` without `else` switches on: its condition is a `||` chain of `local == constant` leaves, as
/// `switch_variable` takes a `when` branch (`Kotlin: SwitchGenerator.generate`).
pub(super) fn if_switch_variable(
    code: &Code<'_>,
    condition: &Expr<'_>,
    then: &Expr<'_>,
    line: u32,
) -> Option<(LocalId, u16)> {
    switch_variable(
        code,
        &[kt_front::fir::WhenBranch {
            conditions: vec![condition.clone()],
            body: then.clone(),
            line,
        }],
    )
}

pub(super) fn if_statement<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    condition: &Expr<'a>,
    then: &Expr<'a>,
    otherwise: Option<&Expr<'a>>,
    line: u32,
    // Whether the `if`'s value is discarded: it is a `Unit` `if`, or a statement without `else`. An `Int`-typed `if` keeps its
    // branches' unboxing.
    discards_value: bool,
) -> Result<(), String> {
    // An `if` without `else` whose condition is `local == constant` `||` chains on one `Int` or `Char` local, with two
    // or more constants, is a `when` with one branch: kotlinc switches on the local (`Kotlin: SwitchGenerator.generate`,
    // derived from kotlinc output, probe s15u41jda: `if (ch == 'z' || ch == 'q') continue` is a `lookupswitch`).
    // With an `else`, the `else` is the `when`'s default branch (no conditions), as kotlinc's `when` lowering makes it.
    // An `else if` chain is one `when` too: kotlinc merges the whole chain into one switch, each `else if` a branch
    // (derived from kotlinc output, probe s15u41jdab `param` with an else-if). A chain that is not all `local == constant`
    // on one local is not switched on and keeps the compare chain below.
    {
        let mut branches = vec![kt_front::fir::WhenBranch {
            conditions: vec![condition.clone()],
            body: then.clone(),
            line,
        }];
        let mut rest = otherwise;
        while let Some(Expr::If {
            condition,
            then,
            otherwise,
            line,
            ..
        }) = rest
        {
            branches.push(kt_front::fir::WhenBranch {
                conditions: vec![(**condition).clone()],
                body: (**then).clone(),
                line: *line,
            });
            rest = otherwise.as_deref();
        }
        if let Some(rest) = rest {
            branches.push(kt_front::fir::WhenBranch {
                conditions: Vec::new(),
                body: rest.clone(),
                line: rest.line(),
            });
        }
        if let Some((variable, slot)) = switch_variable(code, &branches) {
            let split = lateinit_split(code);
            int_when(code, facades, variable, slot, &branches, None, None)?;
            lateinit_join(code, split, otherwise.is_some_and(|o| is_nothing(&o.ty())));
            return Ok(());
        }
        // The same over a non-null `String` local (`if (s == "aa" || s == "bb") ... else if (s == "cc") ...`): kotlinc
        // switches on the hash code and compares with `equals` (`Kotlin: SwitchGenerator.generate`, derived from
        // kotlinc output, fixture `strchain15u41jdabaa`).
        if let Some((variable, slot, cases)) = string_switch_variable(code, &branches) {
            let split = lateinit_split(code);
            string_when(
                code,
                facades,
                variable,
                (slot, false),
                &branches,
                &cases,
                None,
            )?;
            lateinit_join(code, split, otherwise.is_some_and(|o| is_nothing(&o.ty())));
            return Ok(());
        }
    }
    let else_label = code.new_label();
    jump(code, facades, condition, else_label, false)?;
    branch_line(code, then, None);
    let mut split = lateinit_split(code);
    code.if_branch = otherwise.is_some() && matches!(then, Expr::Block { .. });
    // A bare safe inline call as the `then` of an `if` with `else`: the `goto` that follows it makes its null path
    // `pop; goto`, with no `nop` (`quiet_tail`). Derived from kotlinc output, probe `p1` of row 15u41jabb (fixture `pullsink15u41jabba`).
    // A block `then` whose last statement is that safe inline call is quiet too (derived from kotlinc output, probe `p1` of
    // row 15u41jabbaa: `{ l.removeFirstOrNull()?.let { } } else n++` has no `nop` on the null path).
    code.branch_quiet = otherwise.is_some()
        && match then {
            Expr::Block { statements, .. } => matches!(
                statements.last(),
                Some(Statement::Expr(Expr::Call { safe: true, function, .. })) if function.flags.inline
            ),
            other => {
                matches!(other, Expr::Call { safe: true, function, .. } if function.flags.inline)
            }
        };
    // A postfix increment branch of an `if` with `else` keeps its old value (`iload; pop`) when the two branches' types differ
    // (derived from kotlinc output, probes `p1`, `p2` of row 15u41jabbaa: `if (c) n++ else m++` has no `pop`).
    code.kept_branch_value =
        otherwise.is_some_and(|o| increment_branch(then) && if_branch_types_differ(then, o));
    code.discard_wrapper_branch = discards_value;
    // A discarded `if` with `else` whose branches are inline calls of a lambda ending in an increment (`run { x++ }`): lowered
    // as a discarded `when` branch is (`when_inline_increment`), and the then-branch's call is on the compare's line
    // (`when_then_increment`). Derived from kotlinc output, probe `ifrun15r44c5` (row 15r44c5).
    if let Some(otherwise) = otherwise
        && (inline_lambda_prefix_element(then) || inline_lambda_prefix_element(otherwise))
    {
        return Err(format!(
            "line {}: a prefix element increment as the result of an inlined lambda in an `if` with `else` is not lowered yet (row 15u36a3a)",
            then.line()
        ));
    }
    code.when_inline_increment = inline_lambda_increment(then);
    code.when_then_increment = inline_lambda_increment(then);
    branch(code, facades, then)?;
    code.when_then_increment = false;
    code.if_branch = false;
    lateinit_then_done(code, &mut split, then);
    match otherwise {
        Some(otherwise) => {
            let end = code.new_label();
            if !ends_with_return(then) {
                code.insn(Insn::Jump(op::GOTO, end));
            }
            code.mark(else_label);
            branch_line(code, otherwise, Some(then_inline_call(then)));
            code.if_branch = matches!(otherwise, Expr::Block { .. });
            code.kept_branch_value =
                increment_branch(otherwise) && if_branch_types_differ(then, otherwise);
            code.discard_wrapper_branch = discards_value;
            code.when_inline_increment = inline_lambda_increment(otherwise);
            branch(code, facades, otherwise)?;
            code.if_branch = false;
            lateinit_join(code, split, is_nothing(&otherwise.ty()));
            code.mark(end);
        }
        None => {
            lateinit_join(code, split, false);
            code.mark(else_label);
        }
    }
    Ok(())
}

/// Whether a branch is a postfix increment, or a block whose last statement is one.
pub(super) fn increment_branch(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Block { statements, .. } => matches!(
            statements.last(),
            Some(Statement::Expr(
                Expr::IncDec { .. } | Expr::SafeIncDec { .. }
            ))
        ),
        other => matches!(other, Expr::IncDec { .. } | Expr::SafeIncDec { .. }),
    }
}

/// Whether the two branches of an `if` with `else` have different types: an increment branch keeps its old value only then
/// (derived from kotlinc output, probes `p1`, `p2` of row 15u41jabbaa).
pub(super) fn if_branch_types_differ(then: &Expr<'_>, otherwise: &Expr<'_>) -> bool {
    descriptor(&then.ty()).ok() != descriptor(&otherwise.ty()).ok()
}

/// Whether a branch of an `if` statement ends with an inline call: the marker kotlinc writes after the
/// expansion resets its last line, so the `else` branch that follows writes its line again.
pub(super) fn then_inline_call(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Block { statements, .. } => {
            matches!(statements.last(), Some(Statement::Expr(last)) if is_inline_call(last))
        }
        other => is_inline_call(other),
    }
}

/// The line entries kotlinc writes where a branch of an `if` statement starts (`then_inline` is `None`
/// for the `then` branch). A branch that is not a block gets its line unless the line before is the same.
/// An `else` branch whose first line is the line before (`if (y < 3) println("no") else println("yes")` on
/// one line) gets it again when the `then` branch ends with an inline call: the expansion's end resets
/// kotlinc's last line. A plain call as the `then` branch writes no second entry. Derived from kotlinc
/// output: probes `b3`, `e2`, `t1`, `t2`, `r1`, `r2`, `p1` and fixture `elseline15u14a6a2b`.
pub(super) fn branch_line(code: &mut Code<'_>, expr: &Expr<'_>, then_inline: Option<bool>) {
    let (first, block) = match expr {
        Expr::Block { statements, .. } => match statements.first() {
            Some(Statement::Expr(first)) => (first, true),
            _ => return,
        },
        other if is_unit_object(other) => return,
        other => (other, false),
    };
    let line = first.line();
    if code.last_line() == Some(line) {
        if then_inline == Some(true) {
            code.line_again(line);
        }
    } else if !block {
        code.line(line);
    }
}

/// Whether a comparison's operands are not primitives, so that it is the `compareTo` call of the
/// left operand (`Duration`'s `compareTo`, a `String`'s) rather than an `int` comparison.
pub(super) fn is_object_comparison(
    left: &Expr<'_>,
    compare_to: &Option<Rc<FunctionSymbol<'_>>>,
) -> bool {
    compare_to.is_some()
        && (is_value_class_type(&left.ty())
            || !matches!(
                descriptor(&left.ty()).as_deref(),
                Ok("I" | "Z" | "C" | "B" | "S" | "J" | "F" | "D")
            ))
}

/// Unboxes the wrapper on the stack to the primitive `wanted` (`Boolean` to `Z`).
pub(super) fn unbox_wrapper<'a>(code: &mut Code<'a>, wanted: &str) -> String {
    let (wrapper, method) = match wanted {
        "I" => ("java/lang/Integer", "intValue"),
        "Z" => ("java/lang/Boolean", "booleanValue"),
        "C" => ("java/lang/Character", "charValue"),
        "J" => ("java/lang/Long", "longValue"),
        "D" => ("java/lang/Double", "doubleValue"),
        // Each primitive has its wrapper's accessor (`Short.shortValue` for a `kotlin/Short?` smart cast, row
        // 15u12d; derived from kotlinc output, fixture `nullsmart15u12d`).
        "S" => ("java/lang/Short", "shortValue"),
        "B" => ("java/lang/Byte", "byteValue"),
        _ => ("java/lang/Float", "floatValue"),
    };
    code.insn(Insn::Type(op::CHECKCAST, wrapper.to_owned()));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        wrapper.to_owned(),
        method.to_owned(),
        format!("(){wanted}"),
        false,
    ));
    wanted.to_owned()
}

/// Whether `ty` is a nullable value class over a reference whose underlying `pushed` is on the stack: such a value is
/// the underlying `null`-or-value, not a box (see `box_checked`).
pub(crate) fn nullable_reference_value_class(ty: &Type, pushed: &str) -> bool {
    matches!(ty, Type::Class { id, nullable: true, .. }
        if value_class_underlying(id).as_deref() == Some(pushed) && pushed.starts_with('L'))
}

/// `box_for` of a value at a site that may be nullable: a nullable value class over a reference is `null` or the
/// underlying value, and only the value is boxed (`dup; ifnull; box-impl; goto; pop; aconst_null`; derived from kotlinc
/// output, probe grid, row 15u40f). Other values are boxed by `box_for`.
pub(crate) fn box_checked<'a>(code: &mut Code<'a>, pushed: &str, ty: &Type) -> String {
    if let Type::Class {
        id, nullable: true, ..
    } = ty
        && value_class_underlying(id).as_deref() == Some(pushed)
        && pushed.starts_with('L')
    {
        let class = id.internal_name();
        // A nullable cast from `Any` (`c as Sku?`) unboxed null-safely and boxed again right after: kotlinc keeps the
        // checked object (`checkcast Sku; takeAny`), so both the unbox and the box are taken away (derived from kotlinc
        // output, probe p2 of row 15u40f1, `argAnyNullable`). The pattern is `checkcast; dup; ifnull n; unbox-impl;
        // goto e; n: pop; aconst_null; e:`, as the cast emits it.
        let length = code.insns().len();
        if let Some(cut) = length
            .checked_sub(9)
            .filter(|&start| nullable_unbox_tail(&code.insns()[start..], &class))
        {
            code.insns.truncate(cut + 1);
            return format!("L{class};");
        }
        let null = code.new_label();
        let end = code.new_label();
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNULL, null));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            class.clone(),
            "box-impl".to_owned(),
            format!("({pushed})L{class};"),
            false,
        ));
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        code.op(op::POP);
        code.op(op::ACONST_NULL);
        code.mark(end);
        return format!("L{class};");
    }
    box_for(code, pushed, ty)
}

/// Whether the nine instructions `tail` are `checkcast class; dup; ifnull n; invokevirtual class.unbox-impl; goto e; n:
/// pop; aconst_null; e:`, the null-safe unbox of a nullable value class over a reference (see `box_checked`).
fn nullable_unbox_tail(tail: &[Insn], class: &str) -> bool {
    let [
        Insn::Type(op::CHECKCAST, cast),
        Insn::Op(op::DUP),
        Insn::Jump(op::IFNULL, null),
        Insn::Method(op::INVOKEVIRTUAL, owner, name, _, false),
        Insn::Jump(op::GOTO, end),
        Insn::Label(null_label),
        Insn::Op(op::POP),
        Insn::Op(op::ACONST_NULL),
        Insn::Label(end_label),
    ] = tail
    else {
        return false;
    };
    cast == class
        && owner == class
        && name == "unbox-impl"
        && null == null_label
        && end == end_label
}

/// Boxes a primitive pushed for a value of type `ty`: a value class is boxed by its `box-impl`, any
/// other type by its wrapper.
pub fn box_for<'a>(code: &mut Code<'a>, pushed: &str, ty: &Type) -> String {
    if let Type::Class { id, .. } = ty
        && value_class_underlying(id).as_deref() == Some(pushed)
    {
        let class = id.internal_name();
        // `checkcast Sku; unbox-impl` of a cast from `Any`, boxed again right after: kotlinc keeps the checked object and
        // never unboxes it (`val a: Any = c as Sku`, `takeAny(c as Sku)`, `return c as Sku` of `Any`; derived from
        // kotlinc output, probe p1 and p2 of row 15u40f1). The `unbox-impl` is taken away.
        let insns = code.insns();
        let length = insns.len();
        if length >= 2
            && matches!(&insns[length - 1], Insn::Method(op::INVOKEVIRTUAL, owner, name, _, false) if *owner == class && name == "unbox-impl")
            && matches!(&insns[length - 2], Insn::Type(op::CHECKCAST, target) if *target == class)
        {
            code.insns.remove(length - 1);
            return format!("L{class};");
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            class.clone(),
            "box-impl".to_owned(),
            format!("({pushed})L{class};"),
            false,
        ));
        return format!("L{class};");
    }
    crate::lambda::box_value(code, pushed)
}

/// A non-null value class (over a reference or a primitive) given where the descriptor `wanted` is expected, and
/// `wanted` is not its underlying value: kotlinc boxes it by its `box-impl` (`val a: Any = q`, `takeAny(s)`,
/// `q as Any`, `if (c) s else ..`). Derived from kotlinc output (probe grid, row 15u40f).
/// A nullable value class over a primitive is already its box (`Qty?` is `LQty;`), so it is passed as it is where a
/// reference type is expected (`v as Any?`, `return v` of `Any?`; derived from kotlinc output, probe grid).
pub(crate) fn is_boxed_nullable_primitive(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, nullable: true, .. }
        if value_class_underlying(id).is_some_and(|underlying| !underlying.starts_with('L')))
}

pub(crate) fn value_boxed_as(value: &Type, wanted: &str) -> bool {
    let Type::Class { id, nullable, .. } = value else {
        return false;
    };
    value_class_underlying(id).is_some_and(|underlying| {
        underlying != wanted
            // A nullable value class over a reference is its nullable underlying value (`Sku?` is `String`), which
            // is boxed by a null check; over a primitive it is already its box (`Qty?` is `LQty;`).
            && (!*nullable || underlying.starts_with('L'))
    }) && wanted.starts_with('L')
        && !is_array_value_class(value)
        && !is_non_null_result(value)
}

/// The `compareTo` call of a comparison of objects: the left operand is its receiver, and it yields
/// the `int` that the comparison tests against zero.
pub(super) fn compare_call<'a>(
    left: &Expr<'a>,
    right: &Expr<'a>,
    function: &Rc<FunctionSymbol<'a>>,
    line: u32,
) -> Expr<'a> {
    // A top-level `operator fun Cents.compareTo` takes the left operand as its extension receiver, not as a
    // dispatch receiver (the call is the facade's static method; derived from kotlinc output, probe p1).
    let top_level = matches!(function.owner, Owner::Package { .. });
    Expr::Call {
        function: Rc::clone(function),
        dispatch: (!top_level).then(|| Box::new(left.clone())),
        extension: top_level.then(|| Box::new(left.clone())),
        type_args: Vec::new(),
        args: vec![Argument::Value(right.clone())],
        safe: false,
        in_operator: false,
        ty: Type::int(),
        line,
        end_line: line,
        site: 0,
    }
}

/// A branch of an `if`: a block's statements, or one expression as a statement.
/// A comparison as a value: `1` when it holds and `0` when it does not, by the jumps of the
/// condition (a false comparison jumps to the `0`).
pub(super) fn condition_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<String, String> {
    use kt_front::fir::EqualityOperator as Eq;
    if let Some(holds) =
        constant_comparison(expr, facades).or_else(|| constant_instance(expr, facades))
    {
        code.push_int(i32::from(holds));
        return Ok("Z".to_owned());
    }
    if let Expr::Call {
        function,
        dispatch: Some(range),
        args,
        in_operator,
        ..
    } = expr
        && let Some((value, receiver, sized)) =
            indices_contains(function.name.as_ref(), range, args, *in_operator)
    {
        return indices_contains_value(code, facades, value, receiver, sized);
    }
    if let Expr::Call {
        function,
        dispatch: Some(range),
        args,
        in_operator,
        ..
    } = expr
        && int_range_contains(function.name.as_ref(), range, args, *in_operator).is_some()
    {
        let (value, low, high) =
            int_range_contains(function.name.as_ref(), range, args, *in_operator)
                .expect("checked by the guard");
        let exclusive = matches!(&**range, Expr::Call { function, .. } if matches!(function.name.as_ref(), "until" | "rangeUntil"));
        return int_range_value(code, facades, value, low, high, exclusive);
    }
    // A `double` or `float` `==` is itself the value: the boolean that the compare makes, as kotlinc
    // has it (the `if` and the `!=` jump on that boolean instead).
    if let Expr::Equality {
        operator: Eq::Equals,
        left,
        right,
        ..
    } = expr
        && matches!(descriptor(&left.ty()).as_deref(), Ok("D" | "F"))
    {
        let descriptor = operands(code, facades, left, right)?;
        let compare = wide_compare(&descriptor, false).ok_or_else(|| {
            "a comparison of other types is not lowered yet (row 15r44f)".to_owned()
        })?;
        let unequal = code.new_label();
        let done = code.new_label();
        code.op(compare);
        code.insn(Insn::Jump(op::IFNE, unequal));
        code.push_int(1);
        code.insn(Insn::Jump(op::GOTO, done));
        code.mark(unequal);
        code.push_int(0);
        code.mark(done);
        return Ok("Z".to_owned());
    }
    let when_false = code.new_label();
    let end = code.new_label();
    jump(code, facades, expr, when_false, false)?;
    code.push_int(1);
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(when_false);
    code.push_int(0);
    code.mark(end);
    Ok("Z".to_owned())
}

pub(super) fn branch<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<(), String> {
    let kept_value = std::mem::take(&mut code.kept_branch_value);
    let discard_wrapper = std::mem::take(&mut code.discard_wrapper_branch);
    let when_increment = std::mem::take(&mut code.when_inline_increment);
    match expr {
        Expr::Block { statements, .. } => {
            // Only a primitive value (`out.add(v)`: `Z`, `c + 1`: `I`) discarded in an `if` with `else` ends the scope before its
            // `pop`; an object value (`map.remove(k)`) or a branch without `else` ends after it (derived from kotlinc output,
            // probes `p5`, `p6`: `t4`, `t13`, `t11` before the `pop`; `t7`, `t8`, `t9` after it).
            let before_discard = std::mem::take(&mut code.if_branch)
                && matches!(
                    statements.last(),
                    Some(Statement::Expr(value))
                        if matches!(descriptor(&value.ty()).as_deref(), Ok(d) if d.len() == 1 && d != "V")
                );
            let quiet = std::mem::take(&mut code.branch_quiet);
            let scope = code.open_scope();
            // The last statement of a branch is its value: a wide inline result is boxed there.
            match statements.split_last() {
                Some((last @ Statement::Expr(value), rest)) if is_wide_inline_call(value) => {
                    block_statements(code, facades, rest)?;
                    code.boxed_branch = true;
                    let lowered = statement(code, facades, last);
                    code.boxed_branch = false;
                    lowered?;
                }
                // The last statement of a quiet branch is a safe call (`?.let { }`): its null path has no `nop`
                // (`quiet_tail`). Derived from kotlinc output (probes `e19`, `p2`, `p4`).
                Some((last @ Statement::Expr(Expr::Call { safe: true, .. }), rest)) if quiet => {
                    block_statements(code, facades, rest)?;
                    code.quiet_tail = true;
                    let lowered = statement(code, facades, last);
                    code.quiet_tail = false;
                    lowered?;
                }
                // The last statement of a branch whose value is kept is an increment: it is loaded and popped by the branch
                // (`value_popped_bodies` as for a discarded `when`; derived from kotlinc output, probes `p1`, `p2`).
                Some((last @ Statement::Expr(value @ Expr::IncDec { .. }), rest)) if kept_value => {
                    block_statements(code, facades, rest)?;
                    code.value_popped_bodies
                        .push(std::ptr::from_ref(value) as usize);
                    let lowered = statement(code, facades, last);
                    code.value_popped_bodies.pop();
                    lowered?;
                }
                _ => block_statements(code, facades, statements)?,
            }
            let end = if before_discard {
                code.here_before_discard()
            } else {
                code.here()
            };
            code.close_scope(scope, end);
            Ok(())
        }
        // A `Unit` branch of an `if` statement that nothing uses writes no instruction (row 15r19q5).
        other if is_unit_object(other) => Ok(()),
        other => {
            let boxed = is_wide_inline_call(other);
            // A branch that is an inline call of a lambda whose last statement is an increment: kotlinc writes the
            // branch without its value and a `nop` (not measured, row 15r44c5). Measured: a `then` branch `run { x++ }`
            // differs only in one line entry (the `goto`'s line, probe `c5`), an `else` one in its `nop`s (probe `c5b`).
            // A discarded `when` branch of this shape is lowered (`when_inline_increment`, row 15r44c5d1).
            if !when_increment && inline_lambda_increment(other) {
                return Err(format!(
                    "line {}: an increment as the result of an inlined lambda in a branch is not lowered yet (row 15r44c5)",
                    other.line()
                ));
            }
            // A `Unit` call of an inline function with a lambda whose result type is a type parameter (`run { println(1) }`,
            // `R` inferred as `Unit`): the expansion pushes a `Unit` object that kotlinc does not write, and places its
            // `nop`s differently. Rmt's bytes differ and, with a longer stack, the frame computation panicked
            // (`frame.rs` `merge_type`). Refused until lowered (probes `r44c7`, `d1`, `d2`, `c4`, `f1`, `b1`). A
            // `Unit`-declared one (`forEach`) is written as kotlinc writes it, `curltemp15g6ec`. Row 15r44c7.
            if is_unit(&other.ty()) && is_inline_lambda_call(other) && generic_unit_result(other) {
                return Err(format!(
                    "line {}: an inlined Unit call of a lambda as a branch is not lowered yet (row 15r44c7)",
                    other.line()
                ));
            }
            code.statement_call = boxed || when_increment;
            code.boxed_branch = boxed;
            // A safe inline call that is a bare branch (`is X -> o?.let { }`) is discarded where it is, as a statement
            // is (`safe_call_with`): its null path pops the receiver and writes no `Unit` (probe `p1`, row 15u41jabb).
            code.safe_statement =
                matches!(other, Expr::Call { safe: true, function, .. } if function.flags.inline);
            code.quiet_tail = std::mem::take(&mut code.branch_quiet);
            // The value of a branch that is a statement is discarded, as an inline call's value is (row 15r44c).
            code.call_discarded = true;
            // A postfix increment that is the whole branch (`while (i < n) i++`) is a statement: its value is
            // not loaded (as `statement` does for an increment statement).
            code.statement_increment =
                matches!(other, Expr::IncDec { .. } | Expr::SafeIncDec { .. })
                    && !kept_value
                    && !code
                        .value_popped_bodies
                        .contains(&(std::ptr::from_ref(other) as usize));
            // The inlined lambda's line is the `when` line already marked at the compare (`call_line_marked`): kotlinc
            // writes no second entry at the branch's start (derived from kotlinc output, probe `p6`, row 15r44c5d2).
            code.call_line_marked = when_increment;
            let pushed = expression(code, facades, other);
            code.call_line_marked = false;
            code.statement_increment = false;
            code.call_discarded = false;
            code.statement_call = false;
            code.safe_statement = false;
            code.quiet_tail = false;
            code.boxed_branch = false;
            let pushed = pushed?;
            // The discarded result of a function value's `invoke` in a branch is popped as its erased `Object`, as a
            // statement's is (`if (c) bump()` with `bump = { hits++ }`: kotlinc writes `pop` only; derived from kotlinc
            // output, probe `p2` of row 15u41jdaaa).
            // A call that returns its wrapper (`it.next()` of an `Iterator<Int>` class, `Integer` returned) is popped without
            // its `intValue`, as a statement's is (`if (c) it.next()`; derived from kotlinc output, fixture `discard15u35d2eb`,
            // row 15u35d2ea at the branch site).
            let pushed = if matches!(other, Expr::Call { function, .. } if !function.flags.inline)
                && !pushed.starts_with(['L', '['])
                && ((is_function_invoke(other) && code.drop_unbox())
                    || (discard_wrapper && code.drop_wrapper_unbox()))
            {
                code.drop_discarded_result_cast();
                "Ljava/lang/Object;".to_owned()
            } else {
                pushed
            };
            let pushed = if std::mem::take(&mut code.no_value_expansion) {
                "V".to_owned()
            } else {
                pushed
            };
            discard(code, &pushed);
            if matches!(other, Expr::Call { .. }) && is_nothing(&other.ty()) {
                nothing_value_exception(code);
            }
            Ok(())
        }
    }
}

/// An inline call whose `Long` or `Double` value is a branch's value: kotlinc boxes it, as the
/// branch's type is a reference (`ifuse15s7i`: `use { it.available().toLong() }` in an `else`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
pub(super) fn is_wide_inline_call(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, .. } if function.flags.inline)
        && matches!(descriptor(&expr.ty()).as_deref(), Ok("J" | "D"))
}

/// Whether an expression is a constant that folds to a value with no side effect: a literal, a folded `String`
/// call (`"x".length`) or a folded operation (`1 + 2`), the same folds the value is pushed with.
pub(crate) fn is_pure_constant(expr: &Expr<'_>, facades: &Module<'_>) -> bool {
    matches!(expr, Expr::Const { .. })
        || folded_string_call(expr, facades).is_some()
        || folded_call(expr, facades).is_some()
}

/// The `Unit` object, which has no effect when its value is not used.
pub(crate) fn is_unit_object(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Object { class, companion_of: None, .. } if class.internal_name() == "kotlin/Unit")
}

/// Whether an expression is a call with an inlined lambda whose last statement is an increment (row 15r44c).
pub(super) fn inline_lambda_increment(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { args, .. } if args.iter().any(|argument| matches!(argument,
        Argument::Value(Expr::Lambda(lambda)) if matches!(lambda.body.as_ref(),
            Expr::Block { statements, .. } if matches!(statements.last(), Some(Statement::Expr(Expr::IncDec { .. })))))))
}

/// Whether an expression is a call with an inlined lambda whose last statement is a prefix element increment
/// (`run { ++a[0] }`). Such a branch leaves its `Int` value, which kotlinc pops once at the join of its `if` or `when`
/// (`if (c) run { ++a[0] } else run { --a[0] }`: `iaload; goto end; ...; end: pop`), where rmt pops each branch. Refused
/// there (row 15u36a3a); a branch with no `else` pops where it ends, as kotlinc has it.
pub(super) fn inline_lambda_prefix_element(expr: &Expr<'_>) -> bool {
    let Expr::Call { args, .. } = expr else {
        return false;
    };
    args.iter().any(|argument| {
        let Argument::Value(Expr::Lambda(lambda)) = argument else {
            return false;
        };
        let Expr::Block { statements, .. } = lambda.body.as_ref() else {
            return false;
        };
        matches!(
            statements.last(),
            Some(Statement::Expr(Expr::IncDec { prefix: true, target, .. }))
                if matches!(&**target, Expr::Call { function, .. } if function.name == "get")
        )
    })
}

/// Drops a value that nothing uses: `pop`, or `pop2` for a long or double.
pub(crate) fn discard<'a>(code: &mut Code<'a>, descriptor: &str) {
    match descriptor {
        "V" => {}
        "J" | "D" => code.op(op::POP2),
        _ => code.op(op::POP),
    }
}

/// A `try` whose `finally` ends with a `return` or a `throw` never completes normally, so the body that ends with it
/// needs no value of its own (`fun f(): Int { try { println(1) } finally { return 2 } }`, probe `t2`; derived from
/// kotlinc output, which accepts it).
pub(crate) fn ends_with_finally_return<'a>(expr: &Expr<'a>) -> bool {
    matches!(expr, Expr::Try { finally: Some(finally), .. } if ends_with_return(finally))
}

pub(crate) fn ends_with_return<'a>(expr: &Expr<'a>) -> bool {
    match expr {
        Expr::Return { .. } | Expr::Throw { .. } => true,
        Expr::Call { .. } if is_nothing(&expr.ty()) => true,
        Expr::Block { statements, .. } => {
            matches!(statements.last(), Some(Statement::Expr(last)) if ends_with_return(last))
        }
        _ => false,
    }
}

/// Jumps to `label` when the condition is `when_true`, and falls through otherwise. Comparisons of
/// `Int` and `Boolean` values are one `if_icmp`; `&&` and `||` jump as kotlinc does.
/// A `Long` range whose other bound is an `Int` constant (`0..ID_MASK`, `Int.rangeTo(Long)`, or
/// `lo..5` on a `Long`): the constant is a `Long` (`lconst_0`), kotlinc widens it (derived from kotlinc output,
/// row 15u38y, probe `y2`: `in 0..ID_MASK` is `lconst_0; lload_1; lcmp`, `ldc2_w 16777216l; lcmp`).
pub(super) fn long_bound_widening(low: &Expr<'_>, high: &Expr<'_>) -> bool {
    let int = |expr: &Expr<'_>| descriptor(&expr.ty()).as_deref() == Ok("I");
    let long = |expr: &Expr<'_>| descriptor(&expr.ty()).as_deref() == Ok("J");
    (int(low) && int_constant(low).is_some() && long(high))
        || (long(low) && int(high) && int_constant(high).is_some())
}

/// The value of an `Int` or `Long` bound that is a constant: a literal, or a folded one (`ID_MASK`).
pub(super) fn integral_bound(expr: &Expr<'_>, facades: &Module<'_>) -> Option<i64> {
    let value = match folded_call(expr, facades) {
        Some(Constant::Long(value)) => value,
        Some(Constant::Int(value)) => i64::from(value),
        _ => match expr {
            Expr::Const {
                value: kt_front::fir::Constant::Long(value),
                ..
            } => *value,
            _ => i64::from(int_constant(expr)?),
        },
    };
    match descriptor(&expr.ty()).as_deref() {
        Ok("I" | "J") => Some(value),
        _ => None,
    }
}

/// The bounds of an `Int` range literal `lo..hi`, when the range is one.
/// The value and bounds of `x in lo..hi` on `Int`s (`contains` of a `rangeTo` of `Int`s with one `Int` argument).
pub(super) fn int_range_contains<'r, 'a>(
    name: &str,
    range: &'r Expr<'a>,
    args: &'r [Argument<'a>],
    in_operator: bool,
) -> Option<(&'r Expr<'a>, &'r Expr<'a>, &'r Expr<'a>)> {
    // Only the `in` operator's `contains` is lowered (kotlinc's `RangeContainsLowering` takes origin `IN`/`NOT_IN`);
    // an explicit `.contains(x)` stays a call.
    if name != "contains" || !in_operator {
        return None;
    }
    let [Argument::Value(value)] = args else {
        return None;
    };
    let (low, high) = int_range_bounds(range)?;
    Some((value, low, high))
}

/// The `Int` constant of an expression.
pub(super) fn int_constant(expr: &Expr<'_>) -> Option<i32> {
    match expr {
        Expr::Const {
            value: kt_front::fir::Constant::Int(value),
            ..
        } => Some(*value),
        Expr::Const {
            value: kt_front::fir::Constant::Char(value),
            ..
        } => Some(i32::from(*value)),
        _ => None,
    }
}

/// The `Int` value of a bound that is a constant, a literal or a folded `const val` (`in 1..M`).
/// Derived from kotlinc output (probe `andvalue15u41k7`: `in 1..M` with `const val M = 5` is `bipush 6; if_icmpge`,
/// as `in 1..5` is).
pub(super) fn int_bound(expr: &Expr<'_>, facades: &Module<'_>) -> Option<i32> {
    int_constant(expr).or_else(|| i32::try_from(integral_bound(expr, facades)?).ok())
}

/// `x in lo..hi` on `Int`s as a value, as kotlinc makes it: `lo` is above `x` (`if_icmpgt`) or `x` is
/// above `hi` (`if_icmpgt`, or `x >= hi + 1` for a constant `hi`) gives `0`, else `1`.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/RangeContainsLowering.kt (derived from kotlinc output: `h`, `m`, `n`)
pub(super) fn int_range_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    value: &Expr<'a>,
    low: &Expr<'a>,
    high: &Expr<'a>,
    exclusive: bool,
) -> Result<String, String> {
    // A `Long` range (`1L..5L`) compares as `long`s with `lcmp; ifXX`, as an `Int` range compares with `if_icmpXX`.
    // Derived from kotlinc output (fixture whenchar15u34: `lconst_1; lload_2; lcmp; ifgt`, `ldc2_w 6l; lcmp; ifge`).
    let elem = if matches!(descriptor(&low.ty()).as_deref(), Ok("J"))
        || matches!(descriptor(&high.ty()).as_deref(), Ok("J"))
    {
        "J"
    } else {
        "I"
    };
    // A constant or a local is read where it is needed; any other operand is computed once, into a temporary
    // read by each comparison. A receiver of the function (`this in 'a'..'z'` in a `Char` extension) is a parameter too.
    // kotlinc evaluates the bounds into temporaries before the value, and a bound is kept in one only when a
    // later operand is computed (derived from kotlinc output, probes `v1` (`p.x in lo..hi`: `getfield lo; istore_2;
    // getfield hi; istore_3; getX; istore 4`, `p.x in 0..hi`: `hi` in `istore_2`, `g` (`x in lo..hi` with a local
    // `x`): `lo` in `istore_2`, `hi` read in place).
    // A bound that kotlinc folds to a constant (`6 * 60`) is a constant here too (derived from kotlinc output,
    // sweep `s15u37c`: `in 6 * 60 until 12 * 60` reads `sipush 360` in place).
    let plain = |expr: &Expr<'a>| {
        matches!(expr, Expr::Const { .. } | Expr::GetLocal { .. })
            || folded_call(expr, facades).is_some()
    };
    let value_plain = matches!(value, Expr::GetLocal { .. })
        || (matches!(value, Expr::This { .. }) && !code.is_lambda);
    let saved = code.save_slots();
    // An `Int` constant bound of a `Long` range is pushed as a `Long` constant.
    let widened = |code: &mut Code<'a>, bound: &Expr<'a>| -> Result<String, String> {
        match integral_bound(bound, facades) {
            Some(value) if elem == "J" && descriptor(&bound.ty()).as_deref() == Ok("I") => {
                push_constant(code, &Constant::Long(value), "J");
                Ok("J".to_owned())
            }
            _ => expression(code, facades, bound),
        }
    };
    let bound_temporary = |code: &mut Code<'a>, bound: &Expr<'a>| -> Result<u16, String> {
        let pushed = widened(code, bound)?;
        if pushed != elem && !(elem == "I" && pushed == "C") {
            return Err(
                "a range check of a value that is not an Int is not lowered yet (row 15r35aq10)"
                    .to_owned(),
            );
        }
        let slot = code.temporary(elem);
        code.store(elem, slot);
        Ok(slot)
    };
    let low_slot = if !plain(low) && (!plain(high) || !value_plain) {
        Some(bound_temporary(code, low)?)
    } else {
        None
    };
    let high_slot = if !plain(high) && !value_plain {
        Some(bound_temporary(code, high)?)
    } else {
        None
    };
    let value_slot = if value_plain {
        None
    } else {
        let pushed = expression(code, facades, value)?;
        if pushed != elem && !(elem == "I" && pushed == "C") {
            return Err(
                "a range check of a value that is not an Int is not lowered yet (row 15r35aq10)"
                    .to_owned(),
            );
        }
        let slot = code.temporary(elem);
        code.store(elem, slot);
        Some(slot)
    };
    let push_low = |code: &mut Code<'a>| -> Result<(), String> {
        match low_slot {
            Some(slot) => {
                code.load(elem, slot);
                Ok(())
            }
            None => widened(code, low).map(|_| ()),
        }
    };
    let push_value = |code: &mut Code<'a>| -> Result<(), String> {
        match value_slot {
            Some(slot) => {
                code.load(elem, slot);
                Ok(())
            }
            None => expression(code, facades, value).map(|_| ()),
        }
    };
    let push_high = |code: &mut Code<'a>| -> Result<(), String> {
        match high_slot {
            Some(slot) => {
                code.load(elem, slot);
                Ok(())
            }
            None => widened(code, high).map(|_| ()),
        }
    };
    let below = code.new_label();
    let above = code.new_label();
    let end = code.new_label();
    // A local value against a bound read in place (`x in lo..hi` with `lo` in a temporary) compares the upper
    // bound first (derived from kotlinc output, probe `v3` `p3`: `iload_1; getfield hi; if_icmpgt`, then `iload_2;
    // iload_1; if_icmpgt`), while a computed value compares the lower bound first (probes `v1` `b` and `f`).
    let high_first = value_slot.is_none() && low_slot.is_some();
    // The upper test of `x in lo..hi` jumps when `x > hi` (`if_icmpgt`). Both tests push `0`, at different blocks.
    let high_test = |code: &mut Code<'a>, target: usize| -> Result<(), String> {
        if elem == "J" {
            let constant = integral_bound(high, facades);
            match constant {
                Some(bound) => {
                    // `bound + 1` is kotlinc's constant (`-1` gives `lconst_0; lcmp; ifge`); a `Long.MAX_VALUE` bound
                    // cannot take one more, so it is compared as it is (`lload; ldc2_w 9223372036854775807; lcmp; ifgt`).
                    // Derived from kotlinc output: probes `34b1` (`in 1L..-1L`) and `34b2` (`in 0L..Long.MAX_VALUE`).
                    if bound == i64::MAX {
                        push_constant(code, &Constant::Long(bound), "J");
                        compare_and_jump(code, elem, op::IF_ICMPGT, target);
                    } else {
                        push_constant(code, &Constant::Long(bound + 1), "J");
                        compare_and_jump(code, elem, op::IF_ICMPGE, target);
                    }
                }
                _ => {
                    push_high(code)?;
                    compare_and_jump(code, elem, op::IF_ICMPGT, target);
                }
            }
        } else if exclusive {
            // `lo until hi`: `x >= hi` is outside. A constant `hi` is pushed as it is, `0` is `ifge` (derived from kotlinc
            // output: `in 0 until n` is `iload_2; iload_1; if_icmpge`, `in 0 until 360` is `sipush 360; if_icmpge`,
            // `in 0 until 0` is `iload_1; ifge`).
            match int_bound(high, facades) {
                Some(0) => code.insn(Insn::Jump(op::IFGE, target)),
                Some(bound) => {
                    code.push_int(bound);
                    code.insn(Insn::Jump(op::IF_ICMPGE, target));
                }
                None => {
                    push_high(code)?;
                    code.insn(Insn::Jump(op::IF_ICMPGE, target));
                }
            }
        } else {
            match int_bound(high, facades) {
                Some(bound) if bound < i32::MAX && bound + 1 == 0 => {
                    code.insn(Insn::Jump(op::IFGE, target));
                }
                Some(bound) if bound < i32::MAX => {
                    code.push_int(bound + 1);
                    code.insn(Insn::Jump(op::IF_ICMPGE, target));
                }
                _ => {
                    push_high(code)?;
                    code.insn(Insn::Jump(op::IF_ICMPGT, target));
                }
            }
        }
        Ok(())
    };
    if high_first {
        push_value(code)?;
        high_test(code, below)?;
        push_low(code)?;
        push_value(code)?;
        compare_and_jump(code, elem, op::IF_ICMPGT, above);
    } else {
        push_low(code)?;
        push_value(code)?;
        compare_and_jump(code, elem, op::IF_ICMPGT, below);
        push_value(code)?;
        high_test(code, above)?;
    }
    code.push_int(1);
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(above);
    code.push_int(0);
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(below);
    code.push_int(0);
    code.mark(end);
    code.free_temporaries(saved);
    Ok("Z".to_owned())
}

/// `x in c.indices` / `x !in a.indices` on an `Int` value, with a `Collection` or an array receiver: the value and
/// the receiver. `indices` is `0 until size` on the JVM (`preferJavaLikeCounterLoop`), so the test is `0 <= x && x < size`.
/// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/RangeContainsLowering.kt:buildContainsComparison
/// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/IndicesHandlers.kt:IndicesHandler
pub(super) fn indices_contains<'r, 'a>(
    name: &str,
    range: &'r Expr<'a>,
    args: &'r [Argument<'a>],
    in_operator: bool,
) -> Option<(&'r Expr<'a>, &'r Expr<'a>, Sized)> {
    if name != "contains" || !in_operator {
        return None;
    }
    let [Argument::Value(value)] = args else {
        return None;
    };
    if descriptor(&value.ty()).as_deref() != Ok("I")
        || int_constant(value).is_some_and(|constant| constant < 0)
    {
        return None;
    }
    let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        extension: Some(receiver),
        ..
    } = range
    else {
        return None;
    };
    if symbol.name != "indices" || !matches!(symbol.origin, Origin::Builtin | Origin::Kotlin) {
        return None;
    }
    let sized = match symbol
        .receiver
        .as_ref()
        .and_then(erased_class)
        .map(|class| class.internal_name())
        .as_deref()
    {
        Some("kotlin/collections/Collection") => Sized::Collection,
        Some(name) if name.starts_with("kotlin/") && name.ends_with("Array") => Sized::Array,
        _ => return None,
    };
    Some((value, receiver, sized))
}

/// `x in c.indices` as a value: kotlinc's `RangeContainsLowering` writes `iconst_0; x; if_icmpgt` (below),
/// then `x; size; if_icmpge` (above), `1` or `0`. The size is read in place, so it is not a temporary, unless the
/// value is computed: then the size is stored first and the value second (upstream `containsUpper` before
/// `containsArg`). Derived from kotlinc output (fixture indicesin15u43k1, probes in `target/probe-15u43k1/`).
pub(super) fn indices_contains_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    value: &Expr<'a>,
    receiver: &Expr<'a>,
    sized: Sized,
) -> Result<String, String> {
    // A constant is read in place, and its `0 <= c` test is folded away (`0 in a.indices` is `iconst_0; aload;
    // arraylength; if_icmpge`, derived from kotlinc output, sweep `s15u43k1`). `indices_contains` refuses a negative one.
    let constant = int_constant(value);
    let value_plain = matches!(value, Expr::GetLocal { .. })
        || constant.is_some()
        || (matches!(value, Expr::This { .. }) && !code.is_lambda);
    let saved = code.save_slots();
    let size_slot = if value_plain {
        None
    } else {
        push_size(code, facades, receiver, sized)?;
        let slot = code.temporary("I");
        code.store("I", slot);
        Some(slot)
    };
    let value_slot = if value_plain {
        None
    } else {
        let pushed = expression(code, facades, value)?;
        if pushed != "I" {
            return Err(
                "an `indices` test of a value that is not an Int is not lowered yet".to_owned(),
            );
        }
        let slot = code.temporary("I");
        code.store("I", slot);
        Some(slot)
    };
    let push_value = |code: &mut Code<'a>| -> Result<(), String> {
        match value_slot {
            Some(slot) => {
                code.load("I", slot);
                Ok(())
            }
            None => expression(code, facades, value).map(|_| ()),
        }
    };
    let push_size_bound = |code: &mut Code<'a>| -> Result<(), String> {
        match size_slot {
            Some(slot) => {
                code.load("I", slot);
                Ok(())
            }
            None => push_size(code, facades, receiver, sized),
        }
    };
    let above = code.new_label();
    let end = code.new_label();
    if constant.is_some() {
        // `c >= 0`: only `c < size` is tested, `iconst_1` or `iconst_0` at `above`, falling through.
        push_value(code)?;
        push_size_bound(code)?;
        compare_and_jump(code, "I", op::IF_ICMPGE, above);
        code.push_int(1);
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(above);
        code.push_int(0);
        code.mark(end);
    } else {
        let below = code.new_label();
        code.push_int(0);
        push_value(code)?;
        compare_and_jump(code, "I", op::IF_ICMPGT, below);
        push_value(code)?;
        push_size_bound(code)?;
        compare_and_jump(code, "I", op::IF_ICMPGE, above);
        code.push_int(1);
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(above);
        code.push_int(0);
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(below);
        code.push_int(0);
        code.mark(end);
    }
    code.free_temporaries(saved);
    Ok("Z".to_owned())
}

/// The lower bound of a range value (`lo` of `lo..hi`), when it is a `rangeTo` call.
pub(super) fn range_low<'r, 'a>(range: &'r Expr<'a>) -> &'r Expr<'a> {
    match int_range_bounds(range) {
        Some((low, _)) => low,
        None => range,
    }
}

pub(super) fn int_range_bounds<'r, 'a>(
    range: &'r Expr<'a>,
) -> Option<(&'r Expr<'a>, &'r Expr<'a>)> {
    match range {
        Expr::Call {
            function,
            dispatch: Some(low),
            args,
            ..
        // A `Char` range (`c in 'a'..'z'`) is compared as `int`s, as an `Int` range is.
        } if function.name == "rangeTo"
            && matches!(descriptor(&low.ty()).as_deref(), Ok("I" | "C" | "J"))
            && matches!(args.as_slice(), [Argument::Value(high)] if descriptor(&high.ty()) == descriptor(&low.ty()) || long_bound_widening(low, high)) =>
        {
            let [Argument::Value(high)] = args.as_slice() else {
                return None;
            };
            Some((&**low, high))
        }
        // `lo until hi` on `Int`s is a range whose high bound is excluded: `int_range_value` tests it with `>= hi`.
        // The infix `until` is an extension of `Int` (`0 until n`: `extension`); `..<` is a member (`dispatch`).
        Expr::Call {
            function,
            dispatch,
            extension,
            args,
            ..
        } if matches!(function.name.as_ref(), "until" | "rangeUntil")
            && dispatch.is_some() != extension.is_some()
            && let Some(low) = dispatch.as_deref().or(extension.as_deref())
            && matches!(descriptor(&low.ty()).as_deref(), Ok("I"))
            && matches!(args.as_slice(), [Argument::Value(high)] if descriptor(&high.ty()).as_deref() == Ok("I")) =>
        {
            let [Argument::Value(high)] = args.as_slice() else {
                return None;
            };
            Some((low, high))
        }
        _ => None,
    }
}

/// The right operand of `&&`/`||` that starts with a read of a local marks the read's line, as
/// kotlinc's `visitGetValue` does (`a.all { } &&\n b.all { }` marks the second line at `aload b`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitGetValue
pub(super) fn mark_operand_read(code: &mut Code<'_>, operand: &Expr<'_>) {
    if let Some(start) = reads_local_first(operand) {
        code.line(start);
    }
}

/// A jump on the right operand of `&&` or `||`. A `Boolean` constant there is not tested: it jumps
/// when its value is the one the jump is taken on, and falls through otherwise (kotlinc's
/// `b && true` is `ifeq; iconst_1`, not `iconst_1; ifeq`; derived from kotlinc output, fixtures
/// platop15r35aq8 and `andconst15r35aq8`).
pub(super) fn jump_operand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operand: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    if let Expr::Const {
        value: kt_front::fir::Constant::Boolean(value),
        ..
    } = operand
    {
        if *value == when_true {
            code.insn(Insn::Jump(op::GOTO, label));
        }
        return Ok(());
    }
    jump(code, facades, operand, label, when_true)
}

pub(super) fn jump<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    condition: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    use kt_front::fir::{ComparisonOperator as Cmp, EqualityOperator as Eq};
    // A comparison of two constants is a constant: kotlinc folds it, so the jump is a `goto` or nothing.
    if let Some(holds) = constant_comparison(condition, facades)
        .or_else(|| {
            constant_instance(condition, facades).filter(|_| !is_primitive_literal_check(condition))
        })
        .or_else(|| primitive_null_test(condition))
    {
        if holds == when_true {
            code.insn(Insn::Jump(op::GOTO, label));
        }
        return Ok(());
    }
    // An equality or a comparison is a call in kotlinc's IR, which marks the line it starts on
    // (`a &&\n status == other.status` marks the second line).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitCall
    if let Expr::Equality { left, .. } | Expr::Comparison { left, .. } = condition
        && left.line() != 0
    {
        code.line(left.line());
    }
    match condition {
        // `a?.f() == v` is a value that kotlinc materializes, then tests with `ifeq`/`ifne`.
        Expr::Equality {
            operator: Eq::Equals,
            left,
            right,
            line,
        } if is_safe_primitive_equality(left, right) => {
            safe_primitive_equality(code, facades, left, right, *line)?;
            code.insn(Insn::Jump(
                if when_true { op::IFNE } else { op::IFEQ },
                label,
            ));
            Ok(())
        }
        // `x in lo..hi` on `Int`s is a value that kotlinc materializes, then tests with `ifeq`/`ifne`.
        Expr::Call {
            function,
            dispatch: Some(range),
            args,
            in_operator,
            ..
        } if int_range_contains(function.name.as_ref(), range, args, *in_operator).is_some()
            || indices_contains(function.name.as_ref(), range, args, *in_operator).is_some() =>
        {
            condition_value(code, facades, condition)?;
            code.insn(Insn::Jump(
                if when_true { op::IFNE } else { op::IFEQ },
                label,
            ));
            Ok(())
        }
        Expr::Comparison {
            operator,
            left,
            right,
            compare_to,
            line,
        } if (is_int_zero(right) && is_int_typed(left))
            || is_object_comparison(left, compare_to) =>
        {
            match compare_to {
                Some(function) if is_object_comparison(left, compare_to) => {
                    let call = compare_call(left, right, function, *line);
                    expression(code, facades, &call)?;
                }
                _ => {
                    let operand = expression(code, facades, left)?;
                    unbox_erased_operand(code, left, operand)?;
                    // The comparison is a call that kotlinc marks at its jump, after an operand that
                    // expanded inline (`if (c.code > 0)` has `line 9: 1` at the `ifle`).
                    if *line != 0 && expands_inline(left) {
                        let mapped = code.map_line(*line);
                        code.line_mark(mapped);
                    }
                }
            }
            let opcode = match (operator, when_true) {
                (Cmp::Less, true) | (Cmp::GreaterOrEqual, false) => op::IFLT,
                (Cmp::Less, false) | (Cmp::GreaterOrEqual, true) => op::IFGE,
                (Cmp::Greater, true) | (Cmp::LessOrEqual, false) => op::IFGT,
                (Cmp::Greater, false) | (Cmp::LessOrEqual, true) => op::IFLE,
            };
            code.insn(Insn::Jump(opcode, label));
            Ok(())
        }
        // `==` with a lambda parameter's box as an operand is its value (see `expression`), then `ifne`/`ifeq`
        // (derived from kotlinc output, probe `s15u40e4`: `equals-impl0` on the boxes' values, `ifeq`).
        Expr::Equality {
            operator: Eq::Equals,
            left,
            right,
            ..
        } if (lambda_box_local(code, left).is_some()
            || lambda_box_local(code, right).is_some())
            && module_primitive_equality(left, right).is_some() =>
        {
            expression(code, facades, condition)?;
            code.insn(Insn::Jump(
                if when_true { op::IFNE } else { op::IFEQ },
                label,
            ));
            Ok(())
        }
        // `a == b` of two values of a value class of the module over a primitive: `equals-impl0`, then `ifne`/`ifeq`
        // (derived from kotlinc output, fixture `vcprim15u39e8`).
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if matches!(operator, Eq::Equals | Eq::NotEquals)
            && module_primitive_equality(left, right).is_some() =>
        {
            let (class, underlying) = module_primitive_equality(left, right).unwrap_or_default();
            expression_equals_impl0(code, facades, left, right, &class, &underlying)?;
            let jump_when_equal = matches!(operator, Eq::Equals) == when_true;
            code.insn(Insn::Jump(
                if jump_when_equal { op::IFNE } else { op::IFEQ },
                label,
            ));
            Ok(())
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if is_int_zero(right)
            && is_int_typed(left)
            && platform_wrapper_primitive(left).is_none() =>
        {
            let operand = expression(code, facades, left)?;
            unbox_erased_operand(code, left, operand)?;
            let equal = matches!(operator, Eq::Equals | Eq::Identity);
            let jump_when_zero = equal == when_true;
            code.insn(Insn::Jump(
                if jump_when_zero { op::IFEQ } else { op::IFNE },
                label,
            ));
            Ok(())
        }
        Expr::Comparison {
            operator,
            left,
            right,
            ..
        } => {
            let descriptor = operands(code, facades, left, right)?;
            // The comparison is a call: its line (where it starts) is marked again at its jump,
            // after operands on other lines (`a.seconds > b(\n ..\n).seconds`; derived from kotlinc
            // output, `letelvis15s4`).
            let start = expr_start_line(left);
            let mark_again = |code: &mut Code<'a>| {
                if start != 0 {
                    let mapped = code.map_line(start);
                    code.line_mark(mapped);
                }
            };
            let compare = wide_compare(
                &descriptor,
                matches!(operator, Cmp::Greater | Cmp::GreaterOrEqual),
            );
            // `Boolean`s order as `false < true`: `Boolean.compare(ZZ)I`, then the jump on its `int`, as kotlinc
            // has it (derived from kotlinc output, probe `bc`: `e(x, y)` is `iload_0; iload_1; Boolean.compare; ifge`).
            if compare.is_some() || descriptor == "Z" {
                match compare {
                    Some(compare) => code.op(compare),
                    None => code.insn(Insn::Method(
                        op::INVOKESTATIC,
                        "java/lang/Boolean".to_owned(),
                        "compare".to_owned(),
                        "(ZZ)I".to_owned(),
                        false,
                    )),
                }
                mark_again(code);
                let opcode = match (operator, when_true) {
                    (Cmp::Less, true) | (Cmp::GreaterOrEqual, false) => op::IFLT,
                    (Cmp::Less, false) | (Cmp::GreaterOrEqual, true) => op::IFGE,
                    (Cmp::Greater, true) | (Cmp::LessOrEqual, false) => op::IFGT,
                    (Cmp::Greater, false) | (Cmp::LessOrEqual, true) => op::IFLE,
                };
                code.insn(Insn::Jump(opcode, label));
                return Ok(());
            }
            let operator = match (operator, when_true) {
                (Cmp::Less, true) | (Cmp::GreaterOrEqual, false) => op::IF_ICMPLT,
                (Cmp::Less, false) | (Cmp::GreaterOrEqual, true) => op::IF_ICMPGE,
                (Cmp::Greater, true) | (Cmp::LessOrEqual, false) => op::IF_ICMPGT,
                (Cmp::Greater, false) | (Cmp::LessOrEqual, true) => op::IF_ICMPLE,
            };
            mark_again(code);
            code.insn(Insn::Jump(operator, label));
            Ok(())
        }
        // `x == null` on a platform `Int!`/`Long!` local or Java call tests the wrapper as it is (row 15r35aq15c).
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if is_null_null_test(left, right) => {
            let operand = if is_null_constant(left) { right } else { left };
            platform_null_test(code, facades, *operator, operand, label, when_true)
        }
        // `Char?`/`Int?`/`Long?` `==` a primitive of its type: the null-safe compare kotlinc writes, not `areEqual`.
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if matches!(operator, Eq::Equals | Eq::NotEquals)
            && nullable_box_equality_primitive(left, right).is_some() =>
        {
            nullable_box_equality(code, facades, *operator, left, right, label, when_true)
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if (is_reference_operand(left) && is_reference_operand(right))
            || is_mixed_equality(left, right) =>
        {
            reference_equality(code, facades, *operator, left, right, label, when_true)
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if matches!(operator, Eq::Equals | Eq::NotEquals)
            && platform_wrapper_primitive(left).is_some()
            && platform_wrapper_primitive(right).is_some() =>
        {
            // Two platform values are compared as objects: `Intrinsics.areEqual` (derived from kotlinc output,
            // fixture platop15r35aq8: `ai(n) == ai(n)` is `invokestatic ai; invokestatic areEqual`).
            platform_object_equality(code, facades, left, right)?;
            let jump_when_equal = matches!(operator, Eq::Equals) == when_true;
            code.insn(Insn::Jump(
                if jump_when_equal { op::IFNE } else { op::IFEQ },
                label,
            ));
            Ok(())
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if matches!(operator, Eq::Equals | Eq::NotEquals)
            && platform_equality_primitive(left, right).is_some() =>
        {
            platform_equality(code, facades, *operator, left, right, label, when_true)
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } => {
            // A platform local smart cast to non-null (`x == null || x == 3`) is compared under a temporary that
            // kotlinc keeps with no null test; this lowering has no such shape, so it is refused (row 15r35aq15c).
            if matches!(operator, Eq::Equals | Eq::NotEquals)
                && matches!(
                    &**left,
                    Expr::TypeOp {
                        operator: kt_front::fir::TypeOperator::SmartCast,
                        ..
                    }
                )
                && matches!(unwrap_smart_cast(left), Expr::GetLocal { id, .. }
                    if matches!(code.types.get(id), Some(Type::Flexible(..))))
            {
                return Err(
                    "a platform local smart cast to non-null compared with `==` is not lowered yet (row 15r35aq15c)"
                        .to_owned(),
                );
            }
            let first = expression(code, facades, left)?;
            // A platform local (`val a = ai(n)`) is typed as its primitive but stored as its wrapper: it is
            // tested for `null` and unboxed, as kotlinc has it (fixture platop15r35aq8). A smart cast is not one.
            if matches!(operator, Eq::Equals | Eq::NotEquals)
                && let Ok(prim) = descriptor(&left.ty())
                && matches!(prim.as_str(), "I" | "J")
                && !matches!(
                    &**left,
                    Expr::TypeOp {
                        operator: kt_front::fir::TypeOperator::SmartCast,
                        ..
                    }
                )
                && first == crate::lambda::boxed(&prim)
                && descriptor(&right.ty()).is_ok_and(|d| d == prim)
                && !matches!(right.ty(), Type::Flexible(..))
            {
                return platform_left_tail(
                    code, facades, *operator, &first, &prim, right, label, when_true, false,
                );
            }
            let descriptor = operands_after(code, facades, left, first, right)?;
            let equal = matches!(operator, Eq::Equals | Eq::Identity);
            let jump_when_equal = equal == when_true;
            if descriptor == "J" {
                code.op(op::LCMP);
                code.insn(Insn::Jump(
                    if jump_when_equal { op::IFEQ } else { op::IFNE },
                    label,
                ));
                return Ok(());
            }
            if let Some(compare) = wide_compare(&descriptor, false) {
                // kotlinc has the equality as a value, `1` or `0`, and jumps on that value.
                let unequal = code.new_label();
                let done = code.new_label();
                code.op(compare);
                code.insn(Insn::Jump(op::IFNE, unequal));
                code.push_int(1);
                code.insn(Insn::Jump(op::GOTO, done));
                code.mark(unequal);
                code.push_int(0);
                code.mark(done);
                code.insn(Insn::Jump(
                    if equal == when_true {
                        op::IFNE
                    } else {
                        op::IFEQ
                    },
                    label,
                ));
                return Ok(());
            }
            code.insn(Insn::Jump(
                if jump_when_equal {
                    op::IF_ICMPEQ
                } else {
                    op::IF_ICMPNE
                },
                label,
            ));
            Ok(())
        }
        // `::name.isInitialized` in a condition is a `null` test of the backing field that jumps on the field
        // (`ifnull`), as `x != null` does, not a value that is tested after (derived from kotlinc output, probes
        // `Sh` and `Si` of row 15u36x).
        Expr::IsInitialized {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            dispatch,
            ..
        } => {
            push_initialized_field(code, facades, symbol, dispatch.as_deref())?;
            code.insn(Insn::Jump(
                if when_true { op::IFNONNULL } else { op::IFNULL },
                label,
            ));
            Ok(())
        }
        Expr::Call {
            function,
            dispatch: Some(operand),
            args,
            ..
        } if args.is_empty()
            && function.name == "not"
            && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/Boolean") =>
        {
            jump(code, facades, operand, label, !when_true)
        }
        Expr::And { left, right, .. } if null_test_then_compare(left, right, true) => Err(
            "a platform local compared after its own null test is not lowered yet (row 15r35aq15c)"
                .to_owned(),
        ),
        Expr::Or { left, right, .. } if null_test_then_compare(left, right, false) => Err(
            "a platform local compared after its own null test is not lowered yet (row 15r35aq15c)"
                .to_owned(),
        ),
        Expr::And { left, right, .. } if !when_true => {
            jump(code, facades, left, label, false)?;
            mark_operand_read(code, right);
            jump_operand(code, facades, right, label, false)
        }
        Expr::Or { left, right, .. } if when_true => {
            jump(code, facades, left, label, true)?;
            mark_operand_read(code, right);
            jump_operand(code, facades, right, label, true)
        }
        Expr::And { left, right, .. } => {
            let skip = code.new_label();
            jump(code, facades, left, skip, false)?;
            mark_operand_read(code, right);
            jump_operand(code, facades, right, label, true)?;
            code.mark(skip);
            Ok(())
        }
        Expr::Or { left, right, .. } => {
            let skip = code.new_label();
            jump(code, facades, left, skip, true)?;
            code.consume_line_reset();
            mark_operand_read(code, right);
            jump_operand(code, facades, right, label, false)?;
            code.mark(skip);
            Ok(())
        }
        Expr::TypeOp {
            operator,
            operand,
            target,
            ..
        } if matches!(
            operator,
            kt_front::fir::TypeOperator::Is | kt_front::fir::TypeOperator::NotIs
        ) =>
        {
            let negated = matches!(operator, kt_front::fir::TypeOperator::NotIs);
            // kotlinc pushes a primitive literal's check as `iconst_1` and tests it with `ifeq`, and its
            // constant-condition pass keeps that jump; rmt's pass folds it, so the condition is refused.
            if is_primitive_literal_check(condition) {
                return Err(
                    "a type check of a primitive literal in a condition is not lowered yet (row 15u14a7d1)"
                        .to_owned(),
                );
            }
            instance_test(code, facades, operand, target)?;
            code.insn(Insn::Jump(
                if when_true != negated {
                    op::IFNE
                } else {
                    op::IFEQ
                },
                label,
            ));
            Ok(())
        }
        other => {
            code.in_condition = matches!(other, Expr::Call { .. });
            let descriptor = expression(code, facades, other);
            code.in_condition = false;
            let mut descriptor = descriptor?;
            // A platform `Boolean!` call (`b()` of `fun b() = java.lang.Boolean.valueOf(true)`) is read with
            // `booleanValue`, with no null check (derived from kotlinc output, row 15r35aq7).
            if descriptor == crate::lambda::boxed("Z") {
                unbox_wrapper(code, "Z");
                descriptor = "Z".to_owned();
            }
            // An erased generic `Boolean` member (`p.first` of a `Pair<Boolean, Char>`) is `checkcast Boolean;
            // booleanValue` before the jump (derived from kotlinc output, row 15r35aq7c).
            descriptor = unbox_erased_part(code, other, descriptor, "Z")?;
            if descriptor != "Z" {
                return Err(
                    "a condition that is not Boolean is not lowered yet (row 15r35aq7)".to_owned(),
                );
            }
            code.insn(Insn::Jump(
                if when_true { op::IFNE } else { op::IFEQ },
                label,
            ));
            Ok(())
        }
    }
}
