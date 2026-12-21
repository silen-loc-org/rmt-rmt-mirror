use super::*;

/// `Int` progression `first..Int.MAX_VALUE` (`..` or `..` reverted from `step 1`) whose last is `Int.MAX_VALUE`, which
/// `canOverflow`: the loop-variable form of `ascending_max_loop`. Derived from kotlinc output (probes x1 to x5).
pub(super) fn ascending_to_max(progression: &Progression<'_, '_>, facades: &Module<'_>) -> bool {
    match progression.kind {
        Kind::Inclusive(last) => last == i32::MAX,
        Kind::Up => matches!(
            progression.last,
            Bound::Expr(end) if elem_constant_in(end, facades, "I") == Some(i32::MAX)
        ),
        _ => false,
    }
}

/// `first..Int.MAX_VALUE` on `Int` (`canOverflow` is true, so the loop is the loop-variable form, as
/// `reversed_min_loop`): the counter is the loop variable (no copy), the guard `counter > MAX` is at the head unless
/// the first element is a constant (no guard), the body starts after the guard, and the tail is `counter == MAX`
/// before the step of +1. Derived from kotlinc output (probes x1 `n..MAX` with a `break`, x3 `0..MAX` with a
/// `break`, x4 `0..MAX` with a `print`, x5 `n..MAX`; the `step 1` form, probe m1, is the same).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/ProgressionLoopHeader.kt:ProgressionLoopHeader.buildLoop
#[allow(clippy::too_many_arguments)]
pub(super) fn ascending_max_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    progression: &Progression<'_, 'a>,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    let Some(first) = progression.first else {
        return Err(
            "a for loop over this progression is not lowered yet (row 15r45a6b)".to_owned(),
        );
    };
    code.line_mark_again(line);
    let scope = code.open_scope();
    if expression(code, facades, first)? != "I" {
        return Err(
            "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                .to_owned(),
        );
    }
    let counter = code.next_slot();
    code.store("I", counter);
    let after_init = code.here();
    name_inline_local(code, variable);
    code.declare(variable, "I", after_init, false);
    let finish = code.new_label();
    let increment = code.new_label();
    if elem_constant_in(first, facades, "I").is_none() {
        code.load("I", counter);
        code.push_int(i32::MAX);
        compare_and_jump(code, "I", op::IF_ICMPGT, finish);
    }
    let body_start = code.here();
    code.set_loop(loop_key, increment, finish);
    branch(code, facades, body)?;
    code.mark(increment);
    code.line_mark_again(line);
    code.load("I", counter);
    code.push_int(i32::MAX);
    compare_and_jump(code, "I", op::IF_ICMPEQ, finish);
    step_counter(code, "I", counter, 1);
    code.insn(Insn::Jump(op::GOTO, body_start));
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// `a..b step s` on `Int` with a constant `a`, a local `b` and a local `s` (`Kind::StepBy`). kotlinc's `StepHandler` checks
/// the step first (`if (s > 0) goto ok; throw IllegalArgumentException("Step must be positive, was: " + s + ".")`), then the
/// counter is `a`, the last is `getProgressionLastElement(a, b, s)` in a temporary, and the loop is the loop-variable form:
/// the guard `counter > last` at the head, the tail `counter == last` before the step, which is `iload; iload s; iadd`
/// (no `iinc` for a non-constant step). Derived from kotlinc output (probe t1, `for (i in 0..n step s)`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
#[allow(clippy::too_many_arguments)]
pub(super) fn step_by_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    progression: &Progression<'_, 'a>,
    step: &Expr<'a>,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    let (Some(first), Bound::Expr(end)) = (progression.first, &progression.last) else {
        return Err("`step` with a non-constant step is not lowered yet (row 15r45b1)".to_owned());
    };
    code.line_mark_again(line);
    let scope = code.open_scope();
    if descriptor(&step.ty())? != "I" {
        return Err(
            "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                .to_owned(),
        );
    }
    // A last that is not a local or a constant (`0..n * 2 step k`) is computed into a temporary before the step check,
    // as kotlinc's `StepHandler` stores `nestedLast` first (derived from kotlinc output, probe p2: `iload_0; iconst_2;
    // imul; istore_2`, then `iload_1; ifgt`).
    let end_slot = if stable_bound(facades, end) {
        None
    } else {
        let slot = code.temporary("I");
        if expression(code, facades, end)? != "I" {
            return Err(
                "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                    .to_owned(),
            );
        }
        code.store("I", slot);
        Some(slot)
    };
    let ok = code.new_label();
    expression(code, facades, step)?;
    code.insn(Insn::Jump(op::IFGT, ok));
    code.insn(Insn::Type(
        op::NEW,
        "java/lang/IllegalArgumentException".to_owned(),
    ));
    code.op(op::DUP);
    code.insn(Insn::Type(op::NEW, "java/lang/StringBuilder".to_owned()));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        "java/lang/StringBuilder".to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    code.insn(Insn::Ldc(Constant::String(
        "Step must be positive, was: ".to_owned(),
    )));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/StringBuilder".to_owned(),
        "append".to_owned(),
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;".to_owned(),
        false,
    ));
    expression(code, facades, step)?;
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/StringBuilder".to_owned(),
        "append".to_owned(),
        "(I)Ljava/lang/StringBuilder;".to_owned(),
        false,
    ));
    code.push_int(i32::from(b'.'));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/StringBuilder".to_owned(),
        "append".to_owned(),
        "(C)Ljava/lang/StringBuilder;".to_owned(),
        false,
    ));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/StringBuilder".to_owned(),
        "toString".to_owned(),
        "()Ljava/lang/String;".to_owned(),
        false,
    ));
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        "java/lang/IllegalArgumentException".to_owned(),
        "<init>".to_owned(),
        "(Ljava/lang/String;)V".to_owned(),
        false,
    ));
    code.op(op::ATHROW);
    code.mark(ok);
    if expression(code, facades, first)? != "I" {
        return Err(
            "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                .to_owned(),
        );
    }
    let counter = code.next_slot();
    code.store("I", counter);
    let after_init = code.here();
    name_inline_local(code, variable);
    code.declare(variable, "I", after_init, false);
    let last = code.temporary("I");
    expression(code, facades, first)?;
    match end_slot {
        Some(slot) => code.load("I", slot),
        None => {
            if expression(code, facades, end)? != "I" {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                        .to_owned(),
                );
            }
        }
    }
    expression(code, facades, step)?;
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/internal/ProgressionUtilKt".to_owned(),
        "getProgressionLastElement".to_owned(),
        "(III)I".to_owned(),
        false,
    ));
    code.store("I", last);
    let finish = code.new_label();
    let increment = code.new_label();
    code.load("I", counter);
    code.load("I", last);
    compare_and_jump(code, "I", op::IF_ICMPGT, finish);
    let body_start = code.here();
    code.set_loop(loop_key, increment, finish);
    branch(code, facades, body)?;
    code.mark(increment);
    code.line_mark_again(line);
    code.load("I", counter);
    code.load("I", last);
    compare_and_jump(code, "I", op::IF_ICMPEQ, finish);
    code.load("I", counter);
    expression(code, facades, step)?;
    code.op(op::IADD);
    code.store("I", counter);
    code.insn(Insn::Jump(op::GOTO, body_start));
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// `(k..n step c).reversed()` on `Int` with a local `k`: the counter is `getProgressionLastElement(k, n, c)`, the
/// loop variable is the counter itself (no copy), the guard `k > counter` is at the head, and the tail is
/// `counter == k` before the step of `-c`. Derived from kotlinc output (probe q4, `(k..n step 2).reversed()`:
/// `iload_1; iload_0; iconst_2; invokestatic; istore_2; iload_1; iload_2; if_icmpgt; ...; iinc 2, -2`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/ProgressionLoopHeader.kt:ProgressionLoopHeader.buildLoop
#[allow(clippy::too_many_arguments)]
/// `(a downTo b step c).reversed()` (`Kind::ReversedDownStep(c)`, `c` positive, `a` and `b` locals or constants): kotlinc's
/// reversed header of a `downTo` with a step. The counter starts at `getProgressionLastElement(a, b, -c)`, the last element
/// of the nested progression; the step `c` is `-(-c)` in a temporary (`bipush -c; ineg; istore`), stored after the counter.
/// The loop is the loop-variable form ascending to `a`: the head exits when `counter > a`, the tail when `counter == a`
/// before the step, and the step is `counter + step` (`iload; iload; iadd; istore`, `i2c` for `Char`, `ladd` for `Long`,
/// not `iinc`). The loop variable is the counter. Derived from kotlinc output (probes k1, k2 with a local `a`, k3, k5).
pub(super) fn reversed_down_step_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    progression: &Progression<'_, 'a>,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    let Kind::ReversedDownStep(by) = progression.kind else {
        unreachable!("matched by the caller")
    };
    let elem = progression.elem;
    let (Some(end), Bound::Expr(start)) = (progression.first, &progression.last) else {
        return Err(
            "a for loop over a reversed `step` of a downTo is not lowered yet (row 15r45a1a2c1)"
                .to_owned(),
        );
    };
    // The counter is a call's result, so the line is marked again as for `reversed_step_loop` (probe k1 after a `print`).
    code.line_mark_again(line);
    let scope = code.open_scope();
    if expression(code, facades, start)? != elem || expression(code, facades, end)? != elem {
        return Err(
            "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                .to_owned(),
        );
    }
    // `getProgressionLastElement(a, b, -c)`: the nested step is negative (`downTo`).
    push_elem(code, elem, -by);
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/internal/ProgressionUtilKt".to_owned(),
        "getProgressionLastElement".to_owned(),
        if elem == "J" { "(JJJ)J" } else { "(III)I" }.to_owned(),
        false,
    ));
    if elem == "C" {
        code.op(op::I2C);
    }
    let counter = code.temporary(elem);
    code.store(elem, counter);
    // The loop variable is the counter, in scope from its store (kotlinc's `LocalVariableTable` starts before the step).
    let after_init = code.here();
    name_inline_local(code, variable);
    code.declare_at(variable, elem, counter, after_init);
    // The step `-(-c)` in a temporary, after the counter.
    push_elem(code, elem, -by);
    code.op(if elem == "J" { op::LNEG } else { op::INEG });
    let step = code.temporary(elem);
    code.store(elem, step);
    let finish = code.new_label();
    let increment = code.new_label();
    // The head: `counter > a` exits.
    code.load(elem, counter);
    expression(code, facades, start)?;
    compare_and_jump(code, elem, op::IF_ICMPGT, finish);
    let body_start = code.here();
    code.set_loop(loop_key, increment, finish);
    branch(code, facades, body)?;
    code.mark(increment);
    code.line_mark_again(line);
    // The tail: `counter == a` exits, otherwise the counter steps and the body runs again.
    code.load(elem, counter);
    expression(code, facades, start)?;
    compare_and_jump(code, elem, op::IF_ICMPEQ, finish);
    code.load(elem, counter);
    code.load(elem, step);
    code.op(if elem == "J" { op::LADD } else { op::IADD });
    if elem == "C" {
        code.op(op::I2C);
    }
    code.store(elem, counter);
    code.insn(Insn::Jump(op::GOTO, body_start));
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

