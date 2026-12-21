use super::*;

// `x as T` and `x as? T` of a primitive value (`Int`, `Long`, `Double`, `Char`, `Boolean`, ...) to a class type
// (`i as Number`, `c as Any`, `i as? String`). Derived from kotlinc output, probes of row 15u40j4a1a (`pa`..`pz`,
// `pq`..`pu`, `qa`..`qj`): the value is boxed, then cast; a local is checked with `checkNotNull` first when the
// target is not null; a safe cast tests the boxed value with `instanceof`, or writes the test as `INSTANCEOF_TRUE`
// (`iconst_1` after the constant condition pass) when the wrapper is statically a subtype of the target (a local
// only).
//
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingInterpreter.kt:isSafeCast
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:adaptInstruction (INSTANCEOF -> ICONST_1)

/// Whether a cast of a primitive operand to `target` is lowered here: the target is a reference class that is
/// not a value class, a type parameter, or a mutable collection (those are refused here, not lowered).
pub(super) fn is_primitive_to_reference_class(operand: &Type, target: &Type) -> bool {
    matches!(
        descriptor(operand).as_deref(),
        Ok("I" | "J" | "D" | "F" | "S" | "B" | "C" | "Z")
    ) && matches!(target, Type::Class { .. })
        && !is_value_class_type(target)
        && descriptor(target).is_ok_and(|d| d.starts_with('L'))
}

/// Whether the wrapper of the primitive `primitive` is statically a subtype of the class `internal` (`Int` is a
/// `Number`, `Comparable` and `Any`; `Char` and `Boolean` are not `Number`s).
fn wrapper_is_subtype(primitive: &str, internal: &str) -> bool {
    match internal {
        "java/lang/Object" | "java/lang/Comparable" => true,
        "java/lang/Number" => !matches!(primitive, "C" | "Z"),
        _ => false,
    }
}

/// Lowers `operand as target` (`safe == false`) or `operand as? target` (`safe == true`) of a primitive operand.
pub(super) fn primitive_to_reference_class<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operand: &Expr<'a>,
    target: &Type,
    safe: bool,
) -> Result<String, String> {
    // Discarded `as` statements are not treated as statements here (the generic `as` arm does the same).
    let _discarded = std::mem::take(&mut code.as_statement);
    let wanted = descriptor(target)?;
    let internal = class_internal_name(target)?;
    if let Type::Class { id, .. } = target
        && mutable_cast_method(&id.internal_name()).is_some()
    {
        return Err(format!(
            "a primitive value cast to the mutable collection `{internal}` is not lowered yet (row 15u40j4a1a2)"
        ));
    }
    let primitive = descriptor(&operand.ty())?;
    let nullable = is_nullable(target);
    let local = matches!(operand, Expr::GetLocal { .. });
    if !safe {
        let pushed = expression(code, facades, operand)?;
        let boxed = crate::lambda::box_value(code, &pushed);
        // A parameter or a `val` is checked against null first (`box; ldc "null cannot be cast to non-null type
        // kotlin.Number"; checkNotNull`), then loaded and boxed again. A `var`, a call or a computed value is not
        // checked (probes `pa`, `pq`, `pq2`, `pt`, `pr`, `pz`).
        let var_local =
            matches!(operand, Expr::GetLocal { id, .. } if code.var_locals.contains(id));
        if local && !nullable && !var_local {
            code.insn(Insn::Ldc(Constant::String(format!(
                "null cannot be cast to non-null type {}",
                kotlin_name(target, code, facades)?
            ))));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNull".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
            expression(code, facades, operand)?;
            crate::lambda::box_value(code, &pushed);
        }
        // The wrapper of a nullable `Int?` target is the value (no cast); any other class gets its `checkcast`
        // (`checkcast Object` included: probes `pb`, `pk`, `pm`).
        if boxed != wanted {
            code.insn(Insn::Type(op::CHECKCAST, internal));
        }
        return Ok(wanted);
    }
    // `as?`: a nullable wrapper target is the boxed value itself (probe `qg`).
    if crate::lambda::boxed(&primitive) == wanted {
        let pushed = expression(code, facades, operand)?;
        crate::lambda::box_value(code, &pushed);
        return Ok(wanted);
    }
    // A local whose wrapper is a subtype of the target: the test is the `instanceof` that kotlinc's boxing pass
    // writes as `iconst_1` after its constant condition pass, so it stays (`iconst_1; ifeq`), and the
    // `checkcast` goes unless the target is `Object` (probes `pe`, `pw`, `pl`, `qc`, `qj`; kotlinc output of
    // `val i = 5; i as? Number`: `iconst_1; ifeq`, `iload; valueOf; checkcast Number; goto; aconst_null`).
    if local && wrapper_is_subtype(&primitive, &internal) {
        let end = code.new_label();
        let null = code.new_label();
        code.op(INSTANCEOF_TRUE);
        code.insn(Insn::Jump(op::IFEQ, null));
        let pushed = expression(code, facades, operand)?;
        crate::lambda::box_value(code, &pushed);
        if internal != "java/lang/Object" {
            code.insn(Insn::Type(op::CHECKCAST, internal));
        }
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        code.op(op::ACONST_NULL);
        code.mark(end);
        return Ok(wanted);
    }
    // `as? Any` (nullable or not) of a computed value is the boxed value (probe `qa`; kotlinc's null test of a
    // box is removed, `(i + 1) as? Any?` is `valueOf` alone: row 15u40j4a1a3).
    if !local && internal == "java/lang/Object" {
        let pushed = expression(code, facades, operand)?;
        crate::lambda::box_value(code, &pushed);
        return Ok(wanted);
    }
    // A computed value is boxed once into a temporary that both the test and the cast read (probes `pj`, `pu`,
    // `qi`; a nullable class target such as `Number?` has the same shape: row 15u40j4a1a3). A local is below.
    if !local {
        let pushed = expression(code, facades, operand)?;
        let boxed = crate::lambda::box_value(code, &pushed);
        let slot = code.temporary(&boxed);
        code.store(&boxed, slot);
        let end = code.new_label();
        let null = code.new_label();
        code.load(&boxed, slot);
        code.insn(Insn::Type(op::INSTANCEOF, internal.clone()));
        code.insn(Insn::Jump(op::IFEQ, null));
        code.load(&boxed, slot);
        code.insn(Insn::Type(op::CHECKCAST, internal));
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        code.op(op::ACONST_NULL);
        code.mark(end);
        return Ok(wanted);
    }
    // A local whose wrapper is not a subtype of the target is tested on a fresh box (probes `pf`, `qd`).
    let end = code.new_label();
    let null = code.new_label();
    let pushed = expression(code, facades, operand)?;
    crate::lambda::box_value(code, &pushed);
    code.insn(Insn::Type(op::INSTANCEOF, internal.clone()));
    code.insn(Insn::Jump(op::IFEQ, null));
    expression(code, facades, operand)?;
    crate::lambda::box_value(code, &pushed);
    code.insn(Insn::Type(op::CHECKCAST, internal));
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(null);
    code.op(op::ACONST_NULL);
    code.mark(end);
    Ok(wanted)
}
