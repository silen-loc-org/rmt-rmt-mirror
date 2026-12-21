use super::*;

/// The value of a `try` part, stored in the temporary of the `try` (or dropped for a `try` without a
/// value).
pub(super) fn ends_with_null(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        } => true,
        Expr::Block { statements, .. } => {
            matches!(statements.last(), Some(Statement::Expr(last)) if ends_with_null(last))
        }
        _ => false,
    }
}

pub(super) fn store_value<'a>(
    code: &mut Code<'a>,
    part: &Expr<'a>,
    value: &str,
    result: &str,
    slot: Option<u16>,
) -> Result<(), String> {
    // A part of type `Nothing` whose value is an inlined call (`try { error("x") }`, `error` expands to
    // `athrow`) leaves no value: the code after it is unreachable, and the part has no store (derived from
    // kotlinc output, probe `t5`: `ldc; astore; new IllegalStateException; ..; athrow`, then the handler).
    let value = if value == "Ljava/lang/Void;" && is_nothing(&part.ty()) {
        "V"
    } else {
        value
    };
    // A primitive part of a `try` of a reference type (`try { t.toInt() } catch (e: E) { null }` of `Int?`) is boxed
    // into the value's temporary, as a branch of an `if` of that type is. The `try`'s type is the common supertype of
    // its parts (`Int` and `Nothing?` give `Int?`). Derived from kotlinc output, row 15h241a (fixture `trynull15h241a`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitTryWithInfo
    let boxed: String;
    let value = if slot.is_some() && !value.starts_with(['L', '[', 'V']) && result.starts_with('L')
    {
        // The line an inline expansion left for the part (`t.toInt()` is `@InlineOnly`) is not marked at the box's
        // store either: the boxing takes it, and it is dropped at the end as the store's own line is
        // (derived from kotlinc output, probe `trynull15h241a`: `astore_1` after `valueOf` has no line).
        let expanded = code.line_after_expansion;
        boxed = box_for(code, value, &part.ty());
        if expanded && let Some(last) = code.last_line() {
            code.drop_line_at_end(last);
        }
        boxed.as_str()
    } else {
        value
    };
    match slot {
        Some(slot) if value == result || (value.starts_with('L') && result.starts_with('L')) => {
            if value != result && result != OBJECT_DESCRIPTOR && !ends_with_null(part) {
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    result[1..result.len() - 1].to_owned(),
                ));
            }
            // The line an inline expansion left for its value is not marked at the store of the
            // `try`'s temporary: kotlinc's last line is unknown after inlining, and the store marks
            // none (`try { .. xs.fold(b) { } } catch ..`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitTryWithInfo
            if std::mem::take(&mut code.line_after_expansion)
                && let Some(last) = code.last_line()
            {
                code.drop_line_at_end(last);
            }
            code.store(result, slot);
            Ok(())
        }
        Some(_) if value == "V" => Ok(()),
        None if value == "V" => Ok(()),
        // A statement's `try` drops the value of each part.
        None => {
            discard(code, value);
            Ok(())
        }
        _ => Err("a part of a try does not have the type of the try".to_owned()),
    }
}

/// The value of a part of a `try`. An empty block has no value: nothing is pushed when the `try`
/// has none, and `Unit` otherwise.
pub(super) fn part_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    part: &Expr<'a>,
    result: &str,
) -> Result<String, String> {
    if matches!(part, Expr::Block { statements, .. } if statements.is_empty()) {
        if result == "V" {
            return Ok("V".to_owned());
        }
        code.insn(Insn::Field(
            op::GETSTATIC,
            "kotlin/Unit".to_owned(),
            "INSTANCE".to_owned(),
            "Lkotlin/Unit;".to_owned(),
        ));
        return Ok("Lkotlin/Unit;".to_owned());
    }
    let discarded = result == "V";
    code.discarded_block = discarded && matches!(part, Expr::Block { .. });
    let pushed = expression(code, facades, part);
    code.discarded_block = false;
    let pushed = pushed?;
    // The discarded value of a call that returns its wrapper is popped as returned, without its `intValue`
    // (`try { it.next() } catch ..` of an `Iterator<Int>` class, fixture `discard15u35d2ea`).
    if discarded
        && !pushed.starts_with(['L', '['])
        && matches!(part, Expr::Call { function, .. } if !function.flags.inline)
        && code.drop_wrapper_unbox()
    {
        return Ok("Ljava/lang/Object;".to_owned());
    }
    Ok(pushed)
}

/// The value of a `try` part that ends with a call of a function returning `Nothing` (a non-inline one, as
/// the part's last statement): the call is discarded and followed by kotlinc's `KotlinNothingValueException`,
/// as a statement is, and the part leaves no value. Without it the call's `Void` stayed on the stack and
/// reached the join with a depth the other paths did not have (`try { fail(7) } catch (e: E) { throw .. }`,
/// probe `q1`, row 15u49dbaa). Derived from kotlinc output (`q1`: `invokestatic fail; pop; new
/// KotlinNothingValueException; dup; invokespecial; athrow`).
pub(super) fn nothing_part_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    part: &Expr<'a>,
    result: &str,
) -> Result<String, String> {
    if ends_with_nothing_call(part) {
        let pushed = expression(code, facades, part)?;
        discard(code, &pushed);
        nothing_value_exception(code);
        return Ok("V".to_owned());
    }
    part_value(code, facades, part, result)
}

/// A call of a function returning `Nothing` that is not inlined, as the value of `expr` or as the last
/// statement of its block (see `ends_with_nothing_exception`).
pub(super) fn ends_with_nothing_call(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Block { statements, .. } => {
            matches!(statements.last(), Some(Statement::Expr(last)) if ends_with_nothing_call(last))
        }
        other => ends_with_nothing_exception(other),
    }
}

/// The statements of a `finally` block, copied where kotlinc copies them (their values are dropped).
pub(super) fn finally_copy<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    finally: &Expr<'a>,
) -> Result<(), String> {
    match finally {
        Expr::Block { statements, .. } => {
            // The copy's first statement is marked even when an expansion of the try's value reset
            // kotlinc's last line (`visitTryWithInfo`, `genFinallyBlock` -> `onExit.accept`).
            if let Some(Statement::Expr(first)) = statements.first() {
                code.line_mark_reset_or_new(first.line());
            }
            block_statements(code, facades, statements)?;
            Ok(())
        }
        other => {
            expression(code, facades, other)?;
            Ok(())
        }
    }
}

/// The line of the closing brace of a `finally` block. A `finally` block of one `++`/`--` statement has
/// no line of its own at its end: kotlinc's copy ends on the statement's line, which is already the
/// current one, so the jump after the copy writes nothing (derived from kotlinc output, row 15u43q:
/// `finally { i++ }` in `z22` `firstBig`, and `finally { ++i }`, `finally { i++ }` probes `p2` `b5`, `p1` `a2`).
pub(super) fn finally_end(finally: &Expr<'_>) -> u32 {
    match finally {
        Expr::Block {
            statements,
            end_line,
            ..
        } => match statements.as_slice() {
            [Statement::Expr(Expr::IncDec { line, .. })] => *line,
            _ => *end_line,
        },
        other => other.line(),
    }
}

/// The line of the first statement of a `finally` block, which its catch-all handler is on.
pub(super) fn finally_line(finally: &Expr<'_>) -> u32 {
    match finally {
        Expr::Block { statements, .. } => match statements.first() {
            Some(Statement::Expr(value)) => value.line(),
            _ => finally.line(),
        },
        other => other.line(),
    }
}

pub(super) fn width_one(descriptor: &str) -> bool {
    width(descriptor) == 1
}

/// The parameter type of `println` for a value: its primitive type, or `Object` for references.
// Kotlin: libraries/stdlib/jvm/src/kotlin/io/Console.kt:println (the `CharArray` overload, `System.out.println(message)`
// with a `char[]`, and `print`'s); a nullable `CharArray` is the `Any?` overload (`Object`).
pub(super) fn print_parameter(descriptor: &str, ty: &Type) -> Result<String, String> {
    let non_null_char_array = matches!(
        ty,
        Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/CharArray"
    );
    Ok(match descriptor {
        "I" | "Z" | "C" | "J" | "D" | "F" => descriptor.to_owned(),
        "[C" if non_null_char_array => descriptor.to_owned(),
        "V" => return Err("println of a value without a type".to_owned()),
        _ => "Ljava/lang/Object;".to_owned(),
    })
}

/// The descriptor of the `Unit` object (`kotlin/Unit.INSTANCE`).
pub(super) const UNIT_DESCRIPTOR: &str = "Lkotlin/Unit;";

/// The value of a `when` lowered by a switch: the `Unit` object when the switch took a `Unit` value (its branches each
/// push their own `Unit`), else its `result` (`V` for a statement).
fn switch_value(unit_switch: bool, result: Option<&str>) -> String {
    if unit_switch {
        UNIT_DESCRIPTOR.to_owned()
    } else {
        result.unwrap_or("V").to_owned()
    }
}

pub(super) fn is_unit(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, .. } if id.internal_name() == "kotlin/Unit")
}

pub(crate) fn is_nothing(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Nothing")
}

impl Code<'_> {
    /// `Object.getClass()` on the value on the stack.
    pub(super) fn get_class(&mut self) {
        self.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/lang/Object".to_owned(),
            "getClass".to_owned(),
            "()Ljava/lang/Class;".to_owned(),
            false,
        ));
    }
}

/// A call of a function returning `Nothing` that is not an inlined body: kotlinc ends its path with a
/// `KotlinNothingValueException` (see `nothing_value_exception`).
pub(crate) fn ends_with_nothing_exception(body: &Expr<'_>) -> bool {
    matches!(body, Expr::Call { function, .. } if !(function.flags.inline && function.flags.body_class.is_some()))
        && is_nothing(&body.ty())
}

/// A safe call whose receiver is a primitive that is never null, so the call is not safe: `n?.plus(1)` on an `Int`,
/// or `k?.plus(1)` after `k!!` smart-casts the local to `Int`. The frontend keeps the `Int?` type of such a call, but
/// its value is a primitive, and kotlinc emits the call alone with the elvis dropped (derived from kotlinc output,
/// probes `m`, `s`, `i` of row 15r35aq15g: `iload_0; iconst_1; iadd`, and `aload_0; intValue` after the `checkNotNull`
/// of `!!`). Only the primitive classes of `kotlin/` (not a platform `Int!`, which may be null).
pub(super) fn never_null_receiver_call(left: &Expr<'_>) -> bool {
    let Expr::Call {
        function,
        dispatch,
        extension,
        safe: false,
        ..
    } = left
    else {
        return false;
    };
    let Some(receiver) = extension.as_deref().or(dispatch.as_deref()) else {
        return false;
    };
    let Owner::Class(class) = &function.owner else {
        return false;
    };
    if !matches!(
        class.internal_name().as_str(),
        "kotlin/Int"
            | "kotlin/Long"
            | "kotlin/Short"
            | "kotlin/Byte"
            | "kotlin/Double"
            | "kotlin/Float"
    ) {
        return false;
    }
    let non_null = match receiver {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            target,
            ..
        } => target.clone(),
        _ => receiver.ty(),
    };
    !matches!(non_null, Type::Flexible(..))
        && descriptor(&non_null)
            .is_ok_and(|wanted| !wanted.starts_with('L') && !wanted.starts_with('['))
}

/// A left side of an elvis whose type is a non-null primitive: a parameter or local (`n ?: 0` on an `Int`, `x ?: 0`
/// on `val x = k!!`), or a smart cast of a nullable local (`k ?: 0` after `if (k != null)`, the cast's target counts).
/// kotlinc warns "elvis operator always returns the left operand" and emits the left alone (derived from kotlinc
/// output, probes `pa`, `pc`, `pd`, `pe` of row 15r35aq15ha: `iload_0; ireturn`, `aload_0; ifnull; aload_0; intValue;
/// ireturn`, `lload_0; lreturn`). A platform `Int!` is excluded: it may be null.
pub(super) fn never_null_primitive_left(left: &Expr<'_>) -> bool {
    let non_null = match left {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            target,
            ..
        } => target.clone(),
        _ => left.ty(),
    };
    !matches!(non_null, Type::Flexible(..))
        && descriptor(&non_null)
            .is_ok_and(|wanted| !wanted.starts_with('L') && !wanted.starts_with('['))
}