pub(super) fn reversed_step_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    progression: &Progression<'_, 'a>,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    let Kind::ReversedStep(step) = progression.kind else {
        return Err(
            "a for loop over this reversed step is not lowered yet (row 15r45a1a2a1)".to_owned(),
        );
    };
    let (Some(end), Bound::Expr(start)) = (progression.first, &progression.last) else {
        return Err(
            "a for loop over a reversed `step` progression is not lowered yet (row 15r45a1a2a1)"
                .to_owned(),
        );
    };
    // The reversed last is read at the head and the tail: in place when a local or a constant, else from its temporary.
    if descriptor(&start.ty())? != "I" {
        return Err("a for loop over a reversed `step` progression whose first element is not a local or a constant is not lowered yet (row 15r45a1a2a1)".to_owned());
    }
    // The counter is a call's result, so the line is marked as `markLineNumber` does (after an inline `print`, probe r4).
    code.line_mark_again(line);
    let scope = code.open_scope();
    // A non-stable reversed last (`(f()..n step 2).reversed()`) is stored in a temporary before the bound and the
    // counter (probe r1: `invokestatic f2; istore_1`, then `iload_0; iconst_2; getProgressionLastElement; istore_2`).
    let stored = if stable_bound(facades, start) {
        None
    } else {
        let slot = code.temporary("I");
        if expression(code, facades, start)? != "I" {
            return Err(
                "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                    .to_owned(),
            );
        }
        code.store("I", slot);
        Some(slot)
    };
    let load_start = |code: &mut Code<'a>| -> Result<(), String> {
        match stored {
            Some(slot) => {
                code.load("I", slot);
                Ok(())
            }
            None => expression(code, facades, start).map(|_| ()),
        }
    };
    load_start(code)?;
    if expression(code, facades, end)? != "I" {
        return Err(
            "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                .to_owned(),
        );
    }
    code.push_int(step);
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/internal/ProgressionUtilKt".to_owned(),
        "getProgressionLastElement".to_owned(),
        "(III)I".to_owned(),
        false,
    ));
    let counter = code.next_slot();
    code.store("I", counter);
    let after_init = code.here();
    name_inline_local(code, variable);
    code.declare(variable, "I", after_init, false);
    let finish = code.new_label();
    let increment = code.new_label();
    // The head: `start > counter` exits.
    load_start(code)?;
    code.load("I", counter);
    compare_and_jump(code, "I", op::IF_ICMPGT, finish);
    let body_start = code.here();
    code.set_loop(loop_key, increment, finish);
    branch(code, facades, body)?;
    code.mark(increment);
    code.line_mark_again(line);
    // The tail: `counter == start` exits, otherwise the counter steps by `-step` and the body runs again.
    code.load("I", counter);
    load_start(code)?;
    compare_and_jump(code, "I", op::IF_ICMPEQ, finish);
    step_counter(code, "I", counter, -step);
    code.insn(Insn::Jump(op::GOTO, body_start));
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// A progression's counted loop, as kotlinc compiles it. The loop variable is the counter. A bound that
/// is a constant is tested at the head (`k < last + 1`, `k < 10`); otherwise the test is at the head and
/// again before the increment, so the loop does not overflow at the end of the range.
#[allow(clippy::too_many_arguments)]
pub(super) fn progression_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    progression: &Progression<'_, 'a>,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    if let Some(ValueSource::StepBelowOne(by)) = progression.value {
        // The throw is the loop's first statement; the nested first and last are constants or locals, read nowhere.
        if code.after_call_statement {
            code.line_again(line);
        } else {
            code.line(line);
        }
        code.insn(Insn::Type(
            op::NEW,
            "java/lang/IllegalArgumentException".to_owned(),
        ));
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(format!(
            "Step must be positive, was: {by}."
        ))));
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            "java/lang/IllegalArgumentException".to_owned(),
            "<init>".to_owned(),
            "(Ljava/lang/String;)V".to_owned(),
            false,
        ));
        code.op(op::ATHROW);
        return Ok(());
    }
    if let Some(ValueSource::StepBy(step)) = progression.value {
        return step_by_loop(
            code,
            facades,
            loop_key,
            variable,
            progression,
            step,
            body,
            line,
        );
    }
    if let Kind::Value { range } = progression.kind {
        return value_loop(
            code,
            facades,
            loop_key,
            variable,
            progression,
            range,
            body,
            line,
        );
    }
    // `Int.MAX_VALUE` as the last of a `..` (`canOverflow`): the loop-variable form, `ascending_max_loop`.
    if progression.elem == "I"
        && progression.value.is_none()
        && ascending_to_max(progression, facades)
    {
        return ascending_max_loop(code, facades, loop_key, variable, progression, body, line);
    }
    // `Int.MIN_VALUE` as the reversed last can overflow (`canOverflow`), so the loop is the loop-variable form.
    if let Kind::Reversed(last) = progression.kind
        && last == i32::MIN
    {
        return reversed_min_loop(code, facades, loop_key, variable, progression, body, line);
    }
    if let Kind::Reversed(last) | Kind::Inclusive(last) = progression.kind {
        return counted_inclusive_loop(
            code,
            facades,
            loop_key,
            variable,
            progression,
            last,
            body,
            line,
        );
    }
    if let Kind::ReversedDownStep(_) = progression.kind {
        return reversed_down_step_loop(code, facades, loop_key, variable, progression, body, line);
    }
    if let Kind::ReversedStep(step) = progression.kind {
        // A constant `a` of `(a..b step c).reversed()` is the reversed last: the counted loop with its guard, unless
        // `canOverflow` (`a < Int.MIN_VALUE + c`, as `(MIN..b step c).reversed()`): then the loop-variable form
        // (`reversed_step_loop`, derived from kotlinc output, probe w2 `j4`). A `Char` or `Long` one is always the counted loop
        // (probes k4, k6: no `canOverflow` form measured).
        if let Bound::Expr(start) = &progression.last
            && let Some(last) = elem_constant_in(start, facades, progression.elem)
            && (progression.elem != "I" || i64::from(last) >= i64::from(i32::MIN) + i64::from(step))
        {
            return counted_inclusive_loop(
                code,
                facades,
                loop_key,
                variable,
                progression,
                last,
                body,
                line,
            );
        }
        if let Some(end) = progression.first
            && !stable_bound(facades, end)
        {
            return Err(
                "a for loop over a reversed `step` progression whose bound is not a local or a constant is not lowered yet (row 15r45a1a2a1)"
                    .to_owned(),
            );
        }
        return reversed_step_loop(code, facades, loop_key, variable, progression, body, line);
    }
    // A loop after a call on its line writes the line again, as kotlinc does; after a declaration or an
    // assignment on its line it does not (derived from kotlinc output: probes `f4`, `f8`, `g1`, `h1`).
    if code.after_call_statement {
        code.line_again(line);
    } else {
        code.line(line);
    }
    let scope = code.open_scope();
    let elem = progression.elem;
    let kind = progression.kind;
    // A bound that is not a local or a constant is stored in a temporary before the counter (`Bound::Early`).
    let early = match &progression.last {
        Bound::Early(expr) => {
            let Operand::Slot(slot) = bound_operand(code, facades, &Bound::Expr(expr), None, elem)?
            else {
                // Not reached from user input: a bound that is not a constant is a slot, or stored early above (`Bound::Early`).
                unreachable!("a non-constant bound is a slot")
            };
            Some(slot)
        }
        _ => None,
    };
    // A `Long` progression takes an `Int` bound (converted with `i2l` where the bound is computed).
    if let Bound::Expr(last) = &progression.last
        && descriptor(&last.ty())? != elem
        && !(elem == "J" && descriptor(&last.ty())? == "I")
    {
        return Err(
            "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                .to_owned(),
        );
    }
    // The constant bound: a `Char` literal, or an `Int` constant (`0 until 10`, `0..9`).
    let constant = match &progression.last {
        Bound::Expr(last) => match (elem, last) {
            (
                "C",
                Expr::Const {
                    value: kt_front::fir::Constant::Char(c),
                    ..
                },
            ) => Some(i32::from(*c)),
            ("I", _) => constant_int_in(last, Some(facades)),
            // `n downTo 0L`: the constant last of a descending `Long` is tested at the head (probe g5).
            // `n downTo 0L`, `0L until 10L`, `0L..10L`: a constant `Long` last is tested at the head (probes g5, w1, w3).
            ("J", _) if matches!(kind, Kind::Down | Kind::Up | Kind::Until) => {
                elem_constant_in(last, facades, "J")
            }
            _ => None,
        },
        Bound::Size { .. } | Bound::Early(_) => None,
    };
    // Shapes measured from kotlinc only: refused otherwise (rows 15r45b, 15r45c).
    let unmeasured = match (elem, kind) {
        // `'a'..n` and `'a' until n` with a local last: the guarded loop with the bound in a slot (probes d7, d8).
        ("C", Kind::Up | Kind::Until) => false,
        // `'e' downTo 'a'`: the constant last is tested at the head (`bipush 96; iload_0; if_icmpge`).
        // A non-stable reversed `start` is `Bound::Early` (`(f()..'e').reversed()`, probe v1).
        ("C", Kind::Down) => {
            constant.is_none()
                && !matches!(&progression.last, Bound::Expr(last) if matches!(last, Expr::GetLocal { .. }))
                && !matches!(&progression.last, Bound::Early(_))
        }
        // `'a'..'e' step 2`: constant first and last (`progression`), ascending.
        ("C", Kind::Step(by)) => {
            by == 0
                || !matches!(&progression.last, Bound::Expr(last) if matches!(last, Expr::GetLocal { .. }) || constant.is_some())
                || !progression
                    .first
                    .is_some_and(|first| elem_constant_in(first, facades, "C").is_some())
        }
        ("C", _) => true,
        // `10L downTo 0L step 3`: descending with a constant last (`progression`).
        // `1L..5L step 2`: an ascending `Long` with a constant first and last (probe c5, `getProgressionLastElement(JJJ)J`).
        ("J", Kind::Step(by)) if by > 0 => {
            !(progression
                .first
                .is_some_and(|first| elem_constant_in(first, facades, "J").is_some())
                && matches!(&progression.last, Bound::Expr(last) if stable_last_bound(facades, last, "J")))
        }
        ("J", Kind::Step(by)) => {
            by >= 0
                || !matches!(&progression.last, Bound::Expr(last) if elem_constant_in(last, facades, "J").is_some())
        }
        // `n downTo 0L` (a constant last, probe g5) and `n downTo k` (a local, probe g9).
        ("J", Kind::Down) => {
            !matches!(&progression.last, Bound::Expr(last) if matches!(last, Expr::GetLocal { .. }) || elem_constant_in(last, facades, "J").is_some())
                && !matches!(&progression.last, Bound::Early(_))
        }
        _ => false,
    };
    if unmeasured {
        return Err(
            "a for loop over this Char or Long progression is not lowered yet (row 15r45c1)"
                .to_owned(),
        );
    }
    // The counter is the first element (`0` for `indices`), stored in the variable's slot.
    match progression.first {
        Some(first) => {
            if expression(code, facades, first)? != elem {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                        .to_owned(),
                );
            }
        }
        None => code.push_int(0),
    }
    let counter = code.next_slot();
    code.store(elem, counter);
    let after_init = code.here();
    name_inline_local(code, variable);
    code.declare(variable, elem, after_init, false);
    let finish = code.new_label();
    let increment = code.new_label();
    // `until`, `Size`, and `..` or `downTo` with a constant bound test at the head only.
    let head_test = match kind {
        Kind::Until => true,
        Kind::Up | Kind::Down => constant.is_some(),
        Kind::Step(_)
        | Kind::Value { .. }
        | Kind::Reversed(_)
        | Kind::Inclusive(_)
        | Kind::StepBy
        | Kind::ReversedStep(_)
        | Kind::ReversedDownStep(_) => false,
    };
    if head_test {
        let operand = bound_operand(code, facades, &progression.last, constant, elem)?;
        code.set_loop(loop_key, increment, finish);
        let head = code.here();
        match (kind, operand) {
            (Kind::Down, Operand::Const(last)) => {
                // `last - 1 < k`, as kotlinc tests a constant bound of `downTo` (`ldc2_w; lload; lcmp; ifge` for `Long`).
                if elem == "J" {
                    push_constant(code, &Constant::Long(i64::from(last) - 1), "J");
                } else {
                    code.push_int(last - 1);
                }
                code.load(elem, counter);
                compare_and_jump(code, elem, op::IF_ICMPGE, finish);
            }
            (_, Operand::Const(last)) => {
                let bound = if kind == Kind::Up { last + 1 } else { last };
                code.load(elem, counter);
                if elem == "J" {
                    push_constant(code, &Constant::Long(i64::from(bound)), "J");
                } else {
                    code.push_int(bound);
                }
                compare_and_jump(code, elem, op::IF_ICMPGE, finish);
            }
            (_, Operand::Slot(bound)) => {
                code.load(elem, counter);
                code.load(elem, bound);
                compare_and_jump(code, elem, op::IF_ICMPGE, finish);
            }
            (_, Operand::Captured(id)) => {
                code.load(elem, counter);
                crate::code::load_capture(code, id)?;
                compare_and_jump(code, elem, op::IF_ICMPGE, finish);
            }
        }
        branch(code, facades, body)?;
        code.mark(increment);
        code.line_mark_again(line);
        step_counter(code, elem, counter, if kind == Kind::Down { -1 } else { 1 });
        code.insn(Insn::Jump(op::GOTO, head));
    } else {
        // The bound is tested at the head and again before the increment. A step's bound is kotlinc's
        // `getProgressionLastElement(first, last, step)`, a temporary.
        let (bound, by) = match kind {
            Kind::Step(step) => {
                let Some(first) = progression.first else {
                    return Err(
                        "`step` of this progression is not lowered yet (row 15r45b1)".to_owned(),
                    );
                };
                expression(code, facades, first)?;
                match (early, &progression.last) {
                    // The early bound is read from its temporary (`n downTo n - 5 step 2`).
                    (Some(slot), _) => code.load("I", slot),
                    (None, Bound::Expr(last)) => {
                        if expression(code, facades, last)? != elem {
                            return Err("a for loop over a progression of another type is not lowered yet (row 15r45c1)".to_owned());
                        }
                    }
                    _ => {
                        return Err(
                            "`step` of this progression is not lowered yet (row 15r45b1)"
                                .to_owned(),
                        );
                    }
                }
                // A `Long` step is a `long` argument of `(JJJ)J`; a `Char` result is narrowed with `i2c`.
                // Derived from kotlinc output (fixtures whenchar15u34 and forrevchar15r45a1a3).
                let bound_type = if elem == "J" { "J" } else { "I" };
                if elem == "J" {
                    push_constant(code, &Constant::Long(i64::from(step)), "J");
                } else {
                    code.push_int(step);
                }
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/internal/ProgressionUtilKt".to_owned(),
                    "getProgressionLastElement".to_owned(),
                    if elem == "J" { "(JJJ)J" } else { "(III)I" }.to_owned(),
                    false,
                ));
                if elem == "C" {
                    code.op(op::I2C);
                }
                let slot = code.temporary(bound_type);
                code.store(bound_type, slot);
                (Operand::Slot(slot), step)
            }
            _ => {
                let bound = match early {
                    Some(slot) => Operand::Slot(slot),
                    None => bound_operand(code, facades, &progression.last, None, elem)?,
                };
                (bound, if kind == Kind::Down { -1 } else { 1 })
            }
        };
        // `downTo` tests `bound > k` at the head; the others `k > bound`.
        if kind == Kind::Down || matches!(kind, Kind::Step(by) if by < 0) {
            load_bound(code, elem, &bound)?;
            code.load(elem, counter);
        } else {
            code.load(elem, counter);
            load_bound(code, elem, &bound)?;
        }
        compare_and_jump(code, elem, op::IF_ICMPGT, finish);
        let body_start = code.here();
        code.set_loop(loop_key, increment, finish);
        branch(code, facades, body)?;
        code.mark(increment);
        code.line_mark_again(line);
        code.load(elem, counter);
        load_bound(code, elem, &bound)?;
        compare_and_jump(code, elem, op::IF_ICMPEQ, finish);
        step_counter(code, elem, counter, by);
        code.insn(Insn::Jump(op::GOTO, body_start));
    }
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// Pushes a progression bound for the non-head-test loop: a slot is read from its local, a captured
/// bound is read from the capture (a field of the state machine or lambda), as kotlinc reads
/// `getfield` at each comparison (fixture seqgen15u35f2h3).
fn load_bound(code: &mut Code<'_>, elem: &str, bound: &Operand) -> Result<(), String> {
    match *bound {
        Operand::Slot(slot) => code.load(elem, slot),
        Operand::Captured(id) => {
            crate::code::load_capture(code, id)?;
        }
        Operand::Const(_) => {
            return Err("a constant bound of a non-head-test loop is not lowered yet".to_owned());
        }
    }
    Ok(())
}

