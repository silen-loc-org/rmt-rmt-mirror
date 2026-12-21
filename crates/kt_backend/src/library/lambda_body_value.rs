use super::*;

/// Whether the two instructions after a call unbox its result with the library's own cast and
/// `xValue()` call, for a primitive result. Such an unboxing is dropped together with the boxing.
pub(super) fn unboxing(result: &str, following: &[Insn]) -> Option<()> {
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
pub(super) fn declared_lambda_result(function: &FunctionSymbol<'_>) -> Option<String> {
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
pub(super) fn lambda_value<'a>(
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
pub(super) fn unused_reference_parameters<'a>(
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

pub(super) fn is_unit_result(lambda: &Lambda<'_>) -> bool {
    matches!(&lambda.return_type, Type::Class { id, .. } if id.internal_name() == "kotlin/Unit")
}

pub(super) fn lambda_body_value<'a>(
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
            // An element increment (`a[i]++`, `++a[i]`) as such a tail: the prefix of a lambda with a value (`run { ++a[0] }`)
            // is a value that the call's statement pops at the join (`if (c) run { ++a[0] }` is `iaload; pop` once, no
            // `nop`), and the postfix of a `Unit` lambda with a `J` or `D` element is a statement, as an `Int` element is
            // (`also { it[0]++ }`: no load after the store). Derived from kotlinc output (`-Xno-optimize` and the default),
            // fixtures `elemtail15u36a3a` and `elemtail15u36a3b` (rows 15u36a3a, 15u36a3b).
            let element_tail = matches!(value, Expr::IncDec { target, .. }
                if matches!(&**target, Expr::Call { function, .. } if function.name == "get"));
            let prefix_value_tail = element_tail
                && matches!(value, Expr::IncDec { prefix: true, .. })
                && !is_unit_result(lambda);
            let discarded_tail =
                code.lambda_discarded && matches!(value, Expr::IncDec { .. }) && !prefix_value_tail;
            let also_tail = also_block && matches!(value, Expr::IncDec { .. });
            // A wide last `x++` (`Long`, `Double`) is a value the call discards: it is returned, and the call pops it
            // (`pop2`), with no `nop` after it, as kotlinc has it (derived from kotlinc output, probes `c4l`, `c4dt`, `c4lp`).
            // A postfix element of a `Unit` lambda is the exception: it is a statement (see above).
            let unit_postfix_element = element_tail
                && is_unit_result(lambda)
                && matches!(value, Expr::IncDec { prefix: false, .. });
            let wide_tail = discarded_tail
                && !unit_postfix_element
                && matches!(value, Expr::IncDec { ty, .. } if matches!(crate::code::descriptor(ty).as_deref(), Ok("J" | "D")));
            code::lambda_statements(code, facades, rest)?;
            // The last statement of the body follows an inline call (`it[0] = 0L; it[1] = seed` in `also`): the
            // expansion reset the line, so the value's line is written again at its position.
            let after_inline = std::mem::take(&mut code.after_inline_call) && !rest.is_empty();
            if wide_tail {
                code.line(value.line());
                code.inline_tail_increment = true;
                code.inline_tail_unit = is_unit_result(lambda);
                let pushed = expression(code, facades, value);
                code.inline_tail_increment = false;
                code.inline_tail_unit = false;
                return pushed;
            }
            if discarded_tail || also_tail {
                code.statement_increment = true;
                code.inline_tail_increment = true;
                code.inline_tail_unit = is_unit_result(lambda);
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
                code.inline_tail_unit = false;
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
            // A `Unit` `if` or `when` that ends a `Unit` lambda is discarded: it writes no join line (`code.discarded_if_at`;
            // derived from kotlinc output, probe x7: `routes.forEach { if (c) println(1) else println(2) }` has no
            // line entry at its join; a `when` tail, probe w5, is lowered as a statement with no `Unit` push).
            code.discarded_if_at = match value {
                Expr::If { .. } | Expr::When { .. }
                    if is_unit_result(lambda)
                        && matches!(value.ty(), kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Unit") =>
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
            code.discarded_if_at = 0;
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
pub(super) fn discarded_value(lambda: &Lambda<'_>, value: &Expr<'_>) -> bool {
    is_unit_result(lambda)
        && !matches!(&value.ty(), Type::Class { id, .. } if id.internal_name() == "kotlin/Unit")
        && matches!(value, Expr::Call { function, .. }
            if function.flags.inline && function.flags.body_class.is_some())
}

/// Whether the value that `insns[index]` loads is the body's return value, which a `goto` carries to a
/// `return` after the branches: a branch's value of an `if` whose merge is the `return` (`getOrPut`'s `answer`
/// as a statement, probe `h1`). Derived from kotlinc output.
pub(super) fn jumps_to_return(insns: &[Insn], index: usize) -> bool {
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
pub(super) fn primitive_of_opcode(opcode: i32) -> Option<char> {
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