/// The right side of an elvis whose left value is a primitive (`n ?: abort(..)`): a call of a function returning
/// `Nothing` is discarded and followed by kotlinc's `KotlinNothingValueException`, which ends the path, so the
/// join gets only the left value's stack (derived from kotlinc output, `parsePort` in sweep `d37`).
/// An elvis whose left value is a nullable value class and whose type is another reference type (`v ?: "n"` of `Sku?`,
/// typed `Any`; `p ?: 4` of `Pct?`, typed `Any`). Row 15u40f2.
pub(super) fn elvis_boxes_left(left: &Expr<'_>, right: &Expr<'_>, ty: &Type) -> bool {
    let Type::Class {
        id, nullable: true, ..
    } = left.ty()
    else {
        return false;
    };
    let Ok(wanted) = descriptor(ty) else {
        return false;
    };
    if !wanted.starts_with('L') {
        return false;
    }
    match value_class_underlying(&id) {
        // A nullable value class over a reference: only its value is boxed on the non-null path.
        Some(underlying) if underlying.starts_with('L') => value_boxed_as(&left.ty(), &wanted),
        // A nullable value class over a primitive is its box already; a primitive right value is boxed on the null path.
        Some(_) => {
            is_module_value_class(&left.ty())
                && !is_nothing(&right.ty())
                && descriptor(&right.ty()).is_ok_and(|r| !r.starts_with('L'))
        }
        None => false,
    }
}

/// The elvis of a nullable value class whose type is another reference type (`elvis_boxes_left`). Derived from kotlinc
/// output, probe p1 of row 15u40f2: over a reference the non-null path is boxed, `dup; ifnull; Sku.box-impl; goto; pop;
/// ldc "n"`; over a primitive the left value is already its box and the right primitive is boxed, `dup; ifnonnull;
/// pop; iconst_4; Integer.valueOf`.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
pub(super) fn elvis_boxed_left<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    right: &Expr<'a>,
    ty: &Type,
) -> Result<String, String> {
    let Type::Class { id, .. } = left.ty() else {
        return Err(
            "an elvis of a value class without a class type is not lowered (row 15u40f2)"
                .to_owned(),
        );
    };
    let class = id.internal_name();
    let underlying = value_class_underlying(&id).unwrap_or_default();
    let start = expr_start_line(left);
    if start != 0 {
        code.line(start);
    }
    let inside_condition = std::mem::replace(&mut code.inside_condition, true);
    let pushed = expression(code, facades, left);
    code.inside_condition = inside_condition;
    let mut pushed = pushed?;
    // A generic call read as `Object` (`m[k] ?: "x"` of a `Map<String, Sku>`) is cast to its value class, and a
    // nullable one is unboxed null-safely to its underlying value (`checkcast Sku; dup; ifnull; unbox-impl; goto; pop;
    // aconst_null`; derived from kotlinc output, probe q1 of row 15u40f2a, as the elvis of an erased left side does).
    if pushed == OBJECT_DESCRIPTOR
        && underlying.starts_with('L')
        && matches!(left, Expr::Call { .. })
    {
        let null = code.new_label();
        let done = code.new_label();
        code.insn(Insn::Type(op::CHECKCAST, class.clone()));
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNULL, null));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class.clone(),
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
        code.insn(Insn::Jump(op::GOTO, done));
        code.mark(null);
        code.op(op::POP);
        code.op(op::ACONST_NULL);
        code.mark(done);
        pushed = underlying.clone();
    }
    let null = code.new_label();
    let end = code.new_label();
    if underlying.starts_with('L') {
        if pushed != underlying {
            return Err("an elvis of a nullable value class as another reference type is not lowered for this left side (row 15u40f2a)".to_owned());
        }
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
        if right.line() != 0 {
            code.line(right.line());
        }
        let right_pushed = elvis_right_value(code, facades, right)?;
        // A primitive right value (`s ?: 7` of `Sku?`) is boxed on the null path, as kotlinc has it.
        if !right_pushed.starts_with('L') && right_pushed != "V" {
            crate::lambda::box_value(code, &right_pushed);
        } else if right_pushed != pushed && !is_nothing(&right.ty()) {
            return Err("the sides of an elvis have different types (row 15u40f2)".to_owned());
        }
    } else {
        if pushed != format!("L{class};") {
            return Err("an elvis of a nullable value class as another reference type is not lowered for this left side (row 15u40f2a)".to_owned());
        }
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, end));
        code.op(op::POP);
        if right.line() != 0 {
            code.line(right.line());
        }
        let right_pushed = elvis_right_value(code, facades, right)?;
        crate::lambda::box_value(code, &right_pushed);
    }
    code.mark(end);
    descriptor(ty)
}

/// Lowers the right side of an elvis, with `elvis_right_access` set: a safe access there takes no in-place gap.
pub(super) fn elvis_right_expression<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    right: &Expr<'a>,
) -> Result<String, String> {
    code.elvis_right_access = true;
    let lowered = expression(code, facades, right);
    code.elvis_right_access = false;
    lowered
}

pub(super) fn elvis_right_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    right: &Expr<'a>,
) -> Result<String, String> {
    let pushed = elvis_right_expression(code, facades, right)?;
    if matches!(right, Expr::Call { .. }) && is_nothing(&right.ty()) {
        discard(code, &pushed);
        nothing_value_exception(code);
        // An inline `Nothing` call (`s ?: error(..)`) writes its line once more, unvisited (offset 0), after the
        // call's code, which is dead; a non-inline one (`throw`, `fail(..)`) does not (derived from kotlinc output:
        // `pop()` of fixture `loopwhen15u43k1a`, and probe `c`, `line N: 0` twice).
        if matches!(right, Expr::Call { function, .. } if function.flags.inline)
            && right.line() != 0
        {
            code.line_unvisited(right.line());
            code.keep_last_line();
            if let Some(&(label, _)) = code.lines.last() {
                code.unvisited_lines.insert(label);
            }
        }
    }
    Ok(pushed)
}

/// Whether the code emitted so far ends with an `athrow` (a `Nothing` inline body that throws, `error(..)`): its
/// call then gets no `KotlinNothingValueException`. An inline body that returns a `Nothing` value (`getOrThrow()` of a
/// `Result<Nothing>`, whose `throwOnFailure` is followed by `value as Nothing`) ends without one.
pub(crate) fn ends_with_athrow(code: &Code<'_>) -> bool {
    code.insns()
        .iter()
        .rev()
        .find(|insn| !matches!(insn, Insn::Label(_)))
        .is_some_and(|insn| matches!(insn, Insn::Op(op::ATHROW)))
}

/// The end of a path that a call of a function returning `Nothing` does not leave: kotlinc throws a
/// `KotlinNothingValueException` after the call, as the code after it is unreachable.
pub(crate) fn nothing_value_exception(code: &mut Code<'_>) {
    code.insn(Insn::Type(
        op::NEW,
        "kotlin/KotlinNothingValueException".to_owned(),
    ));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        "kotlin/KotlinNothingValueException".to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    code.op(op::ATHROW);
}

/// The end of a body or a `return` whose value is a call of a function returning `Nothing` (`fun p(): Int = fail()`,
/// `return fail()`, `= runCatching { throw e }.getOrThrow()`): the value is dropped and kotlinc's
/// `KotlinNothingValueException` ends the path, as a statement's call does (`statement_after.rs`). An inline body that
/// throws (`error(..)`) ends with its own `athrow`, so nothing follows it. An inline body that returns its `Nothing`
/// value without throwing (`getOrThrow()` of a `Result<Nothing>`) has its trailing load dropped: kotlinc has no load
/// of `value as Nothing` there, only `throwOnFailure` before the exception. Derived from kotlinc output, probes `p2`,
/// `p3`, `p7`, `p8` of row 15h246b3a (`pop` after a non-inline `Void`; `KotlinNothingValueException` with no return).
pub(crate) fn nothing_call_end(code: &mut Code<'_>, expr: &Expr<'_>, pushed: &str) {
    let Expr::Call { function, .. } = expr else {
        return;
    };
    if function.flags.inline && function.flags.body_class.is_some() {
        if ends_with_athrow(code) {
            return;
        }
        if !code.drop_last_plain_load() {
            discard(code, pushed);
        }
    } else if pushed == "V" {
        // The non-inline call's `Void` result is still on the stack.
        code.op(op::POP);
    } else {
        discard(code, pushed);
    }
    nothing_value_exception(code);
}

/// The value of one `when` condition over the subject: `temporary == constant`.
pub(super) fn case_value<'a>(condition: &Expr<'a>, temporary: LocalId) -> Result<i32, String> {
    match condition {
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } => match (&**left, &**right) {
            (
                Expr::GetLocal { id, .. },
                Expr::Const {
                    value: kt_front::fir::Constant::Int(value),
                    ..
                },
            ) if *id == temporary => Ok(*value),
            // A `Char` constant (`'a', 'e' ->`) is its code, as the `Char` subject is switched on as an `int`.
            (
                Expr::GetLocal { id, .. },
                Expr::Const {
                    value: kt_front::fir::Constant::Char(value),
                    ..
                },
            ) if *id == temporary => Ok(i32::from(*value)),
            _ => Err("a when condition other than a constant is not lowered yet".to_owned()),
        },
        _ => Err("a when condition other than a constant is not lowered yet".to_owned()),
    }
}