/// The cast of an element that `next()` returns, to the loop variable's type: a primitive is unboxed
/// from its wrapper's supertype `Number` (or `Character`, `Boolean`), a reference is checked.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
pub(super) fn element_cast(code: &mut Code<'_>, element_descriptor: &str) -> Result<(), String> {
    match element_descriptor {
        "Ljava/lang/Object;" => {}
        "I" | "J" | "D" | "F" | "S" | "B" => {
            let (method, unboxed) = match element_descriptor {
                "I" => ("intValue", "I"),
                "J" => ("longValue", "J"),
                "F" => ("floatValue", "F"),
                "S" => ("shortValue", "S"),
                "B" => ("byteValue", "B"),
                _ => ("doubleValue", "D"),
            };
            code.insn(Insn::Type(op::CHECKCAST, "java/lang/Number".to_owned()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/Number".to_owned(),
                method.to_owned(),
                format!("(){unboxed}"),
                false,
            ));
        }
        "C" => {
            code.insn(Insn::Type(op::CHECKCAST, "java/lang/Character".to_owned()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/Character".to_owned(),
                "charValue".to_owned(),
                "()C".to_owned(),
                false,
            ));
        }
        "Z" => {
            code.insn(Insn::Type(op::CHECKCAST, "java/lang/Boolean".to_owned()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/Boolean".to_owned(),
                "booleanValue".to_owned(),
                "()Z".to_owned(),
                false,
            ));
        }
        other if other.starts_with('L') => {
            code.insn(Insn::Type(
                op::CHECKCAST,
                other[1..other.len() - 1].to_owned(),
            ));
        }
        other => {
            return Err(format!(
                "a for loop over an element of {other} is not lowered yet (row 15r45d)"
            ));
        }
    }
    Ok(())
}