/// One branch of a `when`: its value on the stack when the `when` has one, else its statements.
pub(crate) fn when_branch<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &Expr<'a>,
    result: Option<&str>,
) -> Result<(), String> {
    if std::env::var("RMT_DEBUG_WB").is_ok() {
        eprintln!(
            "when_branch result={result:?} body={}",
            match body {
                Expr::Block { .. } => "block",
                Expr::New { .. } => "new",
                Expr::Call { .. } => "call",
                _ => "other",
            }
        );
    }
    let last_branch = std::mem::take(&mut code.branch_last);
    match result {
        Some(descriptor) => {
            // A smart cast of a value to a subtype, whose branch value is the `when`'s declared supertype (`is O.S -> first`
            // of `O<T>`), is not cast back: the value is read as its own type, then `checkcast` to the subtype is not
            // written. Derived from kotlinc output (probe whencast15u41i5, `pick`: `aload_2; goto`, no `checkcast`).
            if let Expr::TypeOp {
                operator: kt_front::fir::TypeOperator::SmartCast,
                operand,
                ..
            } = body
                && let Type::Class { id, .. } = operand.ty()
                && descriptor.starts_with('L')
                && descriptor != OBJECT_DESCRIPTOR
                && (format!("L{};", id.internal_name()) == descriptor
                    || source_has_supertype(facades, &id, &descriptor[1..descriptor.len() - 1]))
            {
                let pushed = expression(code, facades, operand)?;
                if pushed != descriptor && pushed != format!("L{};", id.internal_name()) {
                    code.insn(Insn::Type(
                        op::CHECKCAST,
                        descriptor[1..descriptor.len() - 1].to_owned(),
                    ));
                }
                return Ok(());
            }
            // The locals of a branch's block end where its value is computed, before the jump to
            // the end, as in an `if` branch (`if_expression`): kotlinc lowers a `when` to `if`s
            // (`bytesRead` in http4k `GZippingInputStream.read`, `64 19 4 bytesRead`).
            // A branch that is a call of a function returning `Nothing` (`else -> abort(..)`) is discarded and ends the path
            // with kotlinc's `KotlinNothingValueException`, as a statement does; the `when` gets no value from it (derived
            // from kotlinc output, `lengthOf` in sweep `d37`).
            if ends_with_nothing_exception(body) {
                let pushed = expression(code, facades, body)?;
                discard(code, &pushed);
                nothing_value_exception(code);
                return Ok(());
            }
            code.branch_block = matches!(body, Expr::Block { .. });
            if descriptor == OBJECT_DESCRIPTOR {
                code.object_branch = std::ptr::from_ref(body) as usize;
            }
            let pushed = expression(code, facades, body);
            code.object_branch = 0;
            code.branch_block = false;
            let mut pushed = pushed?;
            // A statement branch of a switched `Unit` value (`{ println(2) }`) pushes the `Unit` object after it, as
            // kotlinc does at the end of each branch (derived from kotlinc output, probe w3: `invokevirtual println;
            // getstatic kotlin/Unit.INSTANCE; goto`; row 15r19q5a1a1a).
            if descriptor == UNIT_DESCRIPTOR && pushed == "V" {
                code.insn(Insn::Field(
                    op::GETSTATIC,
                    "kotlin/Unit".to_owned(),
                    "INSTANCE".to_owned(),
                    "Lkotlin/Unit;".to_owned(),
                ));
                pushed = UNIT_DESCRIPTOR.to_owned();
            }
            // An erased read of a type parameter as the primitive `when` (`1 -> w.v` of a `W<Int>`) is unboxed in its
            // branch (derived from kotlinc output, row 15u37l2ma).
            pushed = unbox_erased_checked(code, body, pushed, descriptor, false)?;
            // A discarded `when` whose branches join as `Object` (`when { c -> it.next(); else -> println() }`) pops a call's
            // wrapper without its `intValue`, as a `Unit` `when` does (fixture `discard15u35d2eb`, derived from kotlinc output).
            if code.when_unit_branches
                && matches!(body, Expr::Call { function, .. } if !function.flags.inline)
                && !pushed.starts_with(['L', '['])
                && code.drop_wrapper_unbox()
            {
                pushed = OBJECT_DESCRIPTOR.to_owned();
            }
            // A non-null `kotlin.Result` branch of a `when` of another type is boxed by its `box-impl`, as kotlinc coerces
            // each branch to the `when`'s type (derived from kotlinc output, row 15u39c2: `when (k) { 0 -> r; else -> k }`
            // of `Any` is `aload_0; box-impl; goto`).
            if code.when_result_type == Some(true)
                && is_non_null_result(&body.ty())
                && pushed == OBJECT_DESCRIPTOR
            {
                pushed = box_for(code, &pushed, &body.ty());
            }
            // A primitive value of a `when` whose result is its wrapper (`Int?`) is boxed.
            if !pushed.starts_with('L')
                && descriptor.starts_with('L')
                && crate::lambda::boxed(&pushed) == descriptor
            {
                crate::lambda::box_value(code, &pushed);
                pushed = descriptor.to_owned();
            }
            // A number value of a `when` whose result is `Number` (the erasure of a reified `T : Number` in an inlined
            // body: `total.toInt() as T` with `T = Int`) is boxed, then cast to `Number` (derived from kotlinc output,
            // probe `rc3`: `d2i; Integer.valueOf; checkcast Number`).
            if !pushed.starts_with('L')
                && matches!(pushed.as_str(), "I" | "J" | "D" | "F" | "S" | "B")
                && descriptor == "Ljava/lang/Number;"
            {
                crate::lambda::box_value(code, &pushed);
                code.insn(Insn::Type(op::CHECKCAST, "java/lang/Number".to_owned()));
                pushed = descriptor.to_owned();
            }
            // A value class over a primitive given as an `Object` branch (`when (it.n) { 1 -> it; else -> "x" }` of `Any`,
            // `it` read as its unboxed `int`) is boxed by its `box-impl`, not its wrapper (derived from kotlinc output,
            // probe target/probe-15u40e4a1/a5: `iload 5; box-impl; goto`).
            let body_ty = body.ty();
            if !pushed.starts_with('L')
                && descriptor == OBJECT_DESCRIPTOR
                && matches!(&body_ty, Type::Class { id, .. }
                    if value_class_underlying(id).as_deref() == Some(pushed.as_str()))
            {
                pushed = box_for(code, &pushed, &body_ty);
            }
            // A primitive value of a `when` whose result is `Object` (a mixed statement `when` joined as `Any`) is boxed
            // by its wrapper (`Boolean.valueOf`).
            if matches!(
                pushed.as_str(),
                "I" | "J" | "F" | "D" | "Z" | "C" | "B" | "S"
            ) && descriptor == OBJECT_DESCRIPTOR
            {
                crate::lambda::box_value(code, &pushed);
                pushed = OBJECT_DESCRIPTOR.to_owned();
            }
            if pushed != descriptor
                && !(pushed.starts_with('L') && descriptor.starts_with('L'))
                && !is_nothing(&body.ty())
            {
                return Err("the branches of a when have different types".to_owned());
            }
            // An `as T` of a reified `T` erased to a bound (`T : Number`) is cast again to the branch's type: kotlinc
            // writes `checkcast Number` twice (derived from kotlinc output, probe `rc3`: the marker's cast, then the
            // `when`'s). A `return` of the same cast has one (`rc2`).
            if pushed == descriptor
                && descriptor.starts_with('L')
                && descriptor != OBJECT_DESCRIPTOR
                && matches!(
                    body,
                    Expr::TypeOp {
                        operator: kt_front::fir::TypeOperator::As,
                        target: Type::Param { .. },
                        ..
                    }
                )
            {
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    descriptor
                        .trim_start_matches('L')
                        .trim_end_matches(';')
                        .to_owned(),
                ));
            }
            cast_generic_branch(code, facades, body, &pushed, descriptor);
            Ok(())
        }
        None => {
            code.if_branch = matches!(body, Expr::Block { .. });
            // A bare safe inline call followed by a `goto` is quiet too: its null path has no `nop` (probe `p1`, row 15u41jabb).
            code.branch_quiet = code.quiet_when
                && (matches!(body, Expr::Block { .. })
                    || (!last_branch
                        && matches!(body, Expr::Call { safe: true, function, .. } if function.flags.inline)));
            // A discarded `when` branch that is a call returning its wrapper is popped without its `intValue`, as an `if`
            // branch is (fixture `discard15u35d2eb`, `when { k -> it.next(); else -> println() }`; derived from kotlinc output).
            code.discard_wrapper_branch = code.when_unit_branches;
            // A prefix element increment as a branch's inlined lambda result is popped at the join of the `when` (row 15u36a3a).
            if super::jump::inline_lambda_prefix_element(body) {
                return Err(format!(
                    "line {}: a prefix element increment as the result of an inlined lambda in a `when` branch is not lowered yet (row 15u36a3a)",
                    body.line()
                ));
            }
            code.when_inline_increment = super::jump::inline_lambda_increment(body);
            // The then-branch's call is on the `when` line already marked at the compare (`when_then_branch`), so its
            // expansion writes no `nop` and no line entry of its own (`marked_call_line`). The else one keeps them.
            code.when_then_increment = code.when_then_branch && code.when_inline_increment;
            let lowered = branch(code, facades, body);
            code.when_then_increment = false;
            code.if_branch = false;
            code.branch_quiet = false;
            lowered
        }
    }
}

/// The line of a value whose code starts with the read of a local (`it.f(..)`, `x`), which
/// kotlinc marks at that read.
pub(super) fn reads_local_first(value: &Expr<'_>) -> Option<u32> {
    match value {
        Expr::GetLocal { line, .. } | Expr::This { line, .. } if *line != 0 => Some(*line),
        // A property of `this` or of an object starts with the read of its receiver.
        Expr::GetProperty {
            dispatch: None,
            extension: None,
            line,
            ..
        } if *line != 0 => Some(*line),
        // An extension property (`rows.indices`) starts with the read of its receiver, as a call does.
        // Derived from kotlinc output: `a && \n rows.indices.all { }` marks the continuation line at `aload_0`
        // of `this.rows` (fixture matrixeq15u42c1).
        Expr::GetProperty {
            dispatch: None,
            extension: Some(receiver),
            safe: false,
            ..
        } => reads_local_first(receiver),
        Expr::Call {
            dispatch: Some(receiver),
            extension: None,
            safe: false,
            ..
        }
        | Expr::Call {
            dispatch: None,
            extension: Some(receiver),
            safe: false,
            ..
        }
        | Expr::GetProperty {
            dispatch: Some(receiver),
            extension: None,
            safe: false,
            ..
        } => reads_local_first(receiver),
        _ => None,
    }
}

/// A `when` without a subject: each branch's conditions are Boolean, and jump to its body when one
/// holds. The conditions of a branch are tested in order, the last one jumping to the next branch.
pub(super) fn conditional_when<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    branches: &[kt_front::fir::WhenBranch<'a>],
    result: Option<&str>,
    exhaustive: bool,
    line: u32,
    // A `when` over a subject copied to a temporary has no `nop` at its line (kotlinc's output of
    // fixture whenin15u10 and of a multi-line probe), a subject-less `when` has one.
    nop: bool,
) -> Result<(), String> {
    let end = code.new_label();
    code.line(line);
    if nop {
        // kotlinc's `nop` for `IrStatementOrigin.WHEN` is an optional one: the cleanup keeps it only when it
        // starts a line range (derived from kotlinc output: sweep `v16`, `sb.append(when {...})` on the
        // `for`'s line has no `nop` after `aload_0`).
        code.optional_nop();
    }
    let else_index = branches
        .iter()
        .position(|branch| branch.conditions.is_empty());
    let last_check = branches
        .iter()
        .rposition(|branch| !branch.conditions.is_empty());
    for (index, branch) in branches.iter().enumerate() {
        let Some((last, init)) = branch.conditions.split_last() else {
            continue;
        };
        let body = code.new_label();
        let next = code.new_label();
        code.line(branch.line);
        for condition in init {
            jump(code, facades, condition, body, true)?;
        }
        jump(code, facades, last, next, false)?;
        code.mark(body);
        // The branch's value marks its line where it starts (kotlinc marks the line of a read of a
        // local at the read, `it.f()` on the next line has its line at `aload`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitGetValue
        if let Some(start) = reads_local_first(&branch.body) {
            code.line(start);
        }
        let falls_into_end = else_index.is_none() && Some(index) == last_check && !exhaustive;
        code.branch_last = falls_into_end;
        when_branch(code, facades, &branch.body, result)?;
        code.branch_last = false;
        if !ends_with_return(&branch.body)
            && !ends_with_nothing_exception(&branch.body)
            && !falls_into_end
        {
            drop_branch_call_line(code, &branch.body);
            code.insn(Insn::Jump(op::GOTO, end));
        }
        code.mark(next);
    }
    when_fallback(
        code, facades, branches, else_index, result, exhaustive, line,
    )?;
    code.mark(end);
    Ok(())
}

/// The `or` leaves of a branch's conditions (`true, false ->` is two leaves).
fn branch_leaves<'b, 'a>(branch: &'b kt_front::fir::WhenBranch<'a>) -> Vec<&'b Expr<'a>> {
    branch.conditions.iter().flat_map(or_leaves).collect()
}

/// Whether a `Boolean` subject is a branch condition that kotlinc tests by jumps instead of materializing it:
/// `&&`, `||`, `!`, a comparison, a primitive `==` and a null test. A reference `==` (`Intrinsics.areEqual`) and an
/// `is` are values (`when_expression`). Derived from kotlinc output (probes a1..a2, b1..b2, c1..c2, d1..d2, e1, e3,
/// g1..g9, row 15u22b3baa).
fn is_branch_condition(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::And { .. } | Expr::Or { .. } | Expr::Comparison { .. } => true,
        Expr::Equality { left, right, .. } => {
            is_null_constant(left)
                || is_null_constant(right)
                || (!is_reference_operand(left) && !is_reference_operand(right))
        }
        Expr::Call {
            function,
            dispatch: Some(_),
            args,
            ..
        } => {
            args.is_empty()
                && function.name == "not"
                && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/Boolean")
        }
        _ => false,
    }
}

/// The number of constant checks of a `when` (its `or` leaves over all branches).
fn boolean_check_count(branches: &[kt_front::fir::WhenBranch<'_>]) -> usize {
    branches
        .iter()
        .map(|branch| branch_leaves(branch).len())
        .sum()
}

/// The value of one `Boolean` condition over the subject: `temporary == true|false`.
fn boolean_constant(condition: &Expr<'_>, temporary: LocalId) -> Result<bool, String> {
    match condition {
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } => match (&**left, &**right) {
            (
                Expr::GetLocal { id, .. },
                Expr::Const {
                    value: kt_front::fir::Constant::Boolean(value),
                    ..
                },
            ) if *id == temporary => Ok(*value),
            _ => Err("a when condition other than a constant is not lowered yet".to_owned()),
        },
        _ => Err("a when condition other than a constant is not lowered yet".to_owned()),
    }
}