/// The receiver of `withIndex()` in a `for ((i, v) in list.withIndex())` that kotlinc lowers to an index
/// loop: a `List`, `Set` or `Iterable` receiver and destructured components, named or `_` (`WithIndexHandler`,
/// `WithIndexLoopHeader`), or only `_` (`discard`, `(_, _)`). `iterable` is the call; `destructured` its components.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/WithIndexHandler.kt:WithIndexHandler
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/ForLoopsLowering.kt:visitBlock
pub(super) fn with_index_receiver<'a, 'b>(
    iterable: &'b Expr<'a>,
    destructured: &[(LocalId, Expr<'a>)],
    discard: bool,
) -> Option<&'b Expr<'a>> {
    let Expr::Call {
        function,
        extension: Some(receiver),
        args,
        ..
    } = iterable
    else {
        return None;
    };
    let from_collections = matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.collections");
    if function.name != "withIndex"
        || !from_collections
        || !args.is_empty()
        || (destructured.is_empty() && !discard)
        || !matches!(
            descriptor(&receiver.ty()).ok()?.as_str(),
            "Ljava/util/List;" | "Ljava/util/Set;" | "Ljava/lang/Iterable;"
        )
    {
        return None;
    }
    Some(receiver)
}

/// `for ((i, v) in list.withIndex())` over a `List` or a `Set`, as kotlinc lowers it: the underlying iterator is
/// cast to `Iterable`, the index is a counter, `i` is a copy of it before the counter is incremented,
/// and `v` is the element. The variables end with the loop.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/WithIndexLoopHeader.kt:initializeIteration
// Derived from kotlinc output for the component variables' scope and slots (`indexed` in fixture fordestr15u11).
pub(super) fn with_index_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    receiver: &Expr<'a>,
    destructured: &[(LocalId, Expr<'a>)],
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    // Both components are needed: `component1` is the index, `component2` the element.
    let mut index_component = None;
    let mut element_component = None;
    for (id, call) in destructured {
        let Expr::Call { function, .. } = call else {
            return Err(
                "this destructuring of a withIndex loop is not lowered yet (row 15u11a)".to_owned(),
            );
        };
        match function.name.as_str() {
            "component1" => index_component = Some((*id, call)),
            "component2" => element_component = Some((*id, call)),
            _ => {
                return Err(
                    "this destructuring of a withIndex loop is not lowered yet (row 15u11a)"
                        .to_owned(),
                );
            }
        }
    }
    code.line(line);
    let scope = code.open_scope();
    let iterator = code.temporary("Ljava/util/Iterator;");
    let receiver_descriptor = expression(code, facades, receiver)?;
    // A `List` or `Set` receiver is cast to `Iterable` first; an `Iterable` receiver is not (derived from kotlinc
    // output, probes `ls`, `se` and `itr` of `withidx15u11d2`).
    if receiver_descriptor == "Ljava/util/List;" || receiver_descriptor == "Ljava/util/Set;" {
        code.insn(Insn::Type(op::CHECKCAST, "java/lang/Iterable".to_owned()));
    } else if receiver_descriptor != "Ljava/lang/Iterable;" {
        return Err(
            "a withIndex loop over an iterable of another type is not lowered yet (row 15u11a)"
                .to_owned(),
        );
    }
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "java/lang/Iterable".to_owned(),
        "iterator".to_owned(),
        "()Ljava/util/Iterator;".to_owned(),
        true,
    ));
    code.store("Ljava/util/Iterator;", iterator);
    code.free_temporaries(iterator + 1);
    let index = code.temporary("I");
    code.push_int(0);
    code.store("I", index);
    let finish = code.new_label();
    let head = code.here();
    code.set_loop(loop_key, head, finish);
    code.load("Ljava/util/Iterator;", iterator);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Iterator".to_owned(),
        "hasNext".to_owned(),
        "()Z".to_owned(),
        true,
    ));
    code.insn(Insn::Jump(op::IFEQ, finish));
    // `val i = index` (when `i` is named), then `index++`.
    if let Some((index_id, index_call)) = index_component {
        code.load("I", index);
        let index_descriptor = descriptor(&index_call.ty())?;
        let slot = code.next_slot();
        code.store(&index_descriptor, slot);
        let start = code.here();
        code.declare(index_id, &index_descriptor, start, false);
    }
    code.load("I", index);
    code.push_int(1);
    code.op(op::IADD);
    code.store("I", index);
    // `val v = iterator.next()`, cast to the element's type; a `_` element is popped (`(i, _)`).
    code.load("Ljava/util/Iterator;", iterator);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Iterator".to_owned(),
        "next".to_owned(),
        "()Ljava/lang/Object;".to_owned(),
        true,
    ));
    if let Some((element_id, element_call)) = element_component {
        let element_descriptor = descriptor(&element_call.ty())?;
        element_cast(code, &element_descriptor)?;
        let slot = code.next_slot();
        code.store(&element_descriptor, slot);
        let start = code.here();
        code.declare(element_id, &element_descriptor, start, false);
    } else {
        code.op(op::POP);
    }
    branch(code, facades, body)?;
    code.insn(Insn::Jump(op::GOTO, head));
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// The receiver of `withIndex()` in a `for ((i, v) in (a..b).withIndex())`: an `Int` progression, `..` or `until`,
/// with a constant last (not `Int.MAX_VALUE` for `..`, which `canOverflow`) or a non-constant one, and destructured components. `None` for other
/// iterables, which keep their own loop (or refusal).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/WithIndexHandler.kt:matchIterable
pub(super) fn with_index_progression_shape(
    iterable: &Expr<'_>,
    progression: &Progression<'_, '_>,
    destructured: &[(LocalId, Expr<'_>)],
    discard: bool,
    facades: &Module<'_>,
) -> bool {
    let Expr::Call {
        function,
        extension: Some(_),
        args,
        ..
    } = iterable
    else {
        return false;
    };
    let from_collections = matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.collections");
    if function.name != "withIndex" || !from_collections || !args.is_empty() || discard {
        return false;
    }
    let Bound::Expr(last) = &progression.last else {
        return false;
    };
    let Some(first) = progression.first else {
        return false;
    };
    if progression.elem != "I" || progression.value.is_some() || destructured.is_empty() {
        return false;
    }
    match constant_int_in(last, Some(facades)) {
        Some(last) => match progression.kind {
            Kind::Up => last != i32::MAX,
            Kind::Until => true,
            Kind::Down => last != i32::MIN,
            // `first..last step c` and `first downTo last step c`: the last element is `getProgressionLastElement`,
            // which cannot overflow, so any constant last is accepted. A first is read again, as in `progression_loop`,
            // so it is a constant or a local.
            Kind::Step(by) => by != 0 && stable_bound(facades, first),
            _ => false,
        },
        // A non-constant last: a `val` or a parameter is read in place, any other value (a `var`, `n..n + 2` (probe `nc`),
        // `0 until list.size`) is stored in a temporary after the counter (probes `vs`, `vd`, `vu`, `sz`). The order and the
        // stepped or unstepped test follow kotlinc's output; see `with_index_progression_loop`.
        // A stepped non-constant last (row 15u11a3bba): the last is read before the counter, as in the plain loop (probe `pv`),
        // then `getProgressionLastElement(first, last, step)` is the bound.
        None => match progression.kind {
            Kind::Up | Kind::Down | Kind::Until => stable_bound(facades, first),
            Kind::Step(by) => by != 0 && stable_bound(facades, first),
            _ => false,
        },
    }
}

/// `for ((i, v) in (a..b).withIndex())` over an `Int` progression with a constant last, as kotlinc lowers it: the
/// progression's counter is the induction variable (a temporary, slot 0), the index a second temporary from 0 (slot 1).
/// At the start of each iteration `i` is a copy of the index (slot 2), the index steps with `iload; iconst_1; iadd;
/// istore`, and `v` is a copy of the counter (slot 3). The counter steps with `iinc` at the end. Derived from kotlinc
/// output (probe `range` at `target/probe-15u11a3/range.kt`, `(3..5)` and `(3 until 6)`: `iconst_3; istore_0;
/// iconst_0; istore_1; iload_0; bipush 6; if_icmpge`). A `_` component declares no copy (row 15u11a3a, probes in `target/probe-15u11a3a/`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/WithIndexLoopHeader.kt:initializeIteration
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/ProgressionLoopHeader.kt:ProgressionLoopHeader.buildLoop
#[allow(clippy::too_many_arguments)]
pub(super) fn with_index_progression_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    progression: &Progression<'_, 'a>,
    destructured: &[(LocalId, Expr<'a>)],
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    let mut index_component = None;
    let mut element_component = None;
    for (id, call) in destructured {
        let Expr::Call { function, .. } = call else {
            return Err(
                "this destructuring of a withIndex loop is not lowered yet (row 15u11a)".to_owned(),
            );
        };
        match function.name.as_str() {
            "component1" => index_component = Some(*id),
            "component2" => element_component = Some(*id),
            _ => {
                return Err(
                    "this destructuring of a withIndex loop is not lowered yet (row 15u11a)"
                        .to_owned(),
                );
            }
        }
    }
    // A `_` component declares no local: `(i, _)` has no element copy, `(_, v)` no index copy (probes `ia`, `v`).
    // Only `_` components of one destructuring are reached here (`discard` is refused by the shape check).
    if index_component.is_none() && element_component.is_none() {
        return Err(
            "a destructured withIndex loop with only `_` components is not lowered yet (row 15u11d2a)"
                .to_owned(),
        );
    }
    let (index_id, element_id) = (index_component, element_component);
    let Bound::Expr(last_expr) = &progression.last else {
        unreachable!("a last is checked by with_index_progression_shape")
    };
    let constant_last = constant_int_in(last_expr, Some(facades));
    // `downTo` tests `last - 1 >= counter` at the head (`iconst_2; iload_0; if_icmpge`), the others `counter >= bound`.
    // A non-constant last is read at the head of each iteration: `Up` and `Down` step with it (`(0, step)`, unused).
    let (bound, step) = match (progression.kind, constant_last) {
        (Kind::Up, Some(last)) => (last + 1, 1),
        (Kind::Until, Some(last)) => (last, 1),
        (Kind::Step(by), Some(last)) => (last, by),
        (Kind::Down, Some(last)) => (last - 1, -1),
        (Kind::Up | Kind::Until, None) => (0, 1),
        (Kind::Down, None) => (0, -1),
        (Kind::Step(by), None) => (0, by),
        _ => unreachable!("a last is checked by with_index_progression_shape"),
    };
    let Some(first) = progression.first else {
        unreachable!("a first is checked by with_index_progression_shape")
    };
    code.line(line);
    let scope = code.open_scope();
    // A stepped non-constant last is read before the counter, as the plain `for (v in n..m step c)` does (probes `pv`,
    // `wiExpr` in `target/probe-15u11a3bba`): a `val` or a parameter is read in place, any other value is a temporary.
    // Derived from kotlinc output (`-Xno-optimize`: `iload_1; istore_2` for a `var`, then `iload_0; istore_3` for the counter).
    let stepped_last = match (progression.kind, constant_last, last_expr) {
        (Kind::Step(_), None, Expr::GetLocal { id, ty, .. })
            if !code.var_locals.contains(id)
                && !code.shared_locals.contains(id)
                && descriptor(ty).is_ok_and(|d| d == "I") =>
        {
            Some(code.slot_of(*id)?.0)
        }
        (Kind::Step(_), None, other) => {
            if expression(code, facades, other)? != "I" {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c1)".to_owned(),
                );
            }
            let slot = code.temporary("I");
            code.store("I", slot);
            Some(slot)
        }
        _ => None,
    };
    if expression(code, facades, first)? != "I" {
        return Err(
            "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                .to_owned(),
        );
    }
    let counter = code.temporary("I");
    code.store("I", counter);
    // A `step` progression's bound is `getProgressionLastElement(first, last, step)` in a temporary (slot 1). The first
    // is evaluated again, as `progression_loop` does (probe `step.kt`: `iconst_1; bipush 9; iconst_3; invokestatic;
    // istore_1`).
    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
    let variable_slot = match (progression.kind, constant_last) {
        (Kind::Step(by), Some(last)) => {
            expression(code, facades, first)?;
            code.push_int(last);
            code.push_int(by);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/internal/ProgressionUtilKt".to_owned(),
                "getProgressionLastElement".to_owned(),
                "(III)I".to_owned(),
                false,
            ));
            let slot = code.temporary("I");
            code.store("I", slot);
            Some(slot)
        }
        (Kind::Step(by), None) => {
            let Some(last_slot) = stepped_last else {
                unreachable!("a stepped non-constant last is stored before the counter")
            };
            // `getProgressionLastElement(first, last, step)`: the first is read again, the last is the stored value.
            expression(code, facades, first)?;
            code.load("I", last_slot);
            code.push_int(by);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/internal/ProgressionUtilKt".to_owned(),
                "getProgressionLastElement".to_owned(),
                "(III)I".to_owned(),
                false,
            ));
            let slot = code.temporary("I");
            code.store("I", slot);
            Some(slot)
        }
        (_, None) => match last_expr {
            // A `val` or a parameter is read in place: kotlinc does not copy it (probe `a`: `iload_2; iload_1; if_icmpgt`).
            // Derived from kotlinc output; a `var` is copied (`canChangeValueDuringExecution`, probe `vs`).
            Expr::GetLocal { id, ty, .. }
                if !code.var_locals.contains(id)
                    && !code.shared_locals.contains(id)
                    && descriptor(ty).is_ok_and(|d| d == "I") =>
            {
                Some(code.slot_of(*id)?.0)
            }
            // The last is evaluated after the counter and stored (probe `nc`: `iload_0; iconst_2; iadd; istore_2`,
            // probe `vs`: `iload_1; istore_3` for a `var`).
            other => {
                if expression(code, facades, other)? != "I" {
                    return Err(
                        "a for loop over a progression of another type is not lowered yet (row 15r45c1)".to_owned(),
                    );
                }
                let slot = code.temporary("I");
                code.store("I", slot);
                Some(slot)
            }
        },
        _ => None,
    };
    // `until` with a non-constant last tests `counter >= last` at the head and steps back to it (probes `c`, `vu`, `sz`),
    // as the constant `until`; `up`, `downTo` and a stepped progression use the stepped test (probes `a`, `vd`).
    let (stepped_bound, until_bound) = if progression.kind == Kind::Until && constant_last.is_none()
    {
        (None, variable_slot)
    } else {
        (variable_slot, None)
    };
    // A progression from 0 with step 1 shares its counter as the index (`WithIndexLoopHeader`: the nested loop's
    // inductionVariable is 0 and its step is 1), so there is no index temporary and no increment (probe `sz`).
    let shares_index = constant_int_in(first, Some(facades)) == Some(0) && step == 1;
    let index = if shares_index {
        counter
    } else {
        let index = code.temporary("I");
        code.push_int(0);
        code.store("I", index);
        index
    };
    let finish = code.new_label();
    let increment = code.new_label();
    let head = code.here();
    code.set_loop(loop_key, increment, finish);
    if let Some(bound_slot) = stepped_bound {
        // `counter > bound` for an ascending step, `bound > counter` for `downTo` (`progression_loop`).
        if step > 0 {
            code.load("I", counter);
            code.load("I", bound_slot);
        } else {
            code.load("I", bound_slot);
            code.load("I", counter);
        }
        compare_and_jump(code, "I", op::IF_ICMPGT, finish);
    } else if step > 0 {
        code.load("I", counter);
        match until_bound {
            Some(bound_slot) => code.load("I", bound_slot),
            None => code.push_int(bound),
        }
        compare_and_jump(code, "I", op::IF_ICMPGE, finish);
    } else {
        code.push_int(bound);
        code.load("I", counter);
        compare_and_jump(code, "I", op::IF_ICMPGE, finish);
    }
    // A stepped loop goes back to the body after the head test (`progression_loop`), the others to the head.
    let body_start = code.here();
    let inner = code.open_scope();
    // `val i = index`, then `index++`. A `_` index is not copied, but the index still steps (probe `v`).
    if let Some(index_id) = index_id {
        code.load("I", index);
        let slot = code.next_slot();
        code.store("I", slot);
        let start = code.here();
        code.declare(index_id, "I", start, false);
    }
    if !shares_index {
        code.load("I", index);
        code.push_int(1);
        code.op(op::IADD);
        code.store("I", index);
    }
    // `val v = counter`. The stepped loop's exit test reads `v` (`iload 4; iload_1; if_icmpeq`), so its slot is kept.
    // A `_` element is not copied, except in a stepped loop: its exit test reads a hidden copy (probe `st1`:
    // `iload_0; istore 4` with no table entry, then `iload 4; iload_1; if_icmpeq`). Derived from kotlinc output.
    let element_slot = if element_id.is_some() || stepped_bound.is_some() {
        code.load("I", counter);
        let slot = match element_id {
            Some(element_id) => {
                let slot = code.next_slot();
                code.store("I", slot);
                let start = code.here();
                code.declare(element_id, "I", start, false);
                slot
            }
            None => {
                let slot = code.temporary("I");
                code.store("I", slot);
                slot
            }
        };
        Some(slot)
    } else {
        None
    };
    branch(code, facades, body)?;
    let end = code.new_label();
    code.mark(end);
    if stepped_bound.is_some() {
        // The stepped loop's exit test reads `v`, so `v` stays in scope to the loop's end; `i` ends with the body.
        // Derived from kotlinc output (LocalVariableTable of `windxstep15u11a3b`: `i` ends at the increment, `v` at the finish).
        let read: Vec<i32> = element_slot.map(i32::from).into_iter().collect();
        code.close_scope_split(inner, end, finish, &read);
    } else {
        code.close_scope(inner, end);
    }
    code.mark(increment);
    code.line_mark_again(line);
    if let Some(bound_slot) = stepped_bound {
        // `v == bound` exits before the step (`progression_loop`), then the back jump skips the head test.
        let Some(element_slot) = element_slot else {
            unreachable!("a stepped loop keeps its element for the exit test")
        };
        code.load("I", element_slot);
        code.load("I", bound_slot);
        compare_and_jump(code, "I", op::IF_ICMPEQ, finish);
        step_counter(code, "I", counter, step);
        code.insn(Insn::Jump(op::GOTO, body_start));
    } else {
        step_counter(code, "I", counter, step);
        code.insn(Insn::Jump(op::GOTO, head));
    }
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// The receiver of `withIndex()` in a `for ((i, v) in array.withIndex())` or `for ((_, _) in array.withIndex())`, an
/// array (`Array<T>` or a primitive array): kotlinc's index loop over the array (`discard`: `(_, _)`, no components).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/WithIndexHandler.kt:matchIterable
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/IndexedGetIterationHandlers.kt:IndexedGetHeaderInfo
pub(super) fn with_index_array_receiver<'a, 'b>(
    iterable: &'b Expr<'a>,
    destructured: &[(LocalId, Expr<'a>)],
    discard: bool,
) -> Option<&'b Expr<'a>> {
    let Expr::Call {
        function,
        extension: Some(receiver),
        args,
        ..
    } = iterable
    else {
        return None;
    };
    let from_collections = matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.collections");
    if function.name != "withIndex"
        || !from_collections
        || !args.is_empty()
        || (destructured.is_empty() && !discard)
        || !descriptor(&receiver.ty()).ok()?.starts_with('[')
    {
        return None;
    }
    Some(receiver)
}

/// `for ((i, v) in array.withIndex())` over an array, as kotlinc lowers it: the array is copied to a temporary,
/// the index is the induction variable itself (from 0, step 1), `i` is a copy of it at the start of each
/// iteration, `v` the element, and the index is incremented at the end (`iinc`). A `_` element is read and
/// popped; a `_` index is not copied.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/WithIndexLoopHeader.kt:initializeIteration
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/IndexedGetLoopHeader.kt:buildLoop
// Derived from kotlinc output (probes `arr`, `intarr`, `arrused`, `arrparam`, `under`: slot order, `aaload; pop` for `_`).
pub(super) fn with_index_array_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    receiver: &Expr<'a>,
    destructured: &[(LocalId, Expr<'a>)],
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    let mut index_component = None;
    let mut element_component = None;
    for (id, call) in destructured {
        let Expr::Call { function, .. } = call else {
            return Err(
                "this destructuring of a withIndex loop is not lowered yet (row 15u11a)".to_owned(),
            );
        };
        match function.name.as_str() {
            "component1" => index_component = Some((*id, call)),
            "component2" => element_component = Some((*id, call)),
            _ => {
                return Err(
                    "this destructuring of a withIndex loop is not lowered yet (row 15u11a)"
                        .to_owned(),
                );
            }
        }
    }
    code.line(line);
    let scope = code.open_scope();
    let array_descriptor = descriptor(&receiver.ty())?;
    let array_element = array_descriptor[1..].to_owned();
    // A `val` local or a parameter is read in place; any other array goes to a temporary first (as in
    // `element_loop`, derived from kotlinc output: `aload_0` of `val a` in `arr`, `aload_1; astore_0` otherwise).
    let array = match receiver {
        Expr::GetLocal { id, .. }
            if code.slots.contains_key(id)
                && !code.shared_locals.contains(id)
                && !code.var_locals.contains(id) =>
        {
            code.slot_of(*id)?.0
        }
        other => {
            let array = code.temporary(&array_descriptor);
            if expression(code, facades, other)? != array_descriptor {
                return Err(
                    "a withIndex loop over an array of another type is not lowered yet (row 15u11a)"
                        .to_owned(),
                );
            }
            code.store(&array_descriptor, array);
            code.free_temporaries(array + 1);
            array
        }
    };
    let index = code.temporary("I");
    code.push_int(0);
    code.store("I", index);
    code.load(&array_descriptor, array);
    code.op(op::ARRAYLENGTH);
    let length = code.temporary("I");
    code.store("I", length);
    let increment = code.new_label();
    let finish = code.new_label();
    let head = code.here();
    code.set_loop(loop_key, increment, finish);
    code.load("I", index);
    code.load("I", length);
    code.insn(Insn::Jump(op::IF_ICMPGE, finish));
    let inner = code.open_scope();
    // `val i = index` (when `i` is named): a copy of the induction variable.
    if let Some((index_id, index_call)) = index_component {
        code.load("I", index);
        let index_descriptor = descriptor(&index_call.ty())?;
        let slot = code.next_slot();
        code.store(&index_descriptor, slot);
        let start = code.here();
        code.declare(index_id, &index_descriptor, start, false);
    }
    code.load(&array_descriptor, array);
    code.load("I", index);
    match element_component {
        Some((element_id, element_call)) => {
            let element_descriptor = descriptor(&element_call.ty())?;
            // A primitive array has its own element; a reference array has its element type, or the wrapper of a
            // primitive element (`Array<Int>`).
            let same = element_descriptor == array_element;
            let unboxed = unboxing_method(&element_descriptor).is_some()
                && crate::lambda::boxed(&element_descriptor) == array_element;
            let primitive_array = array_element.len() == 1;
            if !(same || (!primitive_array && unboxed)) {
                return Err(format!(
                    "a withIndex loop over a {array_descriptor} array of {element_descriptor} elements is not lowered yet (row 15u11a)"
                ));
            }
            array_element_at(code, &array_descriptor, &element_descriptor)?;
            let slot = code.next_slot();
            code.store(&element_descriptor, slot);
            let start = code.here();
            code.declare(element_id, &element_descriptor, start, false);
        }
        // `(i, _)`: the element is read and popped (two slots for a `Long` or `Double`).
        None => {
            code.op(array_load_opcode(&array_element));
            code.op(if array_element == "J" || array_element == "D" {
                op::POP2
            } else {
                op::POP
            });
        }
    }
    branch(code, facades, body)?;
    let end = code.new_label();
    code.mark(end);
    code.close_scope(inner, end);
    code.mark(increment);
    code.line_mark_again(line);
    code.insn(Insn::Iinc(i32::from(index), 1));
    code.insn(Insn::Jump(op::GOTO, head));
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// The element load of an array (`array` and `index` on the stack): an `Array<Int>` is an `Integer[]`, read with
/// `aaload` and unboxed with the wrapper's accessor, never with the primitive `iaload` (derived from kotlinc
/// output, row 15u11b1: `aaload; invokevirtual Integer.intValue`). Another reference array of a primitive
/// element is refused.
pub(super) fn array_element_at(
    code: &mut Code<'_>,
    array_descriptor: &str,
    element_descriptor: &str,
) -> Result<(), String> {
    let array_element = &array_descriptor[1..];
    if !array_element.starts_with(['L', '[']) || unboxing_method(element_descriptor).is_none() {
        code.op(array_load_opcode(element_descriptor));
    } else if let (Some((method, _)), true) = (
        unboxing_method(element_descriptor),
        array_element == crate::lambda::boxed(element_descriptor),
    ) {
        code.op(op::AALOAD);
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            array_element[1..array_element.len() - 1].to_owned(),
            method.to_owned(),
            format!("(){element_descriptor}"),
            false,
        ));
    } else {
        return Err(format!(
            "a for loop over a {array_descriptor} array of {element_descriptor} elements is not lowered yet (row 15u11b1)"
        ));
    }
    Ok(())
}

/// A component of a `Map.Entry` value in a destructuring (`component1()`, `component2()`), which is inline:
/// kotlinc calls `getKey` or `getValue` on the entry, marks the call's line after the expansion, and casts
/// the value to the component's type (`checkcast Number; intValue`, `checkcast String`). Returns false
/// for another value, which `expression` lowers. Derived from kotlinc output (`entries` in fixture
/// fordestr15u11, and sweep `s15u11b`: the expansion's mark is before the cast, which `expression` would
/// write after it). A component of a lambda parameter has no line, and is not handled here.
// Kotlin: libraries/stdlib/src/kotlin/collections/Maps.kt:component1
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
pub(crate) fn map_entry_component<'a>(
    code: &mut Code<'a>,
    entry: (u16, String),
    call: &Expr<'a>,
) -> Result<bool, String> {
    let (slot, entry_descriptor) = entry;
    let Expr::Call { function, .. } = call else {
        return Ok(false);
    };
    let method = match function.name.as_str() {
        "component1" => "getKey",
        "component2" => "getValue",
        _ => return Ok(false),
    };
    if entry_descriptor != "Ljava/util/Map$Entry;" || call.line() == 0 {
        return Ok(false);
    }
    code.load("Ljava/util/Map$Entry;", slot);
    entry_component_call(code, method, call)?;
    Ok(true)
}

/// A component of a `Map.Entry` value that is already on the stack (one named component, no temporary): the
/// same inline `getKey` or `getValue` as `map_entry_component`, with no load of the entry.
/// Derived from kotlinc output, probes `e1` and `e2` (`for ((_, v) in map)`: `invokeinterface getValue` on the
/// element, then `checkcast String`).
pub(crate) fn map_entry_component_stacked<'a>(
    code: &mut Code<'a>,
    call: &Expr<'a>,
) -> Result<bool, String> {
    let Expr::Call { function, .. } = call else {
        return Ok(false);
    };
    let method = match function.name.as_str() {
        "component1" => "getKey",
        "component2" => "getValue",
        _ => return Ok(false),
    };
    if call.line() == 0 {
        return Ok(false);
    }
    entry_component_call(code, method, call)?;
    Ok(true)
}