/// One `Boolean` check against the subject, jumping to `target` when the subject equals the constant
/// (`jump_when_equal`) or when it does not. `true` compares with `iconst_1` (`if_icmpne`), `false` with
/// `ifne`/`ifeq`. Derived from kotlinc output (probes `st`, `q2`, `q3`, `q4`, `q6`, row 15u22b3b).
fn boolean_jump(code: &mut Code<'_>, value: bool, target: usize, jump_when_equal: bool) {
    if value {
        code.push_int(1);
        let opcode = if jump_when_equal {
            op::IF_ICMPEQ
        } else {
            op::IF_ICMPNE
        };
        code.insn(Insn::Jump(opcode, target));
    } else {
        let opcode = if jump_when_equal { op::IFEQ } else { op::IFNE };
        code.insn(Insn::Jump(opcode, target));
    }
}

/// A `when` over a `Boolean` subject. kotlinc has no switch over a `Boolean`: each constant is a check
/// (`boolean_jump`). A subject read by one check is loaded (a local in its slot, a value already on the stack)
/// right after the `when` line, and the check's branch line follows it; two or more checks copy a local to a
/// temporary first (`iload; istore`), and a stored value is read in its slot, at each branch line. A named
/// subject (`when (val x = c)`) is stored by the caller at the `when` line and read at each check, whatever
/// their number (`named`: the `when` line is already on the store, so no line is set here). Without `else` the
/// last failed check falls to `NoWhenBranchMatchedException` when exhaustive. A `when` with only `else` reads
/// no subject: an unnamed local is not read (`nop` at the `when` line), a call's value is popped, a named subject
/// is only stored. Derived from kotlinc output (probes `st`, `st2`, `q2`, `q3`, `q4`, `q6`, `vl`, `ex`, `g1`,
/// `g2`, `g3`, row 15u22b3b; `a1`..`a10`, `b1`..`b5`, `b7`, `b9`..`b11`, row 15u22b3ba).
// Kotlin: no upstream path cited (rule derived from kotlinc 2.4.21 output, not from the source).
#[allow(clippy::too_many_arguments)]
pub(super) fn boolean_when<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    temporary: LocalId,
    slot: u16,
    local: bool,
    named: bool,
    branches: &[kt_front::fir::WhenBranch<'a>],
    result: Option<&str>,
    exhaustive: bool,
    line: u32,
) -> Result<(), String> {
    let mut checks = 0;
    for branch in branches {
        for leaf in branch_leaves(branch) {
            boolean_constant(leaf, temporary)?;
            checks += 1;
        }
    }
    let end = code.new_label();
    let else_index = branches
        .iter()
        .position(|branch| branch.conditions.is_empty());
    // A named subject's variable is the stored slot: its reads in the branches (`println(x)`) read it there.
    if named {
        code.alias(temporary, slot, "Z");
    }
    if checks == 0 {
        // Derived from kotlinc output (probes b1, b2, b3, b4, b7, b9, b10, row 15u22b3ba): an unnamed local is not
        // read, so the `when` line keeps an optional `nop` (its range is otherwise empty); a call's value stays on
        // the stack (`when_expression`) and is popped; a named subject was stored by the caller.
        if !named {
            if local {
                code.line(line);
                code.optional_nop();
            } else if slot == u16::MAX {
                code.op(op::POP);
            } else {
                return Err(
                    "a `when` over a `Boolean` that is neither a local, a call nor named is not lowered yet"
                        .to_owned(),
                );
            }
        }
        when_fallback(
            code, facades, branches, else_index, result, exhaustive, line,
        )?;
        code.mark(end);
        return Ok(());
    }
    if !named {
        code.line(line);
    }
    // Two or more checks read the subject at each check: a local is copied to a temporary first, a value
    // already stored (`when (p > 1)`, a named subject) is read in its slot. One check reads a local at the `when`
    // line, a value on the stack (`slot == u16::MAX`, see `when_expression`) is not read again.
    let checked = checks >= 2;
    let stored = !local && slot != u16::MAX;
    let read_slot = if checked && local {
        code.load("Z", slot);
        let copy = code.temporary("Z");
        code.store("Z", copy);
        copy
    } else {
        if !checked && local && slot != u16::MAX {
            code.load("Z", slot);
        }
        slot
    };
    let last_check = branches
        .iter()
        .rposition(|branch| !branch.conditions.is_empty());
    for (index, branch) in branches.iter().enumerate() {
        let leaves = branch_leaves(branch);
        let Some((last, init)) = leaves.split_last() else {
            continue;
        };
        let body = code.new_label();
        let next = code.new_label();
        code.line(branch.line);
        for leaf in init {
            if checked || stored {
                code.load("Z", read_slot);
            }
            boolean_jump(code, boolean_constant(leaf, temporary)?, body, true);
        }
        if checked || stored {
            code.load("Z", read_slot);
        }
        boolean_jump(code, boolean_constant(last, temporary)?, next, false);
        code.mark(body);
        if let Some(start) = reads_local_first(&branch.body) {
            code.line(start);
        }
        let falls_into_end = else_index.is_none() && Some(index) == last_check && !exhaustive;
        code.branch_last = falls_into_end;
        when_branch(code, facades, &branch.body, result)?;
        code.branch_last = false;
        if !ends_with_return(&branch.body)
            && !ends_with_nothing_exception(&branch.body)
            && !falls_into_end
        {
            drop_branch_call_line(code, &branch.body);
            code.insn(Insn::Jump(op::GOTO, end));
        }
        code.mark(next);
    }
    when_fallback(
        code, facades, branches, else_index, result, exhaustive, line,
    )?;
    code.mark(end);
    Ok(())
}

/// The `else` branch of a chain of checks, or the `NoWhenBranchMatchedException` after the last failed
/// check of an exhaustive `when` without one (shared by `conditional_when` and `boolean_when`).
fn when_fallback<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    branches: &[kt_front::fir::WhenBranch<'a>],
    else_index: Option<usize>,
    result: Option<&str>,
    exhaustive: bool,
    line: u32,
) -> Result<(), String> {
    match else_index {
        Some(index) => {
            if !matches!(branches[index].body, Expr::Block { .. }) {
                else_entry_line(code, branches, index);
            }
            code.branch_last = true;
            when_branch(code, facades, &branches[index].body, result)?;
            code.branch_last = false;
        }
        None if exhaustive => {
            const NO_WHEN_BRANCH: &str = "kotlin/NoWhenBranchMatchedException";
            code.line(line);
            code.insn(Insn::Type(op::NEW, NO_WHEN_BRANCH.to_owned()));
            code.op(op::DUP);
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                NO_WHEN_BRANCH.to_owned(),
                "<init>".to_owned(),
                "()V".to_owned(),
                false,
            ));
            code.op(op::ATHROW);
        }
        None => {}
    }
    Ok(())
}

/// `when` over a subject. An `Int` subject is a switch (see `int_when`); a class subject is a
/// chain of `instanceof` checks (see `instance_when`). Each branch leaves its value on the stack
/// (with `result`) and jumps to the end, unless it returns or falls into the end.
pub(super) fn when_expression<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    subject: Option<&(LocalId, Box<Expr<'a>>)>,
    branches: &[kt_front::fir::WhenBranch<'a>],
    result: Option<&str>,
    exhaustive: bool,
    line: u32,
) -> Result<String, String> {
    // A `Unit` value whose switch lowers pushes its `Unit` per branch (`unit_when`, taken by the switch emitter).
    let unit_when = std::mem::take(&mut code.unit_when);
    let Some((temporary, value)) = subject else {
        // A subject-less `when` whose conditions compare one `Int` local with constants is switched on that local,
        // as a `when` over it would be (`Kotlin: SwitchGenerator.generate`).
        if let Some((variable, slot)) = switch_variable(code, branches) {
            code.unit_when = unit_when;
            let unit_switch = int_when(code, facades, variable, slot, branches, result, None)?;
            return Ok(switch_value(unit_switch, result));
        }
        // The same over a non-null `String` local: `string_when` switches on its `hashCode()` and reads the local
        // in each `equals`, no copy (the subject's temporary is the local itself).
        if let Some((variable, slot, cases)) = string_switch_variable(code, branches) {
            code.unit_when = unit_when;
            let unit_switch = string_when(
                code,
                facades,
                variable,
                (slot, false),
                branches,
                &cases,
                result,
            )?;
            return Ok(switch_value(unit_switch, result));
        }
        conditional_when(code, facades, branches, result, exhaustive, line, true)?;
        return Ok(result.unwrap_or("V").to_owned());
    };
    // A `when` over a platform `Int!`/`Long!` call tests the wrapper for `null` at each constant check, as the
    // `==` of a platform left operand does (derived from kotlinc output, fixture platwhen15r35aq13).
    if matches!(value.ty(), Type::Flexible(..))
        && descriptor(&value.ty()).is_ok_and(|d| d == "I" || d == "J")
    {
        return platform_when(
            code, facades, *temporary, value, branches, result, exhaustive, line,
        );
    }
    let saved = code.save_slots();
    // A `this` in its slot (of the class being lowered, or the extension receiver) is read as a
    // parameter is: a `when (this)` with one `is` check reads it directly (kotlinc: `aload_0; instanceof`).
    let unnamed = code
        .names
        .get(temporary)
        .is_none_or(|name| name.starts_with('<'));
    let this_slot: Option<(u16, String)> = match &**value {
        Expr::This {
            target: kt_front::fir::ThisTarget::Class(class),
            ..
        } if unnamed && code.this_class.as_deref() == Some(class.internal_name().as_str()) => code
            .this_slot
            .map(|slot| (slot, format!("L{};", class.internal_name()))),
        Expr::This {
            target: kt_front::fir::ThisTarget::Receiver(key),
            ty,
            ..
        } if unnamed && !code.inline_receivers.contains_key(key) => {
            match (code.receiver, descriptor(ty)) {
                (Some(slot), Ok(descriptor)) => Some((slot, descriptor)),
                _ => None,
            }
        }
        _ => None,
    };
    let this_subject = this_slot.is_some();
    // A named subject (`when (val first = o)`) is always stored to its own slot, as kotlinc's variable is
    // (derived from kotlinc output, probes: `one`, `constInt`, `enumSub`), so it is not a local read in place.
    let named = code
        .names
        .get(temporary)
        .is_some_and(|name| !name.starts_with('<'));
    let value_local = matches!(&**value, Expr::GetLocal { id, .. } if code.slots.contains_key(id));
    let local = !named && (this_subject || value_local);
    // A named subject of a local is the copy stored by the value's lowering below (`copied`).
    let copied = named && value_local;
    // An enum subject, whose conditions name entries, switches through its mapping.
    let enum_class = branches
        .iter()
        .flat_map(|branch| branch.conditions.iter())
        .find_map(|condition| crate::enum_when::entry_condition(condition, *temporary))
        .map(|(class, _)| class);
    // A nullable enum subject whose only enum condition is `null` (`when (x) { null -> ..; else -> .. }`) maps
    // through the enum's array too; an `else` alone does not (derived from kotlinc output: fixture
    // `whennullonly15u41i1c`, and a probe with `else` only, which has no `ordinal()` call).
    let enum_class = enum_class.or_else(|| {
        let has_null = branches
            .iter()
            .flat_map(|branch| branch.conditions.iter())
            .any(|condition| crate::enum_when::null_condition(condition, *temporary));
        match value.ty() {
            Type::Class { id, .. }
                if has_null && is_nullable(&value.ty()) && facades.is_enum(&id.internal_name()) =>
            {
                Some(id.internal_name())
            }
            _ => None,
        }
    });
    let named_subject = code
        .names
        .get(temporary)
        .filter(|name| !name.starts_with('<'))
        .cloned();
    // Single-condition `when (x) { 443 -> a; else -> b }` where `x` is a nullable boxed `Int?`
    // (`Ljava/lang/Integer;`) and not a local/named variable: kotlinc avoids storing `x` in a slot,
    // saving the primitive `Int` instead and unboxing `x` on the stack.
    if named_subject.is_none()
        && !local
        && descriptor(&value.ty()).as_deref() == Ok("Ljava/lang/Integer;")
        && branches.len() == 2
        && branches[0].conditions.len() == 1
        && branches[1].conditions.is_empty()
        && let Ok(InstanceCheck::Equals(rhs, false)) =
            instance_check(&branches[0].conditions[0], *temporary)
        && descriptor(&rhs.ty()).as_deref() == Ok("I")
    {
        let else_label = code.new_label();
        let end = code.new_label();
        reference_equality(
            code,
            facades,
            kt_front::fir::EqualityOperator::Equals,
            value,
            rhs,
            else_label,
            false,
        )?;
        if !matches!(branches[0].body, Expr::Block { .. }) {
            code.line(branches[0].line);
        }
        when_branch(code, facades, &branches[0].body, result)?;
        if !ends_with_return(&branches[0].body) {
            code.insn(Insn::Jump(op::GOTO, end));
        }
        code.mark(else_label);
        if !matches!(branches[1].body, Expr::Block { .. }) {
            code.line(branches[1].line);
        }
        when_branch(code, facades, &branches[1].body, result)?;
        code.mark(end);
        code.free_temporaries(saved);
        return Ok(result.unwrap_or("V").to_owned());
    }
    if named_subject.is_none()
        && !local
        && let Some(enum_class) = enum_class
    {
        let descriptor = expression(code, facades, value)?;
        let owner = code.owner.clone();
        code.unit_when = unit_when;
        let unit_switch = crate::enum_when::enum_when(
            code,
            facades,
            *temporary,
            None,
            &descriptor,
            branches,
            result,
            exhaustive,
            line,
            &owner,
            &enum_class,
            is_nullable(&value.ty()),
        )?;
        code.free_temporaries(saved);
        return Ok(switch_value(unit_switch, result));
    }
    let subject_scope = named_subject.as_ref().map(|_| code.open_scope());
    // An `Int` subject that is not a local and is read by a range condition (`in 0..50`) is stored to a temporary
    // (named or not), as the range reads it more than once: kotlinc's `istore_2; iload_2; if_icmpgt` for a named
    // `val v = scores[i]`, a property `m.total` and an expression `scores[i]` (derived from kotlinc output: fixture
    // whenrange15u37c). Each range is then tested as for a local subject.
    let range_temp = !local
        && descriptor(&value.ty()).is_ok_and(|d| d == "I")
        && branches
            .iter()
            .flat_map(|branch| branch.conditions.iter())
            .any(|condition| case_value(condition, *temporary).is_err());
    // A `Boolean` subject that is a branch condition with only `else` is tested by jumps to the `else` body, which
    // follows: kotlinc does not materialize it (`iload_0; ifeq 8; iload_1; ifeq 8; iconst_1` for `when (c && d) { else -> 1 }`).
    // The `when` line keeps an optional `nop` after the jumps (probe h2, a multi-line subject). Derived from kotlinc
    // output (probes a1, a2, b1, b2, c1, c2, d1, d2, e1, e3, g1, g4, g6, g7, g8, h1, h2, row 15u22b3baa); no upstream path cited.
    if named_subject.is_none()
        && boolean_check_count(branches) == 0
        && descriptor(&value.ty()).is_ok_and(|d| d == "Z")
        && is_branch_condition(value)
    {
        let body = code.new_label();
        code.line(line);
        jump(code, facades, value, body, false)?;
        code.mark(body);
        code.line(line);
        code.optional_nop();
        let else_index = branches
            .iter()
            .position(|branch| branch.conditions.is_empty());
        when_fallback(
            code, facades, branches, else_index, result, exhaustive, line,
        )?;
        code.free_temporaries(saved);
        return Ok(result.unwrap_or("V").to_owned());
    }
    let (slot, descriptor) = match &**value {
        _ if this_slot.is_some() => this_slot.clone().expect("the subject is a this in a slot"),
        // A shared local's slot holds its `Ref` cell, not its value (row 15r44g): read it as an expression.
        Expr::GetLocal { id, .. }
            if code.slots.contains_key(id) && !code.shared_locals.contains(id) && !named =>
        {
            code.slot_of(*id)?
        }
        // An unnamed `Int` or `Char` subject that is an expression stays on the stack: no branch can read it, so kotlinc
        // switches on the value without a temporary (`when (size) { 0 -> .. }`; a `Char` property `ins.op` or `s[i]`,
        // derived from kotlinc output, probe `b40` `Vm.run`: `getOp; lookupswitch`, row 15u43o).
        other
            if named_subject.is_none()
                && !range_temp
                && crate::code::descriptor(&other.ty()).is_ok_and(|d| d == "I" || d == "C") =>
        {
            // An erased generic member (`pair.first` of a `Pair<Int, _>`) is unboxed to its `Int` first, as kotlinc
            // reads it (`getFirst; checkcast Number; intValue; tableswitch`, probe `w1`).
            let pushed = expression(code, facades, other)?;
            let descriptor = unbox_erased_operand(code, other, pushed)?;
            (u16::MAX, descriptor)
        }
        // A `Boolean` expression read by one check stays on the stack (`when (p > 1) { true -> .. }`): kotlinc
        // materializes it and compares it with the constant, no temporary (derived from kotlinc output, probe
        // `p4`, `g2`: `iload_0; iconst_1; if_icmple; iconst_1; goto; iconst_0; iconst_1; if_icmpne`). Two or more
        // checks store it (see `boolean_when`).
        // A call with only `else` is evaluated and popped (`boolean_when`, probe b2, row 15u22b3bb). So is a reference
        // `==` (`Intrinsics.areEqual`) and an `is` (`instanceof`), which kotlinc does not branch on (probes e2, f1, row 15u22b3baa).
        other
            if named_subject.is_none()
                && (boolean_check_count(branches) == 1
                    || (boolean_check_count(branches) == 0
                        && matches!(
                            other,
                            Expr::Call { .. } | Expr::Equality { .. } | Expr::TypeOp { .. }
                        )))
                && crate::code::descriptor(&other.ty()).is_ok_and(|d| d == "Z") =>
        {
            expression(code, facades, other)?;
            (u16::MAX, "Z".to_owned())
        }
        other => {
            let mut descriptor = expression(code, facades, other)?;
            // A named subject (`when (val p = lens(r))`) is a variable of the value's type: an
            // erased generic result is cast to it before the store (kotlinc's `visitVariable`).
            if named_subject.is_some()
                && descriptor == OBJECT_DESCRIPTOR
                && let Ok(wanted) = self::descriptor(&other.ty())
                && wanted.starts_with('L')
                && wanted != OBJECT_DESCRIPTOR
            {
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    wanted[1..wanted.len() - 1].to_owned(),
                ));
                descriptor = wanted;
            }
            let slot = code.temporary(&descriptor);
            code.store(&descriptor, slot);
            if let Some(name) = &named_subject {
                let after = code.here();
                code.name_local(name, &descriptor, slot, after);
            }
            (slot, descriptor)
        }
    };
    // An `Int` subject over a local with a condition that is not a constant (`in 3..5`, `!in 6..9`) is not a
    // switch: kotlinc copies the subject to a temporary and tests each condition in turn, as
    // `if_icmpeq` for a constant and a materialized range value with `ifeq`/`ifne` (derived from kotlinc
    // output: fixture whenin15u10, `iload_0; istore_1`, then `iload_1; iconst_1; if_icmpeq`).
    // A `Char` subject takes the same path, as an `int` copy (kotlinc's `iload_0; istore_1`). A `Long` subject
    // takes it only with range conditions alone (`in 1L..5L`): `lload_0; lstore_2`, then `lcmp` tests (derived from
    // kotlinc output, fixture whenchar15u34); a `Long` equality is not measured and is refused below.
    let conditions = || branches.iter().flat_map(|branch| branch.conditions.iter());
    let long_ranges_only = conditions().all(|condition| {
        matches!(condition, Expr::Call { function, dispatch: Some(range), args, in_operator, .. }
            if int_range_contains(function.name.as_ref(), range, args, *in_operator).is_some())
    });
    // A `Long` subject with constant conditions (`1L, 2L -> ..`) is tested the same way: `lload_0; lstore_2`, then
    // `lload_2; lconst_1; lcmp; ifeq` per constant, the last of a branch `ifne` to the next check. Derived from
    // kotlinc output (probe `34f`: `when (x) { 1L, 2L -> .. 3L -> .. else -> .. }`).
    let long_equalities_only = conditions().all(|condition| {
        or_leaves(condition).iter().all(|leaf| {
            matches!(leaf, Expr::Equality {
                operator: kt_front::fir::EqualityOperator::Equals,
                right,
                ..
            } if matches!(&**right, Expr::Const { value: kt_front::fir::Constant::Long(_), .. }))
        })
    });
    // A `Long` subject with both kinds of condition (`0L -> ..; 1L, 2L -> ..; in 4L..100L -> ..`): each constant is
    // an `lcmp` test and each range a materialized value, as kotlinc makes them (derived from kotlinc output,
    // probe `y`, fixture whenlongmix15u34f1).
    let long_mixed = conditions().all(|condition| {
        or_leaves(condition).iter().all(|leaf| {
            matches!(leaf, Expr::Equality {
                operator: kt_front::fir::EqualityOperator::Equals,
                right,
                ..
            } if matches!(&**right, Expr::Const { value: kt_front::fir::Constant::Long(_), .. }))
                || matches!(leaf, Expr::Call { function, dispatch: Some(range), args, in_operator, .. }
                    if int_range_contains(function.name.as_ref(), range, args, *in_operator).is_some()
                        && matches!(self::descriptor(&range_low(range).ty()).as_deref(), Ok("J")))
        })
    });
    if (descriptor == "I"
        || descriptor == "C"
        || (descriptor == "J" && (long_ranges_only || long_equalities_only || long_mixed)))
        && local
        && named_subject.is_none()
        && slot != u16::MAX
        && conditions().any(|condition| case_value(condition, *temporary).is_err())
    {
        code.load(&descriptor, slot);
        let copy = code.temporary(&descriptor);
        code.store(&descriptor, copy);
        code.alias(*temporary, copy, &descriptor);
        conditional_when(code, facades, branches, result, exhaustive, line, false)?;
        code.free_temporaries(saved);
        return Ok(result.unwrap_or("V").to_owned());
    }
    // An `Int` subject stored by `range_temp` is read in place: its temporary is an alias of the slot, with no copy
    // (kotlinc reads `iload_2` for each range of `when (val v = scores[i])`).
    if range_temp && slot != u16::MAX && descriptor == "I" {
        code.alias(*temporary, slot, "I");
        conditional_when(code, facades, branches, result, exhaustive, line, false)?;
        if let Some(scope) = subject_scope {
            let end = code.here();
            code.close_scope(scope, end);
        }
        code.free_temporaries(saved);
        return Ok(result.unwrap_or("V").to_owned());
    }
    // `when (p) { null -> null; else -> p.E }` over a local: the safe call `p?.E` on the subject
    // (`aload; dup; ifnull`). A named subject (`when (val q = p)`) is a copy of `p` in a slot of its
    // own, with its name, which the safe call reads.
    let rewritten = if (local || copied) && descriptor.starts_with('L') {
        let subject = match &named_subject {
            Some(_) => Expr::GetLocal {
                id: *temporary,
                ty: value.ty(),
                line,
            },
            None => (**value).clone(),
        };
        null_when_as_safe_call(*temporary, &subject, branches)
    } else {
        None
    };
    if let Some(safe) = rewritten {
        if copied {
            code.alias(*temporary, slot, &descriptor);
        }
        let pushed = expression(code, facades, &safe)?;
        if let Some(scope) = subject_scope {
            let end = code.here();
            code.close_scope(scope, end);
        }
        code.free_temporaries(saved);
        return Ok(pushed);
    }
    // kotlinc stores an unnamed subject in a temporary (`tmp0_subject`) that its temporary-value
    // elimination removes when the subject is read in place (a local, or an `Int` value switched on
    // from the stack); the slot stays reserved while the branches are generated, and is dropped by
    // `removeUnusedLocalVariables` only when nothing else of the method uses it (a later local
    // takes the next slot: `when (s) { 0 -> 0; else -> { val u = 7; u } }` after an inline call
    // that put its marker in that slot).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
    let condition_count: usize = branches.iter().map(|branch| branch.conditions.len()).sum();
    if named_subject.is_none()
        && ((slot == u16::MAX && descriptor != "Z")
            || (local
                && (descriptor == "I"
                    || descriptor == "C"
                    || (descriptor.starts_with('L')
                        && descriptor != "Ljava/lang/String;"
                        && enum_class.is_none()
                        && condition_count < 2))))
    {
        let phantom = if slot == u16::MAX {
            "I"
        } else {
            descriptor.as_str()
        };
        let phantom = phantom.to_owned();
        code.temporary(&phantom);
    }
    // A `Boolean` subject is tested by `if`s (see `boolean_when`).
    if descriptor == "Z" {
        boolean_when(
            code,
            facades,
            *temporary,
            slot,
            local,
            named_subject.is_some(),
            branches,
            result,
            exhaustive,
            line,
        )?;
        if let Some(scope) = subject_scope {
            let end = code.here();
            code.close_scope(scope, end);
        }
        code.free_temporaries(saved);
        return Ok(result.unwrap_or("V").to_owned());
    }
    // Set when a switch took a `Unit` value (its branches each push their `Unit`).
    let mut unit_switch = false;
    // A `Char` subject is switched on as an `int` (`lookupswitch` over the char codes, fixture whenchar15u34).
    if descriptor == "I" || descriptor == "C" {
        // An `Int` subject that expanded inline (`when (c.code)`) leaves kotlinc's last line reset:
        // the `when`'s line is marked after the subject, and a single case's `nop` keeps that entry.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
        let subject_mark = (slot == u16::MAX && expands_inline(value) && line != 0).then_some(line);
        code.unit_when = unit_when;
        unit_switch = int_when(
            code,
            facades,
            *temporary,
            slot,
            branches,
            result,
            subject_mark,
        )?;
    } else if let Some(enum_class) = enum_class {
        let owner = code.owner.clone();
        code.unit_when = unit_when;
        unit_switch = crate::enum_when::enum_when(
            code,
            facades,
            *temporary,
            Some(slot),
            &descriptor,
            branches,
            result,
            exhaustive,
            line,
            &owner,
            &enum_class,
            is_nullable(&value.ty()),
        )?;
    } else if descriptor == "Ljava/lang/String;"
        && !is_nullable(&value.ty())
        && let Some(cases) = string_switch_cases(
            branches.iter().enumerate().flat_map(|(index, branch)| {
                branch
                    .conditions
                    .iter()
                    .map(move |condition| (index, condition))
            }),
            *temporary,
        )
    {
        code.unit_when = unit_when;
        unit_switch = string_when(
            code,
            facades,
            *temporary,
            (slot, local),
            branches,
            &cases,
            result,
        )?;
    } else if descriptor.starts_with('L') {
        instance_when(
            code,
            facades,
            *temporary,
            (slot, descriptor),
            local,
            branches,
            result,
            exhaustive,
            line,
        )?;
    } else {
        return Err("a when over this type is not lowered yet".to_owned());
    }
    if let Some(scope) = subject_scope {
        let end = code.here();
        code.close_scope(scope, end);
    }
    code.free_temporaries(saved);
    Ok(switch_value(unit_switch, result))
}