/// The inline `getKey` or `getValue` call of a `Map.Entry` component, on the entry on the stack: its line is marked
/// again after the expansion, then the value is cast to the component's type.
pub(super) fn entry_component_call<'a>(
    code: &mut Code<'a>,
    method: &str,
    call: &Expr<'a>,
) -> Result<(), String> {
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Map$Entry".to_owned(),
        method.to_owned(),
        "()Ljava/lang/Object;".to_owned(),
        true,
    ));
    code.line_again(call.line());
    if let Some(wrapper) = platform_entry_wrapper(code, method, call)? {
        // Kotlin: libraries/stdlib/src/kotlin/collections/Maps.kt:component2
        // The platform `Integer` of `getValue` on a `SortedMap` is cast to its wrapper, not unboxed (derived from
        // kotlinc output, fixture `sorteddestr15u37j1`: `getValue; checkcast Integer; astore`).
        code.insn(Insn::Type(
            op::CHECKCAST,
            wrapper[1..wrapper.len() - 1].to_owned(),
        ));
        return Ok(());
    }
    // A value class component (`Map<Key, Big>` entries, `(k, v)`) is unboxed by its `unbox-impl`, not cast to its
    // underlying (derived from kotlinc output, fixture vckeys15u39e10i3: `checkcast Big; unbox-impl()J`).
    if !unbox_value_class(code, &call.ty())? {
        element_cast(code, &descriptor(&call.ty())?)?;
    }
    Ok(())
}