/// A `when` over a platform `Int!`/`Long!` call with constant conditions (`when (ai(n)) { 1 -> .. }`).
/// With two or more checks kotlinc stores the wrapper in a temporary and reads it at each check; with one
/// check it stays on the stack. Each check is the `==` of a platform left operand (`platform_left_tail`):
/// `dup; ifnonnull; pop; goto next; intValue; iload; if_icmpne next`. Derived from kotlinc output (fixture
/// platwhen15r35aq13: `astore_1` then `aload_1; iconst_2; istore_2; dup; ifnonnull`; one check: `iconst_1;
/// istore_1; dup; ifnonnull`). A subject that is a local, or a condition that is not a constant, is refused.
#[allow(clippy::too_many_arguments)]
pub(super) fn platform_when<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    temporary: LocalId,
    value: &Expr<'a>,
    branches: &[kt_front::fir::WhenBranch<'a>],
    result: Option<&str>,
    exhaustive: bool,
    line: u32,
) -> Result<String, String> {
    let refused =
        "a `when` over a platform `Int!`/`Long!` of this shape is not lowered yet (row 15r35aq13)";
    // A platform local is read as its wrapper (row 15r35aq13a): kotlinc reads `aload_0` as the subject.
    let local = matches!(value, Expr::GetLocal { id, .. }
        if matches!(code.types.get(id), Some(Type::Flexible(..))));
    if !matches!(value, Expr::Call { .. }) && !local {
        return Err(refused.to_owned());
    }
    let mut checks = 0;
    for condition in branches.iter().flat_map(|branch| branch.conditions.iter()) {
        let Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } = condition
        else {
            return Err(refused.to_owned());
        };
        if !matches!(&**left, Expr::GetLocal { id, .. } if *id == temporary)
            || !matches!(
                &**right,
                Expr::Const {
                    value: kt_front::fir::Constant::Int(_) | kt_front::fir::Constant::Long(_),
                    ..
                }
            )
        {
            return Err(refused.to_owned());
        }
        checks += 1;
    }
    if checks == 0 {
        return Err(refused.to_owned());
    }
    let saved = code.save_slots();
    let pushed = platform_wrapper_operand(code, facades, value)?;
    let subject_ty = value.ty();
    if pushed != crate::lambda::boxed(&descriptor(&subject_ty)?) {
        return Err(refused.to_owned());
    }
    // The subject reads: a temporary (two or more checks) or the value on the stack (one check).
    let subject = if checks >= 2 {
        let slot = code.temporary(&pushed);
        code.store(&pushed, slot);
        code.alias(temporary, slot, &pushed);
        Expr::GetLocal {
            id: temporary,
            ty: subject_ty.clone(),
            line: 0,
        }
    } else {
        code.stacked = Some(pushed);
        Expr::GetLocal {
            id: crate::code::STACKED,
            ty: subject_ty.clone(),
            line: 0,
        }
    };
    let rewritten: Vec<kt_front::fir::WhenBranch<'a>> = branches
        .iter()
        .map(|branch| {
            let mut branch = branch.clone();
            for condition in &mut branch.conditions {
                if let Expr::Equality { left, .. } = condition {
                    **left = subject.clone();
                }
            }
            branch
        })
        .collect();
    conditional_when(code, facades, &rewritten, result, exhaustive, line, false)?;
    code.free_temporaries(saved);
    Ok(result.unwrap_or("V").to_owned())
}

/// The comparisons of a branch condition: `a || b` is its two leaves (a subject-less `when` has `||` inside
/// one condition, where a `when` over a subject lists them).
pub(super) fn or_leaves<'b, 'a>(condition: &'b Expr<'a>) -> Vec<&'b Expr<'a>> {
    match condition {
        Expr::Or { left, right, .. } => {
            let mut leaves = or_leaves(left);
            leaves.extend(or_leaves(right));
            leaves
        }
        _ => vec![condition],
    }
}

/// The local a subject-less `when` switches on: every condition (`||` leaves included) is `local == constant`
/// on the same `Int` or `Char` local, with two or more distinct constants (one constant is an `if` chain, as
/// before). The local's slot is returned; a captured or shared local is not switched on here.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:SwitchGenerator.generate
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:generatePrimitiveSwitch
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:IntSwitch.shouldOptimize
pub(super) fn switch_variable(
    code: &Code<'_>,
    branches: &[kt_front::fir::WhenBranch<'_>],
) -> Option<(LocalId, u16)> {
    let mut variable: Option<LocalId> = None;
    let mut values: Vec<i32> = Vec::new();
    for condition in branches
        .iter()
        .flat_map(|branch| branch.conditions.iter())
        .flat_map(or_leaves)
    {
        let Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } = condition
        else {
            return None;
        };
        let (Expr::GetLocal { id, .. }, Expr::Const { value, .. }) = (&**left, &**right) else {
            return None;
        };
        if variable.is_some_and(|known| known != *id) {
            return None;
        }
        variable = Some(*id);
        let value = match value {
            kt_front::fir::Constant::Int(value) => *value,
            // A `Char` constant is its code, as the `Char` local is switched on as an `int`.
            kt_front::fir::Constant::Char(value) => i32::from(*value),
            _ => return None,
        };
        if !values.contains(&value) {
            values.push(value);
        }
    }
    let variable = variable?;
    if values.len() < 2 || code.shared_locals.contains(&variable) {
        return None;
    }
    let (slot, descriptor) = code.slots.get(&variable)?;
    (descriptor == "I" || descriptor == "C").then_some((variable, *slot))
}

/// The local a subject-less `when` switches on as a `String`: every condition (`||` leaves included) is
/// `local == "constant"` on one non-null `String` local, in more than two hash buckets (`string_switch_cases`,
/// as for a `when` over the subject). Returns the local, its slot and the cases.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:SwitchGenerator.generate
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:generatePrimitiveSwitch
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:StringSwitch.shouldOptimize
pub(super) fn string_switch_variable(
    code: &Code<'_>,
    branches: &[kt_front::fir::WhenBranch<'_>],
) -> Option<(LocalId, u16, StringCases)> {
    let leaves = || {
        branches.iter().enumerate().flat_map(|(index, branch)| {
            branch
                .conditions
                .iter()
                .flat_map(or_leaves)
                .map(move |condition| (index, condition))
        })
    };
    // The subject is the left side of the first condition, a non-null `String` local.
    let (_, first) = leaves().next()?;
    let Expr::Equality {
        operator: kt_front::fir::EqualityOperator::Equals,
        left,
        ..
    } = first
    else {
        return None;
    };
    let Expr::GetLocal { id, ty, .. } = &**left else {
        return None;
    };
    if is_nullable(ty) || code.shared_locals.contains(id) {
        return None;
    }
    let variable = *id;
    let (slot, descriptor) = code.slots.get(&variable)?;
    if descriptor != "Ljava/lang/String;" {
        return None;
    }
    let cases = string_switch_cases(leaves(), variable)?;
    Some((variable, *slot, cases))
}

/// `when` over an `Int` subject. One constant is an `if`; two or more are a `tableswitch`, or a
/// `lookupswitch` when the constants are sparse (the table would be more than twice the cases).
/// The line entry of a `when` entry's body. A call in a statement `when` gets its own entry at its offset even when
/// the line is the last one's; a value or an assignment does not (kotlinc 2.4.21 probes: `when (x) { 1 -> println(..)
/// 2 -> println(..) else -> println(..) }` on one line has an entry per entry; `val v = when (x) { 1 -> 5 else -> 6 }`
/// has none for the `else`). The first entry of the `when` has none: its line is the `when`'s own (probe `q.kt`, `a`:
/// `line 2: 0`, then `36` and `48`, not `24`). Fixtures `wholine15u41k1bbd`.
/// The line entry of an `else` branch that is not a block. A `Unit` branch before it writes no code, so an `else` on
/// the last entry's line gets none (derived from kotlinc output, probes `s1`, `v1`: `when (n) { 1 -> Unit; else ->
/// println(n) }` on one line has no entry at the `else`).
pub(super) fn after_unit_on_last_line(
    code: &Code<'_>,
    branches: &[kt_front::fir::WhenBranch<'_>],
    index: usize,
) -> bool {
    index > 0
        && super::jump::is_unit_value_branch(&branches[index - 1].body)
        && code.last_line() == Some(branches[index].line)
}

/// The line entry of an `else` branch that is not a block (see `after_unit_on_last_line`).
pub(super) fn else_entry_line(
    code: &mut Code<'_>,
    branches: &[kt_front::fir::WhenBranch<'_>],
    index: usize,
) {
    if !after_unit_on_last_line(code, branches, index) {
        code.line(branches[index].line);
    }
}

pub(super) fn when_entry_line<'a>(
    code: &mut Code<'a>,
    result: Option<&str>,
    branch: &kt_front::fir::WhenBranch<'a>,
    own: bool,
) {
    if own && result.is_none() && matches!(branch.body, Expr::Call { .. }) {
        code.line_branch(branch.line);
    } else {
        code.line(branch.line);
    }
}

pub(super) fn int_when<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    temporary: LocalId,
    slot: u16,
    branches: &[kt_front::fir::WhenBranch<'a>],
    result: Option<&str>,
    subject_mark: Option<u32>,
) -> Result<bool, String> {
    let unit_wanted = std::mem::take(&mut code.unit_when);
    let mut unit_switched = false;
    // A `Char` local switched on as an `int` keeps its `Char` descriptor: the switch reads the local's slot, and the
    // local is still read as a `char` (a template appends `append(C)`, row 15u39e2a). Derived from kotlinc output, probe `e2a`.
    let descriptor = match code.slots.get(&temporary) {
        Some((_, descriptor)) if descriptor == "C" => "C",
        _ => "I",
    };
    code.alias(temporary, slot, descriptor);
    // The `when`'s line, marked after a stacked subject: a single case's `nop` carries it (kotlinc's
    // `visitWhen` emits the `nop` for `IrStatementOrigin.WHEN`; the entry keeps it from cleanup).
    let mark_subject = |code: &mut Code<'a>, single: bool| {
        if let Some(line) = subject_mark {
            let mapped = code.map_line(line);
            code.line_mark(mapped);
            if single {
                code.op(op::NOP);
            }
        }
    };
    let mut cases: Vec<(i32, usize)> = Vec::new();
    let mut else_index = None;
    for (index, branch) in branches.iter().enumerate() {
        if branch.conditions.is_empty() {
            else_index = Some(index);
        }
        for condition in branch.conditions.iter().flat_map(or_leaves) {
            let value = case_value(condition, temporary)?;
            if !cases.iter().any(|(case, _)| *case == value) {
                cases.push((value, index));
            }
        }
    }
    let end = code.new_label();
    let else_label = code.new_label();
    let labels: Vec<usize> = branches.iter().map(|_| code.new_label()).collect();
    let mut reachable = vec![false; branches.len()];
    for (_, index) in &cases {
        reachable[*index] = true;
    }
    let last_reachable = reachable.iter().rposition(|&reached| reached);
    let exit_is_next = |index: usize| else_index.is_none() && Some(index) == last_reachable;

    // A subject left on the stack (`slot` is `u16::MAX`) is not loaded.
    let stacked = slot == u16::MAX;
    if cases.len() > 1 {
        code.switch_lowered += 1;
        // A switched `Unit` value: each branch leaves its own `Unit` on the stack (`when_branch` pushes it).
        let result = if unit_wanted {
            Some(UNIT_DESCRIPTOR)
        } else {
            result
        };
        unit_switched = unit_wanted;
        if !stacked {
            code.load("I", slot);
        }
        mark_subject(code, false);
        let mut sorted: Vec<(i32, usize)> = cases
            .iter()
            .map(|&(value, index)| (value, labels[index]))
            .collect();
        sorted.sort_by_key(|&(value, _)| value);
        let low = sorted[0].0;
        let high = sorted[sorted.len() - 1].0;
        let range = i64::from(high) - i64::from(low) + 1;
        if range > 2 * sorted.len() as i64 {
            code.insn(Insn::LookupSwitch {
                default: else_label,
                keys: sorted.iter().map(|&(value, _)| value).collect(),
                labels: sorted.iter().map(|&(_, label)| label).collect(),
            });
        } else {
            let targets = (0..range)
                .map(|offset| {
                    let value = (i64::from(low) + offset) as i32;
                    sorted
                        .iter()
                        .find(|(case, _)| *case == value)
                        .map_or(else_label, |&(_, label)| label)
                })
                .collect();
            code.insn(Insn::TableSwitch {
                min: low,
                max: high,
                default: else_label,
                labels: targets,
            });
        }
        for (index, branch) in branches.iter().enumerate() {
            if !reachable[index] {
                continue;
            }
            code.mark(labels[index]);
            if !matches!(branch.body, Expr::Block { .. }) {
                when_entry_line(code, result, branch, index > 0);
            }
            when_branch(code, facades, &branch.body, result)?;
            if !ends_with_return(&branch.body)
                && !ends_with_nothing_exception(&branch.body)
                && !exit_is_next(index)
            {
                code.insn(Insn::Jump(op::GOTO, end));
            }
        }
        code.mark(else_label);
        if let Some(index) = else_index {
            // The `else` of a switched `Unit` value has an entry even as a block, and on the line of the branch before it
            // (derived from kotlinc output, probes w3, w6: `line 2: 45` after `line 2: 0`).
            if unit_switched {
                code.line_again(branches[index].line);
            } else if !matches!(branches[index].body, Expr::Block { .. }) {
                when_entry_line(code, result, &branches[index], index > 0);
            }
            when_branch(code, facades, &branches[index].body, result)?;
        }
        code.mark(end);
    } else if let Some(&(value, index)) = cases.first() {
        if !stacked {
            code.load("I", slot);
        }
        mark_subject(code, true);
        // The branch's line is marked at its compare, for a block branch too: kotlinc's entry is at the constant
        // (`line 13: 1` at `iconst_1` of `when (k) { 1 -> { t = 7 } }`, probe `p3`, row 15u41jabb).
        code.line(branches[index].line);
        if value == 0 {
            code.insn(Insn::Jump(op::IFNE, else_label));
        } else {
            code.push_int(value);
            code.insn(Insn::Jump(op::IF_ICMPNE, else_label));
        }
        code.when_then_branch = true;
        let lowered = when_branch(code, facades, &branches[index].body, result);
        code.when_then_branch = false;
        lowered?;
        match else_index {
            Some(else_at) => {
                if !ends_with_return(&branches[index].body) {
                    code.insn(Insn::Jump(op::GOTO, end));
                }
                code.mark(else_label);
                if !matches!(branches[else_at].body, Expr::Block { .. })
                    && !after_unit_on_last_line(code, branches, else_at)
                {
                    when_entry_line(code, result, &branches[else_at], else_at > 0);
                }
                code.branch_last = true;
                when_branch(code, facades, &branches[else_at].body, result)?;
                code.branch_last = false;
                code.mark(end);
            }
            None => code.mark(else_label),
        }
    } else if let Some(index) = else_index {
        code.line(branches[index].line);
        code.branch_last = true;
        when_branch(code, facades, &branches[index].body, result)?;
        code.branch_last = false;
    }
    Ok(unit_switched)
}

/// The cases of a `when` over a non-null `String` subject that kotlinc lowers as a switch on the
/// subject's `hashCode()`: every condition is `subject == "constant"`, and the constants fall in
/// more than two hash buckets (fewer stay an `if` cascade). Each case is the constant and the index
/// of its branch, in condition order, a repeated constant kept only at its first branch.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:generatePrimitiveSwitch
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:StringSwitch.shouldOptimize
pub(super) fn string_switch_cases<'b, 'a>(
    conditions: impl Iterator<Item = (usize, &'b Expr<'a>)>,
    temporary: LocalId,
) -> Option<Vec<(String, usize)>>
where
    'a: 'b,
{
    let mut cases: Vec<(String, usize)> = Vec::new();
    for (index, condition) in conditions {
        let Ok(InstanceCheck::Equals(
            Expr::Const {
                value: kt_front::fir::Constant::String(text),
                ..
            },
            false,
        )) = instance_check(condition, temporary)
        else {
            return None;
        };
        if !cases.iter().any(|(case, _)| case == text) {
            cases.push((text.clone(), index));
        }
    }
    let mut hashes: Vec<i32> = cases
        .iter()
        .map(|(text, _)| java_string_hash(text))
        .collect();
    hashes.sort_unstable();
    hashes.dedup();
    (hashes.len() > 2).then_some(cases)
}

/// `String.hashCode()`: `31 * h + c` over the UTF-16 units, wrapping.
pub(super) fn java_string_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0i32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(i32::from(unit))
    })
}

/// The order in which a `java.util.HashMap<Int, _>` built by inserting `keys` (distinct) in order
/// iterates them: by bucket (`(h ^ (h >>> 16)) & (capacity - 1)`, the capacity 16 doubled while the
/// size is above three quarters of it), then by insertion within a bucket (a resize keeps the order
/// of each bucket's split halves). Bins of eight or more keys, which `HashMap` turns into trees,
/// are not modelled.
pub(super) fn java_hash_map_order(keys: &[i32]) -> Vec<usize> {
    let mut capacity: usize = 16;
    while keys.len() > capacity / 4 * 3 {
        capacity *= 2;
    }
    let bucket = |key: i32| {
        let hash = (key ^ ((key as u32) >> 16) as i32) as u32;
        hash as usize & (capacity - 1)
    };
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by_key(|&index| bucket(keys[index]));
    order
}

/// `when` over a non-null `String` subject whose cases are constants in more than two hash buckets:
/// the subject's `hashCode()` switches to one bucket per hash, in the iteration order of kotlinc's
/// `HashMap` of the hashes; each bucket compares the subject with its constants (`String.equals`,
/// `ifne` to the branch) and then goes to the default. The branches follow, each with a `goto` to
/// the end, then the default (the `else` branch). The subject is read from a temporary, so a local
/// subject is copied first.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:StringSwitch.genSwitch
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:Switch.genBranchTargets
pub(super) fn string_when<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    temporary: LocalId,
    (mut slot, local): (u16, bool),
    branches: &[kt_front::fir::WhenBranch<'a>],
    cases: &[(String, usize)],
    result: Option<&str>,
) -> Result<bool, String> {
    code.switch_lowered += 1;
    let unit_switch = std::mem::take(&mut code.unit_when);
    // A switched `Unit` value: each branch leaves its own `Unit` on the stack (`when_branch` pushes it).
    let result = if unit_switch {
        Some(UNIT_DESCRIPTOR)
    } else {
        result
    };
    const STRING: &str = "Ljava/lang/String;";
    if local {
        code.load(STRING, slot);
        let copy = code.temporary(STRING);
        code.store(STRING, copy);
        slot = copy;
    }
    code.alias(temporary, slot, STRING);
    // The buckets: each hash with its constants, in case order.
    let mut buckets: Vec<(i32, Vec<(&str, usize)>)> = Vec::new();
    for (text, index) in cases {
        let hash = java_string_hash(text);
        match buckets.iter_mut().find(|(key, _)| *key == hash) {
            Some((_, strings)) => strings.push((text, *index)),
            None => buckets.push((hash, vec![(text, *index)])),
        }
    }
    let keys: Vec<i32> = buckets.iter().map(|(hash, _)| *hash).collect();
    let order = java_hash_map_order(&keys);
    let bucket_labels: Vec<usize> = buckets.iter().map(|_| code.new_label()).collect();
    let branch_labels: Vec<usize> = branches.iter().map(|_| code.new_label()).collect();
    let default = code.new_label();
    let end = code.new_label();

    code.load(STRING, slot);
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/String".to_owned(),
        "hashCode".to_owned(),
        "()I".to_owned(),
        false,
    ));
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:Switch.genIntSwitch
    let mut sorted: Vec<(i32, usize)> = order
        .iter()
        .map(|&bucket| (buckets[bucket].0, bucket_labels[bucket]))
        .collect();
    sorted.sort_by_key(|&(hash, _)| hash);
    let low = sorted[0].0;
    let high = sorted[sorted.len() - 1].0;
    let range = i64::from(high) - i64::from(low) + 1;
    if range > 2 * sorted.len() as i64 {
        code.insn(Insn::LookupSwitch {
            default,
            keys: sorted.iter().map(|&(hash, _)| hash).collect(),
            labels: sorted.iter().map(|&(_, label)| label).collect(),
        });
    } else {
        let labels = (0..range)
            .map(|offset| {
                let value = (i64::from(low) + offset) as i32;
                sorted
                    .iter()
                    .find(|(hash, _)| *hash == value)
                    .map_or(default, |&(_, label)| label)
            })
            .collect();
        code.insn(Insn::TableSwitch {
            min: low,
            max: high,
            default,
            labels,
        });
    }
    for &bucket in &order {
        code.mark(bucket_labels[bucket]);
        for &(text, index) in &buckets[bucket].1 {
            code.load(STRING, slot);
            code.insn(Insn::Ldc(Constant::String(text.to_owned())));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/String".to_owned(),
                "equals".to_owned(),
                "(Ljava/lang/Object;)Z".to_owned(),
                false,
            ));
            code.insn(Insn::Jump(op::IFNE, branch_labels[index]));
        }
        code.insn(Insn::Jump(op::GOTO, default));
    }
    let else_index = branches
        .iter()
        .position(|branch| branch.conditions.is_empty());
    for (index, branch) in branches.iter().enumerate() {
        // A branch whose constants all came earlier is unreachable and left out.
        if branch.conditions.is_empty() || !cases.iter().any(|&(_, case)| case == index) {
            continue;
        }
        code.mark(branch_labels[index]);
        if !matches!(branch.body, Expr::Block { .. }) {
            code.line(branch.line);
        }
        when_branch(code, facades, &branch.body, result)?;
        if !ends_with_return(&branch.body) && !ends_with_nothing_exception(&branch.body) {
            drop_branch_call_line(code, &branch.body);
            code.insn(Insn::Jump(op::GOTO, end));
        }
    }
    code.mark(default);
    if let Some(index) = else_index {
        if unit_switch {
            code.line_again(branches[index].line);
        } else if !matches!(branches[index].body, Expr::Block { .. }) {
            code.line(branches[index].line);
        }
        when_branch(code, facades, &branches[index].body, result)?;
    }
    code.mark(end);
    Ok(unit_switch)
}