/// Reads a non-null value class (of the module or the library, over a reference or a primitive) from the value on the
/// stack: `checkcast Key; invokevirtual Key.unbox-impl()<underlying>`, as kotlinc does for an erased element. Returns
/// whether it did. `Result` is not one (it has its own `unbox-impl` path). Derived from kotlinc output (fixture
/// vckeys15u39e10i3, and the primitive value class elements of earlier fixtures).
pub(super) fn unbox_value_class(code: &mut Code<'_>, ty: &Type) -> Result<bool, String> {
    if !is_value_class_type(ty) || is_non_null_result(ty) {
        return Ok(false);
    }
    let Type::Class { id, .. } = ty else {
        return Ok(false);
    };
    code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        id.internal_name(),
        "unbox-impl".to_owned(),
        format!("(){}", descriptor(ty)?),
        false,
    ));
    Ok(true)
}

/// The wrapper of a primitive `getValue` component of a destructured `SortedMap` or `NavigableMap` element (`Integer`
/// for `Int`), when the loop is over such a map (`Code::platform_entry_values`). Derived from kotlinc output, fixture
/// `sorteddestr15u37j1`: `for ((k, v) in m)` keeps `v` as the platform `Integer` of `getValue`.
pub(super) fn platform_entry_wrapper(
    code: &Code<'_>,
    method: &str,
    call: &Expr<'_>,
) -> Result<Option<String>, String> {
    if !code.platform_entry_values || method != "getValue" {
        return Ok(None);
    }
    let descriptor = descriptor(&call.ty())?;
    Ok((descriptor.len() == 1).then(|| crate::lambda::boxed(&descriptor)))
}

/// The variable of a destructured `for` element: the element is stored in its temporary, which has no
/// local variable table entry, and each named component is a local stored after it.
/// Derived from kotlinc output (`entries`, `points` and `pairs` in fixture fordestr15u11).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
pub(super) fn destructure_element<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    variable: LocalId,
    element_descriptor: &str,
    destructured: &[(LocalId, Expr<'a>)],
) -> Result<(), String> {
    // One named component (`for ((_, b) in list)`) reads the element on the stack: kotlinc stores no temporary for
    // it, and calls the component on the element as it is (derived from kotlinc output, probes `d2`, `d5`, `e1`, `e2`:
    // `checkcast Pair; invokevirtual component2; checkcast Number; intValue; istore_1`, and for a `Map.Entry`
    // `invokeinterface getValue` on the element, then `checkcast String`).
    if let [
        (
            id,
            call @ Expr::Call {
                function,
                dispatch,
                extension,
                type_args,
                args,
                safe,
                in_operator: _,
                ty,
                line,
                end_line,
                site: _,
            },
        ),
    ] = destructured
    {
        if element_descriptor == "Ljava/util/Map$Entry;" {
            if map_entry_component_stacked(code, call)? {
                let (descriptor, platform) = component_local(code, call)?;
                let slot = code.next_slot();
                code.store(&descriptor, slot);
                let start = code.here();
                code.declare(*id, &descriptor, start, false);
                mark_platform_component(code, *id, platform);
                return Ok(());
            }
        } else if let Some(receiver) = dispatch.as_ref().or(extension.as_ref()) {
            // The receiver is read from the stack: a member call has it as its dispatch receiver, an extension
            // (`Map.Entry.component1()`) as its extension receiver.
            let stacked = Expr::GetLocal {
                id: STACKED,
                ty: receiver.ty(),
                line: 0,
            };
            let (dispatch, extension) = if dispatch.is_some() {
                (Some(Box::new(stacked)), extension.clone())
            } else {
                (None, Some(Box::new(stacked)))
            };
            // kotlinc keeps a slot for the element even when no component is stored from it: the next local (`b`
            // of `for ((_, b) in arr)`) is one slot higher when the method stores another element. Measured: the
            // reserved slot is gone again where no other element is stored (probe `d` alone, `k`: rmt matches
            // kotlinc there). Derived from kotlinc output, probes `d`, `e`, `g`, `i`, `k`, `l`, `n` of row 15u44d2.
            let _element_slot = code.temporary(element_descriptor);
            code.stacked = Some(element_descriptor.to_owned());
            let on_stack = Expr::Call {
                function: function.clone(),
                dispatch,
                extension,
                type_args: type_args.clone(),
                args: args.clone(),
                safe: *safe,
                in_operator: false,
                ty: ty.clone(),
                line: *line,
                end_line: *end_line,
                site: 0,
            };
            let pushed = expression(code, facades, &on_stack)?;
            checkcast_parameter(code, &on_stack, &pushed, &on_stack.ty())?;
            let descriptor = descriptor(&on_stack.ty())?;
            let slot = code.next_slot();
            code.store(&descriptor, slot);
            let start = code.here();
            code.declare(*id, &descriptor, start, false);
            return Ok(());
        }
    }
    // The element's temporary takes a slot that the components follow.
    let slot = code.temporary(element_descriptor);
    code.store(element_descriptor, slot);
    code.slots
        .insert(variable, (slot, element_descriptor.to_owned()));
    for (id, call) in destructured {
        if !matches!(call, Expr::Call { .. }) {
            return Err(
                "this destructuring of a for loop is not lowered yet (row 15u11c)".to_owned(),
            );
        }
        if !map_entry_component(code, (slot, element_descriptor.to_owned()), call)? {
            let pushed = expression(code, facades, call)?;
            checkcast_parameter(code, call, &pushed, &call.ty())?;
        }
        let (descriptor, platform) = component_local(code, call)?;
        let slot = code.next_slot();
        code.store(&descriptor, slot);
        let start = code.here();
        code.declare(*id, &descriptor, start, false);
        mark_platform_component(code, *id, platform);
    }
    Ok(())
}

/// The descriptor of a destructured component's local, and whether it is a platform wrapper (`Integer` for the
/// `getValue` of a `SortedMap` element with an `Int` value; see `platform_entry_wrapper`).
pub(super) fn component_local(code: &Code<'_>, call: &Expr<'_>) -> Result<(String, bool), String> {
    let method = match call {
        Expr::Call { function, .. } if function.name.as_str() == "component2" => "getValue",
        _ => "",
    };
    match platform_entry_wrapper(code, method, call)? {
        Some(wrapper) => Ok((wrapper, true)),
        None => Ok((descriptor(&call.ty())?, false)),
    }
}

/// A platform wrapper component is read as its wrapper and unboxed at each use, checked by `println` once per slot
/// (`load_local`, as the loop variable of a `SortedMap` `values` loop).
pub(super) fn mark_platform_component(code: &mut Code<'_>, id: LocalId, platform: bool) {
    if platform {
        code.platform_parameters.insert(id);
        code.boxed_locals.insert(id);
    }
}

/// The element type of the `Iterable` (or `Iterator`) supertype `target` of a source class (`class Span :
/// Iterable<Int>`), walking its direct supertypes. An element that mentions a type parameter is not found
/// (`None`). Derived from kotlinc output (row 15u35j1, `for (x in span)` over a user `Iterable<Int>`:
/// `Span.iterator()`, then `next()` unboxed as its element; row 15u35j1b for an `Iterator`).
pub(super) fn source_supertype_element<'a>(
    facades: &Module<'a>,
    class: &ClassId,
    target: &str,
) -> Option<Type> {
    let mut queue = vec![class.internal_name()];
    let mut seen = HashSet::new();
    while let Some(name) = queue.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        for supertype in facades.direct_supertypes(&name)? {
            let Type::Class { id, args, .. } = supertype else {
                continue;
            };
            if id.internal_name() == target {
                return match args.first() {
                    Some(TypeArg::Type(_, element)) if !mentions_param(element) => {
                        Some(element.clone())
                    }
                    _ => None,
                };
            }
            if facades.direct_supertypes(&id.internal_name()).is_some() {
                queue.push(id.internal_name());
            }
        }
    }
    None
}