/// `when` over a class subject: one `instanceof` check per branch, in order. The subject is copied
/// to a temporary only with two or more checks, as kotlinc does; each branch's line is set at its
/// check, and it jumps to the next check on failure. A branch ends with a `goto` to the end unless
/// it returns or falls into the end. An exhaustive `when` without `else` throws
/// `NoWhenBranchMatchedException` where the last check fails.
#[allow(clippy::too_many_arguments)]
pub(super) fn instance_when<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    temporary: LocalId,
    (mut slot, descriptor): (u16, String),
    local: bool,
    branches: &[kt_front::fir::WhenBranch<'a>],
    result: Option<&str>,
    exhaustive: bool,
    line: u32,
) -> Result<(), String> {
    let checks: Vec<Vec<InstanceCheck<'_, 'a>>> = branches
        .iter()
        .map(|branch| {
            branch
                .conditions
                .iter()
                .map(|condition| instance_check(condition, temporary))
                .collect::<Result<_, _>>()
        })
        .collect::<Result<_, _>>()?;
    let check_count: usize = checks.iter().map(Vec::len).sum();
    if local && check_count >= 2 {
        code.load(&descriptor, slot);
        let copy = code.temporary(&descriptor);
        code.store(&descriptor, copy);
        slot = copy;
    }
    code.alias(temporary, slot, &descriptor);
    let end = code.new_label();
    let else_index = checks.iter().position(Vec::is_empty);
    let last_check = checks.iter().rposition(|check| !check.is_empty());
    for (index, branch) in branches.iter().enumerate() {
        if checks[index].is_empty() {
            continue;
        }
        let next = code.new_label();
        // A branch with several conditions jumps to its body at the first one that holds.
        let body = code.new_label();
        for (position, check) in checks[index].iter().enumerate() {
            // `null ->` is a jump on the subject's null test, on the branch's line before the
            // subject's load (derived from kotlinc output: `when (val b = f()) { null -> .. }`
            // has `ifnonnull`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
            if let InstanceCheck::Equals(
                Expr::Const {
                    value: kt_front::fir::Constant::Null,
                    ..
                },
                negated,
            ) = check
            {
                // A local subject read in place (`when (s)`) is loaded on the `when`'s line, and
                // the branch's line is at the jump (kotlinc's subject temporary, eliminated).
                if local && check_count == 1 {
                    code.line(line);
                    code.load(&descriptor, slot);
                    code.line(branch.line);
                } else {
                    if position == 0 {
                        code.line(branch.line);
                    }
                    code.load(&descriptor, slot);
                }
                let jump = match (checks[index].len() == 1, *negated) {
                    (true, false) => op::IFNONNULL,
                    (true, true) => op::IFNULL,
                    (false, false) => op::IFNULL,
                    (false, true) => op::IFNONNULL,
                };
                code.insn(Insn::Jump(
                    jump,
                    if checks[index].len() == 1 { next } else { body },
                ));
                continue;
            }
            if check_count == 1 {
                code.load(&descriptor, slot);
                code.line(branch.line);
            } else if position == 0 {
                code.line(branch.line);
                code.load(&descriptor, slot);
            } else {
                code.load(&descriptor, slot);
            }
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Equals.kt:Equals.invoke
            // (a `null` condition is a null check of the subject: `ifnonnull` to the next branch).
            if let InstanceCheck::Equals(
                Expr::Const {
                    value: kt_front::fir::Constant::Null,
                    ..
                },
                negated,
            ) = check
            {
                let to_next = if *negated { op::IFNULL } else { op::IFNONNULL };
                if checks[index].len() == 1 {
                    code.insn(Insn::Jump(to_next, next));
                } else {
                    let to_body = if *negated { op::IFNONNULL } else { op::IFNULL };
                    code.insn(Insn::Jump(to_body, body));
                }
                continue;
            }
            let negated = match check {
                InstanceCheck::Type(class, negated) => {
                    code.insn(Insn::Type(op::INSTANCEOF, class.clone()));
                    *negated
                }
                InstanceCheck::Param(target, negated) => {
                    match reified_operand(code, facades, target) {
                        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
                        // (operation 3 is `IS`; a reified `T` of a function compiled on its own is a marker and `Object`).
                        Some(ReifiedOperand::Marker(name)) => {
                            emit_reified_marker(code, 3, &name);
                            let erased = reified_marker_erasure(code, facades, target);
                            code.insn(Insn::Type(op::INSTANCEOF, erased));
                        }
                        Some(ReifiedOperand::Bound(argument)) if !is_nullable(&argument) => {
                            code.insn(Insn::Type(op::INSTANCEOF, bound_class(&argument)?));
                        }
                        _ => {
                            return Err(
                                "a `when` branch on a nullable or unbound type parameter is not lowered yet".to_owned(),
                            );
                        }
                    }
                    *negated
                }
                InstanceCheck::Equals(object, negated) => {
                    // A primitive constant is boxed before `areEqual` (derived from kotlinc output: `when (x: Any)
                    // { 1 -> .. }` is `Integer.valueOf(1)`, then `Intrinsics.areEqual`; probe p5).
                    let pushed = expression(code, facades, object)?;
                    crate::lambda::box_value(code, &pushed);
                    code.insn(Insn::Method(
                        op::INVOKESTATIC,
                        "kotlin/jvm/internal/Intrinsics".to_owned(),
                        "areEqual".to_owned(),
                        "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
                        false,
                    ));
                    *negated
                }
            };
            if checks[index].len() == 1 {
                code.insn(Insn::Jump(if negated { op::IFNE } else { op::IFEQ }, next));
            } else {
                code.insn(Insn::Jump(if negated { op::IFEQ } else { op::IFNE }, body));
            }
        }
        if checks[index].len() > 1 {
            code.insn(Insn::Jump(op::GOTO, next));
            code.mark(body);
        }
        let falls_into_end = else_index.is_none() && Some(index) == last_check && !exhaustive;
        code.branch_last = falls_into_end;
        when_branch(code, facades, &branch.body, result)?;
        code.branch_last = false;
        if !ends_with_return(&branch.body)
            && !ends_with_nothing_exception(&branch.body)
            && !falls_into_end
        {
            drop_branch_call_line(code, &branch.body);
            code.insn(Insn::Jump(op::GOTO, end));
        }
        code.mark(next);
    }
    match else_index {
        Some(index) => {
            if !matches!(branches[index].body, Expr::Block { .. }) {
                else_entry_line(code, branches, index);
            }
            // The `else` branch of a `when` statement that is `Unit` (`else -> Unit`) writes a `nop` where the branch is;
            // the jumps to the end go past it (derived from kotlinc output, probe p1 and sweep e05: `ifeq 22; ...; goto 23;
            // 22: nop; 23: return`, for a `when (o) { is String -> n++; else -> Unit }`). A `Unit` branch with a
            // condition writes nothing (fixture unitwhen15u41j `w`: `ifne 15` with no `nop`).
            if result.is_none() && is_unit_object(&branches[index].body) {
                code.op(op::NOP);
            } else {
                code.branch_last = true;
                when_branch(code, facades, &branches[index].body, result)?;
                code.branch_last = false;
            }
        }
        None if exhaustive => {
            const NO_WHEN_BRANCH: &str = "kotlin/NoWhenBranchMatchedException";
            code.line(line);
            code.insn(Insn::Type(op::NEW, NO_WHEN_BRANCH.to_owned()));
            code.op(op::DUP);
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                NO_WHEN_BRANCH.to_owned(),
                "<init>".to_owned(),
                "()V".to_owned(),
                false,
            ));
            code.op(op::ATHROW);
        }
        None => {}
    }
    code.mark(end);
    Ok(())
}

/// The JVM internal name of a class type, such as `Shape` or `java/lang/String`.
/// The name of a type as the message of a failed cast writes it (`java.net.HttpURLConnection`,
/// `org.http4k.lens.BiDiPathLens<OUT of org.http4k.lens.BiDiPathLensSpec>`).
pub(super) fn kotlin_name(
    ty: &Type,
    code: &Code<'_>,
    facades: &Module<'_>,
) -> Result<String, String> {
    match ty {
        Type::Class {
            id, args, nullable, ..
        } => {
            let base = if id.package.is_empty() {
                format!("<root>.{}", id.relative)
            } else {
                format!("{}.{}", id.package, id.relative).replace('/', ".")
            };
            let mut text = base;
            if !args.is_empty() {
                text.push('<');
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        text.push_str(", ");
                    }
                    match arg {
                        TypeArg::Star => text.push('*'),
                        TypeArg::Type(variance, inner) => {
                            match variance {
                                Variance::In => text.push_str("in "),
                                Variance::Out => text.push_str("out "),
                                Variance::Invariant => {}
                            }
                            text.push_str(&kotlin_name(inner, code, facades)?);
                        }
                    }
                }
                text.push('>');
            }
            if *nullable {
                text.push('?');
            }
            Ok(text)
        }
        Type::Param { id, nullable, .. } => {
            let name = facades
                .type_param_name(*id)
                .unwrap_or_else(|| "T".to_owned());
            // A class of the root package is `<root>.C`, as kotlinc names it (`T of <root>.AKt.f`).
            let owner = if code.owner.is_empty() || code.owner.contains('/') {
                code.owner.replace(['/', '$'], ".")
            } else {
                format!("<root>.{}", code.owner.replace('$', "."))
            };
            let mut text = if owner.is_empty() {
                name
            } else {
                format!("{name} of {owner}")
            };
            if *nullable {
                text.push('?');
            }
            Ok(text)
        }
        Type::Flexible(lower, _) => kotlin_name(lower, code, facades),
        other => Err(format!("a cast to {other:?} is not lowered yet")),
    }
}

/// An elvis of two platform wrappers (`Integer.getInteger(p) ?: Integer.valueOf(11)`, of the primitive type `Int`) keeps
/// its value boxed: each Java call is stored as its wrapper and the elvis is not unboxed (derived from kotlinc output,
/// fixture elvis15u35k: `getInteger; dup; ifnonnull; pop; bipush 11; valueOf; astore_1`, read later with `intValue`).
pub(super) fn boxed_platform_elvis(expr: &Expr<'_>) -> bool {
    let Expr::Elvis { left, right, .. } = expr else {
        return false;
    };
    matches!(left.as_ref(), Expr::Call { function, .. } if matches!(function.origin, Origin::Java) && function.name != "valueOf")
        && matches!(right.as_ref(), Expr::Call { function, .. } if matches!(function.origin, Origin::Java))
        && matches!(left.ty(), Type::Flexible(..))
        && matches!(right.ty(), Type::Flexible(..))
        && descriptor(&expr.ty()).is_ok_and(|wanted| !wanted.starts_with('L') && wanted != "V")
}