/// The element type of the `Iterator` a function returns (`fun iterator(): Iterator<String>`), when it mentions no
/// type parameter.
pub(super) fn iterator_result_element(function: &FunctionSymbol<'_>) -> Option<Type> {
    let Type::Class { id, args, .. } = &function.return_type else {
        return None;
    };
    if !matches!(
        id.internal_name().as_str(),
        "kotlin/collections/Iterator" | "kotlin/collections/MutableIterator"
    ) {
        return None;
    }
    match args.first() {
        Some(TypeArg::Type(_, element)) if !mentions_param(element) => Some(element.clone()),
        _ => None,
    }
}

/// Whether a source class has the no-parameter function `name` of its own or inherits it from its source
/// superclasses, walking the superclass chain (the one non-interface direct supertype at each step). A library
/// superclass, an interface or a branching chain is not followed, so the result is false for them. kotlinc calls
/// an inherited member on the loop value's own class (`invokevirtual Sub.next`), derived from kotlinc output,
/// probes `i1`..`i3` (fixture foriterinh15u35j1b1).
pub(super) fn source_chain_declares<'a>(facades: &Module<'a>, class: &ClassId, name: &str) -> bool {
    let mut current = class.internal_name();
    for _ in 0..64 {
        if facades.declares_nullary(&current, name) {
            return !facades.is_interface(&current);
        }
        let Some(supertypes) = facades.direct_supertypes(&current) else {
            return false;
        };
        let superclasses: Vec<&ClassId> = supertypes
            .iter()
            .filter_map(|supertype| match supertype {
                Type::Class { id, .. }
                    if id.internal_name() != "kotlin/Any"
                        && !facades.is_interface(&id.internal_name()) =>
                {
                    Some(id)
                }
                _ => None,
            })
            .collect();
        let [superclass] = superclasses.as_slice() else {
            return false;
        };
        if facades
            .direct_supertypes(&superclass.internal_name())
            .is_none()
        {
            return false;
        }
        current = superclass.internal_name();
    }
    false
}

/// The class a member call on `receiver` is made on. A smart cast of a source class value to one of its
/// supertypes keeps the value's own class: kotlinc calls `Duck.move` on `duck` after `duck is Walker`
/// (`Duck : Walker`), whether `move` is inherited, overridden or a property, not `Walker.move`. Other
/// receivers use their static type. Derived from kotlinc output (probe smartcall15u41i7).
pub(super) fn smart_cast_receiver_class(facades: &Module<'_>, receiver: &Expr) -> Option<ClassId> {
    if let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        target,
        ..
    } = receiver
        && let Type::Class { id, .. } = operand.ty()
        && let Some(target) = erased_class(target)
        && source_has_supertype(facades, &id, &target.internal_name())
    {
        return Some(id);
    }
    erased_class(&receiver.ty())
}

/// Whether a source class has the class `target` among its supertypes, directly or through source supertypes.
pub(super) fn source_has_supertype<'a>(
    facades: &Module<'a>,
    class: &ClassId,
    target: &str,
) -> bool {
    let mut queue = vec![class.internal_name()];
    let mut seen = HashSet::new();
    while let Some(name) = queue.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(supertypes) = facades.direct_supertypes(&name) else {
            continue;
        };
        for supertype in supertypes {
            let Type::Class { id, .. } = supertype else {
                continue;
            };
            if id.internal_name() == target {
                return true;
            }
            queue.push(id.internal_name());
        }
    }
    false
}

/// The unboxing method of a wrapper's primitive value (`intValue` of `Integer`), with the primitive descriptor.
pub(super) fn unboxing_method(descriptor: &str) -> Option<(&'static str, &'static str)> {
    Some(match descriptor {
        "I" => ("intValue", "I"),
        "J" => ("longValue", "J"),
        "D" => ("doubleValue", "D"),
        "F" => ("floatValue", "F"),
        "S" => ("shortValue", "S"),
        "B" => ("byteValue", "B"),
        "C" => ("charValue", "C"),
        "Z" => ("booleanValue", "Z"),
        _ => return None,
    })
}

/// Whether a type mentions a type parameter anywhere in its arguments.
pub(super) fn mentions_param(ty: &Type) -> bool {
    match ty {
        Type::Param { .. } => true,
        Type::Class { args, .. } => args.iter().any(|arg| match arg {
            TypeArg::Type(_, inner) => mentions_param(inner),
            TypeArg::Star => false,
        }),
        Type::Flexible(lower, _) => mentions_param(lower),
        _ => false,
    }
}

/// The check of a platform-typed result on the stack, which is kept: `dup; ldc "<name>(...)";
/// Intrinsics.checkNotNullExpressionValue` (kotlinc's check of a platform value, as `iterator(...)` and `next(...)`).
pub(super) fn check_platform_result(code: &mut Code<'_>, name: &str) {
    code.op(op::DUP);
    code.insn(Insn::Ldc(Constant::String(name.to_owned())));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "checkNotNullExpressionValue".to_owned(),
        "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
        false,
    ));
}

/// A `for` over an `Iterable`, which calls its iterator, or over an array of references, which indexes
/// it, as kotlinc compiles them. The loop variable is the element, cast to its class.
/// The receiver of `withIndex()` in a `for ((i, c) in s.withIndex())` over a `String` or a `CharSequence`, with its
/// kind and the component variables: the index and the element, each `None` for `_` (`(_, _)` has neither).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/WithIndexHandler.kt:matchIterable
// Derived from kotlinc output for the index copy and the slots (sweep `a35`, `balanced`: index, length, `i`, `c`), and
// for a `_` element (`charAt; pop`, probes `cs`, `csi`, `st`, `sti` of `withidx15u11d2`).
pub(super) fn with_index_string<'a, 'b>(
    iterable: &'b Expr<'a>,
    destructured: &[(LocalId, Expr<'a>)],
) -> Option<(&'b Expr<'a>, CharSeq, Option<LocalId>, Option<LocalId>)> {
    let Expr::Call {
        function,
        extension: Some(receiver),
        args,
        ..
    } = iterable
    else {
        return None;
    };
    // `String.withIndex()` is `kotlin.text.withIndex` (`CharSequence.withIndex`), not a collection function.
    let from_text =
        matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.text");
    if function.name != "withIndex" || !from_text || !args.is_empty() {
        return None;
    }
    let kind = match descriptor(&receiver.ty()).ok()?.as_str() {
        "Ljava/lang/String;" => CharSeq::String,
        "Ljava/lang/CharSequence;" => CharSeq::Sequence,
        _ => return None,
    };
    let mut index = None;
    let mut element = None;
    for (id, call) in destructured {
        let Expr::Call { function, .. } = call else {
            return None;
        };
        let descriptor = descriptor(&call.ty()).ok()?;
        match function.name.as_str() {
            "component1" if descriptor == "I" => index = Some(*id),
            "component2" if descriptor == "C" => element = Some(*id),
            _ => return None,
        }
    }
    Some((receiver, kind, index, element))
}

/// Whether a `for` iterable's element is platform typed through a Java map view: `values`, `keys` and `entries` of a
/// `HashMap`, `LinkedHashMap` or `TreeMap` (and `entries` of a `SortedMap` or `NavigableMap`), or a Kotlin collection
/// function that keeps the element (`sortedWith`, `toList`, `drop`, `take`, `distinct`, `reversed`) applied to one.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/lower/ForLoopsLowering.kt (`next(...)` check of a platform element)
// Derived from kotlinc output (probes `platchain15u43f3c1` `a1`..`a8`, `b1`..`b7`): the chain keeps the flexible element, so
// `sortedWith`, `toList`, `drop`, `reversed`, `take`, `distinct` and a second `toList` on it are checked; a `Map`, `List`
// or `ArrayList` receiver is not.
pub(super) fn platform_element_source(iterable: &Expr<'_>) -> bool {
    match iterable {
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(property),
            dispatch: Some(receiver),
            ..
        } => {
            (matches!(property.name.as_str(), "values" | "keys" | "entries")
                && erased_class(&receiver.ty()).is_some_and(|id| {
                    matches!(
                        id.internal_name().as_str(),
                        "java/util/HashMap" | "java/util/LinkedHashMap" | "java/util/TreeMap"
                    )
                }))
                || (property.name == "entries"
                    && erased_class(&receiver.ty()).is_some_and(|id| {
                        matches!(
                            id.internal_name().as_str(),
                            "java/util/SortedMap" | "java/util/NavigableMap"
                        )
                    }))
        }
        Expr::Call {
            function,
            extension: Some(receiver),
            ..
        } => {
            matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.collections")
                && matches!(
                    function.name.as_str(),
                    "sortedWith" | "toList" | "drop" | "take" | "distinct" | "reversed"
                )
                && platform_element_source(receiver)
        }
        _ => false,
    }
}
