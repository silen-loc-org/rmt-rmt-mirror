use super::*;

/// The text of a template part that kotlinc folds into the neighbouring literals: a literal, a constant `Int`
/// expression (`${WIDTH * 2}`), or a reference to a `const val` (of a companion, an object or the file) whose value is known. kotlinc replaces such a reference by its
/// value before the string concatenation is lowered, so `"limit ${Gauge.LIMIT}"` is one `ldc` and `r + Report.SEP`
/// appends a `char` (derived from kotlinc output, probe constfold15u41e2 and sweep s15u41e2).
// Kotlin: compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/transformer/IrConstTransformer.kt:runConstOptimizations
pub(super) fn part_text(facades: &Module<'_>, part: &Expr<'_>) -> Option<String> {
    if let Some(text) = template_text_part(part) {
        return Some(text);
    }
    if !matches!(part, Expr::GetProperty { .. } | Expr::Call { .. }) {
        return None;
    }
    let lookup = |symbol: &kt_front::symbols::PropertySymbol<'_>| {
        const_key(symbol, &|file| facades[file].clone())
            .and_then(|(owner, name)| facades.const_value(&owner, &name))
    };
    constant_part_in(part, &lookup)
}

/// The text of a template part that is a string literal or a `null` literal: kotlinc's string conversion of
/// `null` is `"null"`, and it folds such a part into the neighbouring literals (`"a${null}b"` is `ldc "anullb"`).
/// Derived from kotlinc output (probes `tpl1`..`tpl4`: `"null=${null} nested=${"in${i * 2}ner"}"` is
/// `ldc "null=null nested=in"` followed by `i * 2` and `"ner"`).
/// A template part whose value is an inline call with a lambda (`items.sumOf { it }`), or a plain call on such a
/// value (`items.sumOf { it }.toString()`): its expansion resets kotlinc's last line, so the part's `append` is
/// marked again (row 15u43q1b). An inline call on a lambda's result (`?.let { }.orEmpty()`, `Parameters.kt`)
/// does not count: kotlinc writes no line there.
pub(super) fn template_part_inline_lambda(facades: &Module<'_>, expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Call { function, args, .. } if function.flags.inline => {
            args.iter()
                .any(|a| matches!(a, Argument::Value(Expr::Lambda(_))))
                && crate::library::invokes_lambdas_in_place(facades, function)
        }
        Expr::Call {
            dispatch,
            extension,
            ..
        } => [dispatch, extension]
            .into_iter()
            .flatten()
            .any(|receiver| has_inline_lambda_call(facades, receiver)),
        _ => false,
    }
}

pub(super) fn template_text_part(expr: &Expr<'_>) -> Option<String> {
    match expr {
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        } => Some("null".to_owned()),
        // Any literal part (`${2}`, `${1e2}`, `${'c'}`, `${true}`) folds the same way (probes `tpl2`): its string
        // conversion is the text.
        Expr::Const { value, .. } => literal_text(value),
        _ => None,
    }
}

/// The element descriptor of an array of a value class: the class itself (`UInt[]`, `[Lkotlin/UInt;`), not
/// its underlying `int`, so its elements are boxed by `box-impl` (derived from kotlinc output, fixture
/// uprint15u13f1 and sweep s15u13f1a: `listOf(u, 5u)`).
pub(super) fn value_class_element(ty: &Type) -> Option<String> {
    match ty {
        Type::Class { id, .. } if is_primitive_value_class(ty) => {
            Some(format!("L{};", id.internal_name()))
        }
        // A value class of the module over a reference (`Sku(val code: String)`): kotlinc's array is of the
        // value class, each element boxed by `box-impl` (`listOf(Sku("a"), Sku("b"))`: `anewarray Sku`,
        // `constructor-impl; box-impl; aastore`; derived from kotlinc output, row 15u39e10).
        Type::Class { id, .. } if is_value_class_type(ty) && is_module_value_class(ty) => {
            Some(format!("L{};", id.internal_name()))
        }
        // A non-null `kotlin.Result` element of an array is `kotlin/Result` too, each element boxed by `box-impl`
        // (`listOf(r, f)`: `anewarray kotlin/Result; box-impl; aastore`; derived from kotlinc output, row 15u39c5b).
        Type::Class { .. } if is_non_null_result(ty) => Some("Lkotlin/Result;".to_owned()),
        _ => None,
    }
}

/// A library value class part (`UInt`, `ULong`) of a string template, read as its underlying value, is
/// its `toString-impl(underlying)` (`"$u"` is `UInt.toString-impl(I)`). Returns whether it was written.
// Derived from kotlinc output, fixture uprint15u13f1: `iload_0; invokestatic UInt.toString-impl(I)`
// alone, and `append(Object)` of the result inside a `StringBuilder`.
/// `x as Int` (or another primitive) on an operand whose value is its wrapper or an `Object`: the operand is
/// checked for `null` when it is nullable, cast to the wrapper unless it is one already, then read with its
/// `xValue()` (derived from kotlinc output, fixture primcast15u12f).
/// The boxed value that a smart-cast local was read from, when its read is the unboxing of it (`aload; intValue`,
/// or `aload; checkcast Integer; intValue`), and the cast is to another primitive: the unboxing is taken back, so the
/// cast casts the boxed value (`aload_0; checkcast Long; longValue` for an `Int?` local smart cast to `Int`).
/// Derived from kotlinc output (probes u12f1 and u12f2b, which kotlinc runs to a `ClassCastException`).
pub(super) fn unboxed_local_rollback(
    code: &mut Code<'_>,
    pushed: &str,
    wanted: &str,
) -> Option<String> {
    if pushed == wanted
        || pushed.len() != 1
        || !matches!(wanted, "I" | "J" | "D" | "F" | "S" | "B" | "C" | "Z")
    {
        return None;
    }
    let wrapper = crate::lambda::boxed(pushed);
    let wrapper = wrapper
        .trim_start_matches('L')
        .trim_end_matches(';')
        .to_owned();
    let method = match pushed {
        "I" => "intValue",
        "J" => "longValue",
        "D" => "doubleValue",
        "F" => "floatValue",
        "S" => "shortValue",
        "B" => "byteValue",
        "C" => "charValue",
        "Z" => "booleanValue",
        _ => return None,
    };
    let length = code.insns.len();
    if length < 2 {
        return None;
    }
    let unbox = matches!(&code.insns[length - 1], Insn::Method(op::INVOKEVIRTUAL, owner, name, _, _)
        if (*owner == wrapper || owner == "java/lang/Number") && name == method);
    if !unbox {
        return None;
    }
    // `aload; intValue` (the local is `Object`-typed or the wrapper) or `aload; checkcast wrapper; intValue`.
    if matches!(&code.insns[length - 2], Insn::Var(op::ALOAD, _)) {
        code.insns.pop();
        return Some(OBJECT_DESCRIPTOR.to_owned());
    }
    if length >= 3
        && matches!(&code.insns[length - 2], Insn::Type(op::CHECKCAST, class) if *class == wrapper || class == "java/lang/Number")
        && matches!(&code.insns[length - 3], Insn::Var(op::ALOAD, _))
    {
        code.insns.pop();
        code.insns.pop();
        return Some(OBJECT_DESCRIPTOR.to_owned());
    }
    None
}

pub(super) fn primitive_cast<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operand: &Expr<'a>,
    target: &Type,
    wanted: &str,
    pushed: &str,
    operand_nullable: bool,
) -> Result<String, String> {
    let (method, result) = match wanted {
        "I" => ("intValue", "()I"),
        "J" => ("longValue", "()J"),
        "D" => ("doubleValue", "()D"),
        "F" => ("floatValue", "()F"),
        "S" => ("shortValue", "()S"),
        "B" => ("byteValue", "()B"),
        "C" => ("charValue", "()C"),
        "Z" => ("booleanValue", "()Z"),
        _ => return Err("a cast to a primitive type is not lowered yet".to_owned()),
    };
    if pushed == wanted {
        return Ok(wanted.to_owned());
    }
    if !pushed.starts_with('L') {
        return Err("a cast to a primitive type is not lowered yet".to_owned());
    }
    if operand_nullable {
        let reload = match (operand, code.insns().last()) {
            (Expr::GetLocal { .. }, Some(Insn::Var(op::ALOAD, slot))) => Some(*slot),
            _ => None,
        };
        if reload.is_none() {
            code.op(op::DUP);
        }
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
        if let Some(slot) = reload {
            code.insn(Insn::Var(op::ALOAD, slot));
        }
    }
    let wrapper = crate::lambda::boxed(wanted);
    let wrapper = wrapper
        .trim_start_matches('L')
        .trim_end_matches(';')
        .to_owned();
    if pushed != format!("L{wrapper};") {
        code.insn(Insn::Type(op::CHECKCAST, wrapper.clone()));
    }
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        wrapper,
        method.to_owned(),
        result.to_owned(),
        false,
    ));
    Ok(wanted.to_owned())
}

/// A value class of the module (`@JvmInline value class W(val x: String)`) part of a template is its
/// `toString-impl(underlying)`; a nullable one is `"null"` for a `null` value, else the same call
/// (derived from kotlinc output, fixture vctemplate15u5c2: `aload_0; toString-impl` for `W`, and
/// `aload_1; dup; ifnonnull L; pop; ldc "null"; goto E; L: toString-impl; E:` for `W?`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmStringConcatenationLowering.kt:normalizeArgument
pub(super) fn value_class_part_to_string(
    code: &mut Code<'_>,
    part: &Expr<'_>,
    descriptor: &str,
) -> bool {
    // A Java generic call of a value class (`ArrayList.get`, a platform type) is read by its lower bound.
    let ty = match part.ty() {
        Type::Flexible(lower, _) if java_value_class_call(part) => *lower,
        ty => ty,
    };
    let Type::Class { id, nullable, .. } = ty else {
        return false;
    };
    let module_class = VALUE_CLASSES.with(|table| table.borrow().contains_key(&id.internal_name()));
    match value_class_underlying(&id) {
        Some(underlying)
            if module_class
                && (underlying == descriptor
                    || (nullable
                        && underlying.starts_with('L')
                        && descriptor == format!("L{};", id.internal_name()))) =>
        {
            let to_string = Insn::Method(
                op::INVOKESTATIC,
                id.internal_name(),
                "toString-impl".to_owned(),
                format!("({underlying})Ljava/lang/String;"),
                false,
            );
            if nullable {
                let present = code.new_label();
                let end = code.new_label();
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNONNULL, present));
                code.op(op::POP);
                code.insn(Insn::Ldc(Constant::String("null".to_owned())));
                code.insn(Insn::Jump(op::GOTO, end));
                code.mark(present);
                code.insn(to_string);
                code.mark(end);
            } else {
                code.insn(to_string);
            }
            true
        }
        Some(underlying)
            if !nullable && underlying == descriptor && is_primitive_value_class(&part.ty()) =>
        {
            // After an inline expansion that reset the last line, the call writes its line again (`"${u * 2u}"`,
            // probe `t2`: kotlinc's `line 3` at `toString-impl`).
            if code.line_reset_at == Some(code.line_count()) && part.line() != 0 {
                let mapped = code.map_line(part.line());
                code.line_mark(mapped);
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                id.internal_name(),
                "toString-impl".to_owned(),
                format!("({underlying})Ljava/lang/String;"),
                false,
            ));
            true
        }
        // A non-null `kotlin.Result` part is its `Result.toString-impl(Object)`, with no box: `"$r"` is
        // `aload; toString-impl`, and `"t=$r"` appends its `String` as an `Object` (derived from kotlinc output,
        // row 15u39c: `javap` of `println("t=$r")` and `println("$r")`).
        Some(underlying)
            if !nullable && underlying == descriptor && id.internal_name() == "kotlin/Result" =>
        {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                id.internal_name(),
                "toString-impl".to_owned(),
                format!("({underlying})Ljava/lang/String;"),
                false,
            ));
            true
        }
        _ => false,
    }
}

/// A non-null `kotlin.Result` value: its value is the `Object` it wraps, and it is boxed by `Result.box-impl`
/// wherever the Kotlin type is not `Result` itself (row 15u39c).
pub fn is_non_null_result(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Result")
}

/// Whether `expr` is a nullable `kotlin.Result` held as its box (`Result<T>?`): a local declared nullable, read through
/// a smart cast or not, or an expression of the nullable type. Its value is the box, which an inline member of `Result`
/// unboxes first (row 15u39c1a, derived from kotlinc output: `aload; dup; ifnull; unbox-impl`).
pub(crate) fn is_boxed_nullable_result(code: &Code<'_>, expr: &Expr<'_>) -> bool {
    let mut expr = expr;
    while let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = expr
    {
        expr = operand;
    }
    let nullable = |ty: &Type| matches!(ty, Type::Class { id, nullable: true, .. } if id.internal_name() == "kotlin/Result");
    match expr {
        Expr::GetLocal { id, .. } if *id != STACKED => code.types.get(id).is_some_and(nullable),
        _ => nullable(&expr.ty()),
    }
}

/// A value class of the module that a template part did not lower as its `toString-impl` is refused, rather
/// than appended as its underlying value (which prints other bytes at run time).
pub(super) fn refuse_module_value_class(part: &Expr<'_>) -> Result<(), String> {
    match part.ty() {
        Type::Class { id, .. }
            if VALUE_CLASSES.with(|table| table.borrow().contains_key(&id.internal_name())) =>
        {
            Err(format!(
                "line {}: a value class in a string template is not lowered in this form (row 15u5c2)",
                part.line()
            ))
        }
        _ => Ok(()),
    }
}

/// A platform value of a primitive wrapper returned by a Java call (`ArrayDeque<Int>.peekFirst()`, type `Int!`) is a
/// template part read as its `Object`: kotlinc neither checks it nor unboxes it, so a null prints `null`. Derived
/// from kotlinc output, probes `p1`, `p4`, `p5`, `p6`, `p10`, `p11` of row 15h242a (`append(Object)` and
/// `String.valueOf(Object)`; `Int!` through a `Long` or `Char` shape prints `null` the same way).
pub(super) fn platform_wrapper_part(part: &Expr<'_>) -> bool {
    matches!(part, Expr::Call { function, .. } if matches!(function.origin, Origin::Java))
        && matches!(part.ty(), Type::Flexible(..))
        && !is_kotlin_mapped_list_get(part)
        && self::descriptor(&part.ty())
            .is_ok_and(|wanted| matches!(wanted.as_str(), "I" | "J" | "C" | "Z" | "D" | "F"))
}

/// A Java generic call of a value class of the module as a template part is read by the template
/// (`java_value_use`, row 15u40c3a). `ArrayList.get` is the Kotlin `List.get` member: `checkcast Id; unbox-impl`,
/// then `Id.toString-impl(I)` for `"t ${al.get(1)}"` (`Id(val v: Int)`), with no check (derived from kotlinc output,
/// probe `a4`). Any other Java call (`Vector.get`, `ArrayDeque.peek`, `HashMap.get`) is appended as its erased
/// `Object` (`append(Object)`, the box's `toString()`), with no cast and no check (probe `a5`).
fn expression_template_part<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    part: &Expr<'a>,
) -> Result<String, String> {
    let outer_use = code.java_value_use;
    if java_value_class_call(part) {
        let kind = if is_kotlin_mapped_list_get(part) {
            // A nullable element of a list is not measured: refused.
            let lower = match part.ty() {
                Type::Flexible(lower, _) => *lower,
                ty => ty,
            };
            if matches!(lower, Type::Class { nullable: true, .. }) {
                return Err(format!(
                    "a nullable value class read from a list get in a string template is not lowered yet (row 15u40c3a) (line {})",
                    part.line()
                ));
            }
            JavaValueUse::Unchecked
        } else if appended_java_value(part) {
            JavaValueUse::Appended
        } else {
            return Err(format!(
                "a value class of the module read from a Java generic call over a reference is not lowered in a string template yet (row 15u40c3a) (line {})",
                part.line()
            ));
        };
        code.java_value_use = Some((std::ptr::from_ref(part) as usize, kind));
    }
    let pushed = expression_keeping_wrapper(code, facades, part);
    code.java_value_use = outer_use;
    pushed
}

/// A Java call of a value class of the module over a primitive that is appended as its `Object` (see
/// `expression_template_part`). Over a reference a platform call is read null-safely (`checkcast; ifnull; unbox-impl`,
/// probe `a6`), not lowered yet: it stays refused.
fn appended_java_value(part: &Expr<'_>) -> bool {
    if !java_value_class_call(part) || is_kotlin_mapped_list_get(part) {
        return false;
    }
    let ty = match part.ty() {
        Type::Flexible(lower, _) => *lower,
        ty => ty,
    };
    matches!(&ty, Type::Class { id, .. }
        if value_class_underlying(id).is_some_and(|underlying| !underlying.starts_with(['L', '['])))
}

/// A `get(index)` of a Java list (`ArrayList<Int>.get(0)`) is the Kotlin `List.get` member, typed `E`, not a platform
/// value: kotlinc reads it as the erased value it is, unboxed (`checkcast Number; intValue; String.valueOf(I)`).
/// Derived from kotlinc output, fixture `platprint15s4i12` (`listGetTemplate`). `Vector.get` (and `Stack.get`) is a
/// platform value, appended as `Object` (lead probe `pv/main.kt` of row 15h242a).
fn is_kotlin_mapped_list_get(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, dispatch: Some(receiver), .. }
    if function.name == "get" && receiver_class(receiver).is_some_and(|class| {
        let name = class.internal_name();
        let name: &str = &name;
        matches!(
            name,
            "java/util/ArrayList" | "java/util/LinkedList" | "java/util/List"
        )
    }))
}

/// A string template. A single value is `String.valueOf`; otherwise a `StringBuilder` gets each
/// part: a one-character text as a `char`, other text as a `String`, and values by their type.
pub(super) fn template<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    parts: &[&Expr<'a>],
    template_line: u32,
) -> Result<String, String> {
    // A template whose parts are all compile-time constants is one `ldc`, also a single part.
    if let Some(text) = constant_text(facades, parts) {
        code.insn(Insn::Ldc(Constant::String(text)));
        return Ok("Ljava/lang/String;".to_owned());
    }
    if let [single] = parts {
        code.template_part = std::ptr::from_ref(*single) as usize;
        let descriptor = expression_template_part(code, facades, single);
        code.template_part = 0;
        let descriptor = descriptor?;
        let descriptor = match self::descriptor(&single.ty()) {
            Ok(wanted) if !platform_wrapper_part(single) => {
                unbox_erased_part(code, single, descriptor, &wanted)?
            }
            _ => descriptor,
        };
        // A library value class (`UInt`, `ULong`) or a value class of the module alone is its `toString-impl`,
        // with no `valueOf`.
        if value_class_part_to_string(code, single, &descriptor) {
            return Ok("Ljava/lang/String;".to_owned());
        }
        if !is_boxed_nullable_primitive(&single.ty())
            && lambda_box_local(code, single).is_none()
            && !appended_java_value(single)
        {
            refuse_module_value_class(single)?;
        }
        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmStringConcatenationLowering.kt:normalizeArgument
        // and callToString: a Byte or Short is widened to Int (`valueOf(I)`); a primitive is its own `valueOf`.
        let parameter = match descriptor.as_str() {
            "B" | "S" | "I" => "I".to_owned(),
            "C" | "J" | "F" | "D" | "Z" => descriptor,
            _ => "Ljava/lang/Object;".to_owned(),
        };
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "java/lang/String".to_owned(),
            "valueOf".to_owned(),
            format!("({parameter})Ljava/lang/String;"),
            false,
        ));
        return Ok("Ljava/lang/String;".to_owned());
    }
    let builder = "java/lang/StringBuilder";
    code.insn(Insn::Type(op::NEW, builder.to_owned()));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        builder.to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    // 23 values or more (consecutive literals counting once) are appended to a temporary builder, 23
    // at a time, each chain's result dropped.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmStringConcatenationLowering.kt:lowerConcatenationPlain
    const MAX_STRING_CONCAT_DEPTH: usize = 23;
    let is_literal = |part: &Expr<'a>| part_text(facades, part).is_some();
    let units = parts
        .iter()
        .enumerate()
        .filter(|(index, part)| !(is_literal(part) && *index > 0 && is_literal(parts[index - 1])))
        .count();
    let temporary = (units >= MAX_STRING_CONCAT_DEPTH).then(|| {
        let slot = code.temporary("Ljava/lang/StringBuilder;");
        code.store("Ljava/lang/StringBuilder;", slot);
        slot
    });
    let mut unit = 0usize;
    let mut index = 0;
    while index < parts.len() {
        if let Some(slot) = temporary
            && unit.is_multiple_of(MAX_STRING_CONCAT_DEPTH)
        {
            code.load("Ljava/lang/StringBuilder;", slot);
        }
        let part_line = parts[index].line();
        let mut changed_line = false;
        let reset_before = (code.line_reset_at, code.source_reset_at);
        let part_is_inline_lambda_value = part_text(facades, parts[index]).is_none()
            && template_part_inline_lambda(facades, parts[index]);
        let parameter = match part_text(facades, parts[index]) {
            Some(first) => {
                // Consecutive string literals from flattened templates (`"...xx" + ".${code}"`)
                // fold into one `append`, as kotlinc's `StringConcatenationLowering` folds them.
                let mut merged = first;
                while let Some(next) = parts
                    .get(index + 1)
                    .and_then(|part| part_text(facades, part))
                {
                    merged.push_str(&next);
                    index += 1;
                }
                let mut chars = merged.encode_utf16();
                match (chars.next(), chars.next()) {
                    (Some(unit), None) => {
                        code.push_int(i32::from(unit));
                        "C".to_owned()
                    }
                    _ => {
                        if part_line != 0 && part_line != template_line {
                            code.line(part_line);
                            changed_line = true;
                        }
                        code.insn(Insn::Ldc(Constant::String(merged)));
                        "Ljava/lang/String;".to_owned()
                    }
                }
            }
            None => {
                let other = parts[index];
                if part_line != 0 && part_line != template_line {
                    code.line(part_line);
                    changed_line = true;
                }
                // A nullable value class over a primitive is appended as its box, with no cast (row 15u39e12d2).
                let lambda_box = lambda_box_local(code, other).is_some();
                let platform_wrapper = platform_wrapper_part(other);
                let boxed_part =
                    is_boxed_nullable_primitive(&other.ty()) || lambda_box || platform_wrapper;
                // A mapped list `get` is read with no check of its own, as in a single-part template (kotlinc:
                // `ArrayList.get; checkcast Number; intValue; append(I)`; lead probe `pv/main.kt` of row 15h242a).
                let marked = boxed_part
                    || (is_kotlin_mapped_list_get(other)
                        && matches!(other.ty(), Type::Flexible(..)));
                if marked {
                    code.template_part = std::ptr::from_ref(other) as usize;
                }
                let descriptor = expression_template_part(code, facades, other);
                if marked {
                    code.template_part = 0;
                }
                let mut descriptor = descriptor?;
                // A `Char` part read as an `int` would be appended as a number (`'88'` for `'X'`); kotlinc appends
                // the `char`. Refused until the cause is found (row 15u39e2a: a second `c == ..` check of the same
                // `Char` local in a `when` makes its value an `int`).
                if descriptor == "I" && self::descriptor(&other.ty()).as_deref() == Ok("C") {
                    return Err(
                        "a Char template part read as an int is not lowered yet (row 15u39e2a)"
                            .to_owned(),
                    );
                }
                // A library value class part is appended as its `toString-impl` result, as an `Object`.
                let value_class_string = value_class_part_to_string(code, other, &descriptor);
                if value_class_string {
                    descriptor = OBJECT_DESCRIPTOR.to_owned();
                } else if !is_boxed_nullable_primitive(&other.ty())
                    && !lambda_box
                    && !appended_java_value(other)
                {
                    // A nullable value class over a primitive is already its box: appended as an `Object`, its
                    // `toString()` runs (derived from kotlinc output, probe t62b: `get; append(Object)`).
                    refuse_module_value_class(other)?;
                }
                // A part on another line than the template's: an `@InlineOnly` expansion on its own
                // line ends with a `nop` on that line, which kotlinc does not write before the
                // template's line (its `markLineNumberAfterInlineIfNeeded` only resets the last line).
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
                // Derived from kotlinc output: `it.s + it.str\n.orEmpty()` (`takelet15s5d`).
                if changed_line {
                    code.drop_line_start_nop();
                }
                // A generic call's erased `Object` whose type is `String` is cast and appended as
                // a `String` (kotlinc materializes the call at its type).
                // So is a generic property's (`pair.first`).
                if !value_class_string
                    && !appended_java_value(other)
                    && descriptor == OBJECT_DESCRIPTOR
                    && matches!(other, Expr::Call { .. } | Expr::GetProperty { .. })
                    && self::descriptor(&other.ty()).as_deref() == Ok("Ljava/lang/String;")
                {
                    code.insn(Insn::Type(op::CHECKCAST, "java/lang/String".to_owned()));
                    descriptor = "Ljava/lang/String;".to_owned();
                }
                // A generic member's erased `Object` of a primitive type (`pair.second` of a `Pair<String, Int>`) is
                // unboxed and appended as that primitive (kotlinc: `checkcast Number; intValue; append(I)`).
                let wanted = self::descriptor(&other.ty())?;
                // The `toString-impl` result is a `String`, not an erased value to unbox (`"${u * 2u}"`, probe `t1`).
                if !value_class_string && !platform_wrapper {
                    descriptor = unbox_erased_part(code, other, descriptor, &wanted)?;
                }
                // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmStringConcatenationLowering.kt:normalizeArgument
                // A Byte or Short is widened to Int and appended as `append(I)`.
                match descriptor.as_str() {
                    "B" | "S" => "I".to_owned(),
                    "I" | "Z" | "C" | "J" | "D" | "F" | "Ljava/lang/String;" => descriptor,
                    _ => "Ljava/lang/Object;".to_owned(),
                }
            }
        };
        index += 1;
        if changed_line && template_line != 0 {
            code.line(template_line);
        }
        // A part that expanded an inline call (`"$a${items.sumOf { it }}"`) reset kotlinc's last line, so the
        // `append` of its value writes the template's line again, as the call after an inline argument does.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
        // (derived from kotlinc output, probe `main.kt` of `target/probe-15u43q1b`: `line 4` at the `append(I)`).
        if template_line != 0
            && part_is_inline_lambda_value
            && (code.line_reset_at, code.source_reset_at) != reset_before
            && (code.source_reset_at == Some(code.line_count())
                || code.line_reset_at == Some(code.line_count()))
        {
            let mapped = code.map_line(template_line);
            code.line_mark(mapped);
        }
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            builder.to_owned(),
            "append".to_owned(),
            format!("({parameter})Ljava/lang/StringBuilder;"),
            false,
        ));
        unit += 1;
        if temporary.is_some()
            && (unit.is_multiple_of(MAX_STRING_CONCAT_DEPTH) || index >= parts.len())
        {
            code.op(op::POP);
        }
    }
    if let Some(slot) = temporary {
        code.load("Ljava/lang/StringBuilder;", slot);
    }
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        builder.to_owned(),
        "toString".to_owned(),
        "()Ljava/lang/String;".to_owned(),
        false,
    ));
    Ok("Ljava/lang/String;".to_owned())
}

pub(super) fn constant<'a>(
    code: &mut Code<'a>,
    value: &kt_front::fir::Constant,
) -> Result<String, String> {
    use kt_front::fir::Constant as C;
    match value {
        C::String(text) => {
            code.insn(Insn::Ldc(Constant::String(text.clone())));
            Ok("Ljava/lang/String;".to_owned())
        }
        C::Int(number) => {
            code.push_int(*number);
            Ok("I".to_owned())
        }
        C::Boolean(flag) => {
            code.push_int(i32::from(*flag));
            Ok("Z".to_owned())
        }
        C::Char(unit) => {
            code.push_int(i32::from(*unit));
            Ok("C".to_owned())
        }
        C::Null => {
            code.op(op::ACONST_NULL);
            Ok("Ljava/lang/Object;".to_owned())
        }
        C::Long(number) => {
            match number {
                0 => code.op(op::LCONST_0),
                1 => code.op(op::LCONST_1),
                _ => code.insn(Insn::Ldc(Constant::Long(*number))),
            }
            Ok("J".to_owned())
        }
        C::Double(number) => {
            if *number == 0.0 && number.is_sign_positive() {
                code.op(op::DCONST_0);
            } else if *number == 1.0 {
                code.op(op::DCONST_1);
            } else {
                code.insn(Insn::Ldc(Constant::Double(*number)));
            }
            Ok("D".to_owned())
        }
        C::Float(number) => {
            if *number == 0.0 && number.is_sign_positive() {
                code.op(op::FCONST_0);
            } else if *number == 1.0 {
                code.op(op::FCONST_1);
            } else if *number == 2.0 {
                code.op(op::FCONST_2);
            } else {
                code.insn(Insn::Ldc(Constant::Float(*number)));
            }
            Ok("F".to_owned())
        }
        // A `Byte` or `Short` constant is an `int` on the stack, as kotlinc pushes it.
        C::Byte(number) => {
            code.push_int(i32::from(*number));
            Ok("B".to_owned())
        }
        C::Short(number) => {
            code.push_int(i32::from(*number));
            Ok("S".to_owned())
        }
    }
}

pub(super) fn is_println<'a>(function: &FunctionSymbol<'a>) -> bool {
    function.name == "println"
        && matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.io")
}

/// The value of an `Int` expression made of literals, which kotlinc folds at compile time. The
/// arithmetic wraps as the JVM's does, and a division by zero is left to run.
/// Whether a property declaration has the `const` modifier.
pub fn is_const_property(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property
        .declaration
        .is_some_and(|declaration| declaration.modifiers.has("const"))
}

/// The value of a `const val` of a primitive companion (`Int.MAX_VALUE`, `Double.NaN`, `Char.SIZE_BITS`),
/// or `None` for any other property. The companion's class file has only the getters, and `kotlin/Int`
/// has no class file at all, so the frontend reads the constant from the builtins: kotlinc folds every
/// read to its value (`ldc`, `iconst`, `ldc2_w`). The values are the `const val` initializers.
// Kotlin: libraries/stdlib/src/kotlin/Primitives.kt:Byte.Companion, Short.Companion, Int.Companion,
// Long.Companion, Float.Companion, Double.Companion (the `const val` initializers, at 9180ce6a)
// Kotlin: libraries/stdlib/src/kotlin/Char.kt:Char.Companion (MIN_VALUE, MAX_VALUE, SIZE_BYTES, SIZE_BITS)
pub fn primitive_companion_constant(
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> Option<Constant> {
    let Owner::Class(class) = &property.owner else {
        return None;
    };
    let owner = class.internal_name();
    let primitive = owner.strip_prefix("kotlin/")?.strip_suffix("$Companion")?;
    Some(match (primitive, property.name.as_str()) {
        ("Byte", "MIN_VALUE") => Constant::Int(-128),
        ("Byte", "MAX_VALUE") => Constant::Int(127),
        ("Short", "MIN_VALUE") => Constant::Int(-32768),
        ("Short", "MAX_VALUE") => Constant::Int(32767),
        ("Char", "MIN_VALUE") => Constant::Int(0),
        ("Char", "MAX_VALUE") => Constant::Int(0xFFFF),
        ("Int", "MIN_VALUE") => Constant::Int(i32::MIN),
        ("Int", "MAX_VALUE") => Constant::Int(i32::MAX),
        ("Long", "MIN_VALUE") => Constant::Long(i64::MIN),
        ("Long", "MAX_VALUE") => Constant::Long(i64::MAX),
        ("Float", "MIN_VALUE") => Constant::Float(f32::from_bits(1)),
        ("Float", "MAX_VALUE") => Constant::Float(f32::MAX),
        ("Float", "POSITIVE_INFINITY") => Constant::Float(f32::INFINITY),
        ("Float", "NEGATIVE_INFINITY") => Constant::Float(f32::NEG_INFINITY),
        // `-(0.0F/0.0F)` is written as the canonical NaN, 0x7fc00000 (derived from kotlinc 2.4.21 output).
        ("Float", "NaN") => Constant::Float(f32::from_bits(0x7FC0_0000)),
        ("Double", "MIN_VALUE") => Constant::Double(f64::from_bits(1)),
        ("Double", "MAX_VALUE") => Constant::Double(f64::MAX),
        ("Double", "POSITIVE_INFINITY") => Constant::Double(f64::INFINITY),
        ("Double", "NEGATIVE_INFINITY") => Constant::Double(f64::NEG_INFINITY),
        // `-(0.0/0.0)` is written as the canonical NaN, 0x7ff8000000000000 (derived from kotlinc 2.4.21 output).
        ("Double", "NaN") => Constant::Double(f64::from_bits(0x7FF8_0000_0000_0000)),
        (_, "SIZE_BYTES") => Constant::Int(match primitive {
            "Byte" => 1,
            "Short" | "Char" => 2,
            "Int" | "Float" => 4,
            "Long" | "Double" => 8,
            _ => return None,
        }),
        (_, "SIZE_BITS") => Constant::Int(match primitive {
            "Byte" => 8,
            "Short" | "Char" => 16,
            "Int" | "Float" => 32,
            "Long" | "Double" => 64,
            _ => return None,
        }),
        _ => return None,
    })
}

/// The text of a string template whose parts are all compile-time constants (literals, `const val`
/// references, constant `Int` expressions), which kotlinc folds into one `ldc`.
/// Kotlin: compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/transformer/IrConstTransformer.kt:runConstOptimizations
/// (the pass; the string conversion of each constant type is derived from kotlinc 2.4.21 output).
pub(super) fn constant_text(facades: &Module<'_>, parts: &[&Expr<'_>]) -> Option<String> {
    let lookup = |symbol: &kt_front::symbols::PropertySymbol<'_>| {
        const_key(symbol, &|file| facades[file].clone())
            .and_then(|(owner, name)| facades.const_value(&owner, &name))
    };
    parts
        .iter()
        .map(|part| constant_part_in(part, &lookup))
        .collect()
}

/// The text of one constant part, as kotlinc's string conversion writes it.
pub(super) fn constant_part_in(part: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<String> {
    match part {
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        } => template_text_part(part),
        Expr::Const { value, .. } => literal_text(value),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if is_const_property(symbol) => {
            constant_value_text(&lookup(symbol)?, &descriptor(&symbol.ty).ok()?)
        }
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if primitive_companion_constant(symbol).is_some() => constant_value_text(
            &primitive_companion_constant(symbol)?,
            &descriptor(&symbol.ty).ok()?,
        ),
        // An `Int` expression of constants (`B + 1`), folded like `Int` literals.
        Expr::Call { .. } => constant_int_with(part, lookup)
            .map(|n| n.to_string())
            .or_else(|| {
                // A folded numeric operation of another kind (`${100L / 3}`, `${1.0f / 4}`) is its conversion, as for a literal.
                constant_value_text(&folded_number(part, lookup)?, &descriptor(&part.ty()).ok()?)
            }),
        // `Char.MAX_VALUE.code`: a constant property read of a `Char` constant (`folded_number`).
        Expr::GetProperty { .. } => {
            constant_value_text(&folded_number(part, lookup)?, &descriptor(&part.ty()).ok()?)
        }
        _ => None,
    }
}

/// The string conversion of a literal; `None` for a null or a non-finite floating point value.
pub(super) fn literal_text(value: &kt_front::fir::Constant) -> Option<String> {
    use kt_front::fir::Constant as Literal;
    Some(match value {
        Literal::String(s) => s.clone(),
        Literal::Int(n) => n.to_string(),
        Literal::Short(n) => n.to_string(),
        Literal::Byte(n) => n.to_string(),
        Literal::Long(n) => n.to_string(),
        Literal::Char(c) => char::from_u32(u32::from(*c))?.to_string(),
        Literal::Boolean(b) => b.to_string(),
        Literal::Double(d) => java_double_text(*d)?,
        Literal::Float(f) => java_float_text(*f)?,
        Literal::Null => return None,
    })
}

/// The string conversion of a `const val` by its `ConstantValue` and its descriptor (`ty`), since
/// `Char`, `Short`, `Byte` and `Boolean` are stored as `Int`.
pub(super) fn constant_value_text(value: &Constant, ty: &str) -> Option<String> {
    Some(match (value, ty) {
        (Constant::String(s), _) => s.clone(),
        (Constant::Int(n), "C") => char::from_u32(u32::try_from(*n).ok()?)?.to_string(),
        (Constant::Int(n), "Z") => (*n != 0).to_string(),
        (Constant::Int(n), "I" | "S" | "B") => n.to_string(),
        (Constant::Long(n), "J") => n.to_string(),
        (Constant::Float(f), "F") => java_float_text(*f)?,
        (Constant::Double(d), "D") => java_double_text(*d)?,
        _ => return None,
    })
}

/// `Double.toString`: the shortest digits that read back, plain for `1e-3 <= |v| < 1e7`, else
/// `d.dddE<exp>`. Kotlin: derived from kotlinc output (`"d=" + 1.5` is `ldc "d=1.5"`).
pub(super) fn java_double_text(value: f64) -> Option<String> {
    value
        .is_finite()
        .then(|| java_fp_text(&format!("{:e}", value.abs()), value.is_sign_negative()))
}

/// `Float.toString`, the same rule as `java_double_text` on the `f32` digits.
pub(super) fn java_float_text(value: f32) -> Option<String> {
    value
        .is_finite()
        .then(|| java_fp_text(&format!("{:e}", value.abs()), value.is_sign_negative()))
}

pub(super) fn java_fp_text(scientific: &str, negative: bool) -> String {
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let sign = if negative { "-" } else { "" };
    if (-3..7).contains(&exponent) {
        if exponent >= 0 {
            let int_len = exponent as usize + 1;
            let mut padded = digits;
            while padded.len() < int_len + 1 {
                padded.push('0');
            }
            format!("{sign}{}.{}", &padded[..int_len], &padded[int_len..])
        } else {
            format!("{sign}0.{}{}", "0".repeat((-exponent - 1) as usize), digits)
        }
    } else {
        let rest = if digits.len() > 1 { &digits[1..] } else { "0" };
        format!("{sign}{}.{rest}E{exponent}", &digits[..1])
    }
}

/// Whether a property declaration or constructor parameter has the `@JvmField` annotation.
pub fn is_jvm_field(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property.is_jvm_field
}

/// Compile-time folding of `String.trimMargin(prefix)` and `String.trimIndent()` on constant strings.
/// Kotlin: libraries/stdlib/src/kotlin/text/Indent.kt
pub(super) fn fold_string_trim(name: &str, text: &str, args: &[Argument<'_>]) -> Option<String> {
    fn split_lines(s: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let bytes = s.as_bytes();
        let mut start = 0;
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'\r' {
                out.push(&s[start..i]);
                i += if bytes.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
                start = i;
            } else if bytes[i] == b'\n' {
                out.push(&s[start..i]);
                i += 1;
                start = i;
            } else {
                i += 1;
            }
        }
        out.push(&s[start..]);
        out
    }
    let is_blank = |line: &str| line.chars().all(char::is_whitespace);
    match name {
        "trimMargin" => {
            let prefix = match args {
                [] | [Argument::Default] => "|",
                [
                    Argument::Value(Expr::Const {
                        value: kt_front::fir::Constant::String(p),
                        ..
                    }),
                ] if !p.chars().all(char::is_whitespace) => p.as_str(),
                _ => return None,
            };
            let lines = split_lines(text);
            let last_index = lines.len().saturating_sub(1);
            let mut result = Vec::new();
            for (index, line) in lines.iter().enumerate() {
                if (index == 0 || index == last_index) && is_blank(line) {
                    continue;
                }
                if let Some((first_non_ws, _)) =
                    line.char_indices().find(|(_, ch)| !ch.is_whitespace())
                    && line[first_non_ws..].starts_with(prefix)
                {
                    result.push(&line[first_non_ws + prefix.len()..]);
                } else {
                    result.push(*line);
                }
            }
            Some(result.join("\n"))
        }
        "trimIndent" if args.is_empty() => {
            let lines = split_lines(text);
            let min_indent = lines
                .iter()
                .filter(|line| !is_blank(line))
                .map(|line| line.chars().take_while(|ch| ch.is_whitespace()).count())
                .min()
                .unwrap_or(0);
            let last_index = lines.len().saturating_sub(1);
            let mut result = Vec::new();
            for (index, line) in lines.iter().enumerate() {
                if (index == 0 || index == last_index) && is_blank(line) {
                    continue;
                }
                if is_blank(line) {
                    result.push("");
                } else {
                    let byte_offset = line
                        .char_indices()
                        .nth(min_indent)
                        .map_or(line.len(), |(idx, _)| idx);
                    result.push(&line[byte_offset..]);
                }
            }
            Some(result.join("\n"))
        }
        _ => None,
    }
}

/// The key of a property's value in the module's constant table: its owner and name. A top-level
/// property is owned by its file facade (`file_facade` gives it by file index).
pub fn const_key(
    symbol: &kt_front::symbols::PropertySymbol<'_>,
    file_facade: &dyn Fn(usize) -> String,
) -> Option<(String, String)> {
    let owner = match (&symbol.owner, &symbol.origin) {
        (Owner::Class(class), _) => class.internal_name(),
        (Owner::Package { .. }, Origin::Source { file }) => file_facade(*file),
        _ => return None,
    };
    Some((owner, symbol.name.clone()))
}

/// The JVM `ConstantValue` of a `const val`'s initializer, if it can be folded at compile time.
/// The `const val`s it reads are resolved by `lookup`, so `const val B = A + 1` needs `A`.
pub fn const_property_value_in(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<Constant> {
    match expr {
        Expr::Const { value, .. } => match value {
            kt_front::fir::Constant::Int(n) => Some(Constant::Int(*n)),
            kt_front::fir::Constant::Long(n) => Some(Constant::Long(*n)),
            kt_front::fir::Constant::Short(n) => Some(Constant::Int(i32::from(*n))),
            kt_front::fir::Constant::Byte(n) => Some(Constant::Int(i32::from(*n))),
            kt_front::fir::Constant::Float(f) => Some(Constant::Float(*f)),
            kt_front::fir::Constant::Double(d) => Some(Constant::Double(*d)),
            kt_front::fir::Constant::Char(c) => Some(Constant::Int(i32::from(*c))),
            kt_front::fir::Constant::Boolean(b) => Some(Constant::Int(i32::from(*b))),
            kt_front::fir::Constant::String(s) => Some(Constant::String(s.clone())),
            kt_front::fir::Constant::Null => None,
        },
        Expr::Template { parts, .. } => {
            let mut text = String::new();
            for part in parts {
                text.push_str(&constant_part_in(part, lookup)?);
            }
            Some(Constant::String(text))
        }
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if is_const_property(symbol) => lookup(symbol),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if primitive_companion_constant(symbol).is_some() => primitive_companion_constant(symbol),
        Expr::Call { .. } => folded_number(expr, lookup)
            .or_else(|| constant_int_with(expr, lookup).map(Constant::Int)),
        _ => constant_int_with(expr, lookup).map(Constant::Int),
    }
}

/// The numeric kind of a descriptor that a folded operation works in: `I` (also `B` and `S`, which are `int`s
/// as operands), `J`, `F` or `D`. `None` for any other type (`Char`, `Boolean`, a reference).
pub(super) fn number_kind(descriptor: &str) -> Option<&'static str> {
    match descriptor {
        "B" | "S" | "I" => Some("I"),
        "J" => Some("J"),
        "F" => Some("F"),
        "D" => Some("D"),
        _ => None,
    }
}

/// The rank of a numeric kind: each is wider than the one before (`I` < `J` < `F` < `D`).
pub(super) fn number_rank(kind: &str) -> u8 {
    match kind {
        "I" => 0,
        "J" => 1,
        "F" => 2,
        _ => 3,
    }
}

/// A numeric constant converted to `kind` as the JVM converts it (`i2l`, `l2f`, `d2i` saturating with NaN to zero,
/// `d2f`). `None` for a constant that is not `Int`, `Long`, `Float` or `Double`.
pub(super) fn cast_number(value: &Constant, kind: &str) -> Option<Constant> {
    Some(match (value, kind) {
        (Constant::Int(n), "I") => Constant::Int(*n),
        (Constant::Long(n), "I") => Constant::Int(*n as i32),
        (Constant::Float(f), "I") => Constant::Int(*f as i32),
        (Constant::Double(d), "I") => Constant::Int(*d as i32),
        (Constant::Int(n), "J") => Constant::Long(i64::from(*n)),
        (Constant::Long(n), "J") => Constant::Long(*n),
        (Constant::Float(f), "J") => Constant::Long(*f as i64),
        (Constant::Double(d), "J") => Constant::Long(*d as i64),
        (Constant::Int(n), "F") => Constant::Float(*n as f32),
        (Constant::Long(n), "F") => Constant::Float(*n as f32),
        (Constant::Float(f), "F") => Constant::Float(*f),
        (Constant::Double(d), "F") => Constant::Float(*d as f32),
        (Constant::Int(n), "D") => Constant::Double(f64::from(*n)),
        (Constant::Long(n), "D") => Constant::Double(*n as f64),
        (Constant::Float(f), "D") => Constant::Double(f64::from(*f)),
        (Constant::Double(d), "D") => Constant::Double(*d),
        _ => return None,
    })
}

/// The value of a numeric operator on constants, as kotlinc's interpreter evaluates the intrinsic
/// (`Double.plus`, `Long.shl`, ...): the operands are converted to the wider kind of the two, then the JVM
/// operation runs. `Int` and `Long` division or remainder by zero is not folded (an exception, so kotlinc keeps the
/// instruction); `Float` and `Double` ones fold to `Infinity` or `NaN`. `None` when the call is not such an operator
/// of these kinds.
// Kotlin: compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/builtins/IrBuiltInsMapGenerated.kt (the operations)
// and compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/checker/EvaluationMode.kt:OnlyIntrinsicConst
// (the `@IntrinsicConstEvaluation` members of libraries/stdlib/src/kotlin/Primitives.kt at 9180ce6a). Derived from kotlinc
// output for the operators and the conversions (probe `p6`: `2.5 + 2` `ldc2_w 4.5`, `1.0 / 0` Infinity, `1 / 0` kept,
// `2.5.toInt()` `iconst_2`).
pub(super) fn folded_binary(
    name: &str,
    result: &str,
    left: (&str, &Constant),
    right: (&str, &Constant),
) -> Option<Constant> {
    let (left_kind, left) = left;
    let (right_kind, right) = right;
    // `compareTo` has an `Int` result whatever the operands' kind: the operands are converted to the wider
    // kind, then compared as the JVM compares them (`Integer.compare`, `Long.compare`, `Float.compare`,
    // `Double.compare`), so the result is -1, 0 or 1. Derived from kotlinc output (`5.0.compareTo(3.0)` is
    // `iconst_1`, `0.0.compareTo(-0.0)` is `iconst_1`, `Double.NaN.compareTo(1.0)` is `iconst_1`, `1L.compareTo(100)`
    // is `iconst_m1`).
    // Kotlin: compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/builtins/IrBuiltInsMapGenerated.kt:interpretBinaryFunction
    if name == "compareTo" {
        let kind = if number_rank(left_kind) >= number_rank(right_kind) {
            left_kind
        } else {
            right_kind
        };
        return Some(Constant::Int(
            match (cast_number(left, kind)?, cast_number(right, kind)?) {
                (Constant::Int(a), Constant::Int(b)) => a.cmp(&b) as i32,
                (Constant::Long(a), Constant::Long(b)) => a.cmp(&b) as i32,
                (Constant::Float(a), Constant::Float(b)) => java_compare_f32(a, b),
                (Constant::Double(a), Constant::Double(b)) => java_compare_f64(a, b),
                _ => return None,
            },
        ));
    }
    // A shift takes an `Int` count; `and`, `or` and `xor` take the same kind on both sides.
    if matches!(name, "shl" | "shr" | "ushr") {
        if result != left_kind || right_kind != "I" || !matches!(result, "I" | "J") {
            return None;
        }
        let count = match cast_number(right, "I")? {
            Constant::Int(count) => count as u32,
            _ => return None,
        };
        return Some(match (result, cast_number(left, result)?) {
            ("I", Constant::Int(a)) => Constant::Int(match name {
                "shl" => a.wrapping_shl(count),
                "shr" => a.wrapping_shr(count),
                _ => (a as u32).wrapping_shr(count) as i32,
            }),
            ("J", Constant::Long(a)) => Constant::Long(match name {
                "shl" => a.wrapping_shl(count),
                "shr" => a.wrapping_shr(count),
                _ => (a as u64).wrapping_shr(count) as i64,
            }),
            _ => return None,
        });
    }
    let kind = if number_rank(left_kind) >= number_rank(right_kind) {
        left_kind
    } else {
        right_kind
    };
    if kind != result {
        return None;
    }
    let (left, right) = (cast_number(left, kind)?, cast_number(right, kind)?);
    match (name, kind, left, right) {
        ("and" | "or" | "xor", "I", Constant::Int(a), Constant::Int(b)) => {
            Some(Constant::Int(match name {
                "and" => a & b,
                "or" => a | b,
                _ => a ^ b,
            }))
        }
        ("and" | "or" | "xor", "J", Constant::Long(a), Constant::Long(b)) => {
            Some(Constant::Long(match name {
                "and" => a & b,
                "or" => a | b,
                _ => a ^ b,
            }))
        }
        ("plus" | "minus" | "times" | "div" | "rem", "I", Constant::Int(a), Constant::Int(b)) => {
            int_binary(name, a, b).map(Constant::Int)
        }
        // `Int.floorDiv(Int)` and `Int.mod(Int)` (and the `Long` ones) are `@IntrinsicConstEvaluation` extensions; the bodies
        // are kept as in libraries/stdlib/src/kotlin/util/FloorDivMod.kt (`floorDiv`: `q--` when `this xor other < 0 && q * other != this`;
        // `mod`: `r + (other and (((r xor other) and (r or -r)) shr 31))`). A zero divisor is not folded.
        // Kotlin: libraries/stdlib/src/kotlin/util/FloorDivMod.kt:Int.floorDiv, Int.mod, Long.floorDiv, Long.mod
        ("floorDiv" | "mod", "I", Constant::Int(a), Constant::Int(b)) if b != 0 => {
            Some(Constant::Int(if name == "mod" {
                let r = a.wrapping_rem(b);
                r.wrapping_add(b & (((r ^ b) & (r | r.wrapping_neg())) >> 31))
            } else {
                let mut q = a.wrapping_div(b);
                if (a ^ b) < 0 && q.wrapping_mul(b) != a {
                    q = q.wrapping_sub(1);
                }
                q
            }))
        }
        ("floorDiv" | "mod", "J", Constant::Long(a), Constant::Long(b)) if b != 0 => {
            Some(Constant::Long(if name == "mod" {
                let r = a.wrapping_rem(b);
                r.wrapping_add(b & (((r ^ b) & (r | r.wrapping_neg())) >> 63))
            } else {
                let mut q = a.wrapping_div(b);
                if (a ^ b) < 0 && q.wrapping_mul(b) != a {
                    q = q.wrapping_sub(1);
                }
                q
            }))
        }
        ("plus" | "minus" | "times" | "div" | "rem", "J", Constant::Long(a), Constant::Long(b)) => {
            Some(Constant::Long(match name {
                "plus" => a.wrapping_add(b),
                "minus" => a.wrapping_sub(b),
                "times" => a.wrapping_mul(b),
                "div" if b != 0 => a.wrapping_div(b),
                "rem" if b != 0 => a.wrapping_rem(b),
                _ => return None,
            }))
        }
        (
            "plus" | "minus" | "times" | "div" | "rem",
            "F",
            Constant::Float(a),
            Constant::Float(b),
        ) => Some(Constant::Float(match name {
            "plus" => a + b,
            "minus" => a - b,
            "times" => a * b,
            "div" => a / b,
            _ => a % b,
        })),
        (
            "plus" | "minus" | "times" | "div" | "rem",
            "D",
            Constant::Double(a),
            Constant::Double(b),
        ) => Some(Constant::Double(match name {
            "plus" => a + b,
            "minus" => a - b,
            "times" => a * b,
            "div" => a / b,
            _ => a % b,
        })),
        _ => None,
    }
}

/// The value of a numeric operator with one operand, or a conversion (`-x`, `+x`, `x.toInt()`, `x.toDouble()`) of a
/// constant `x`. The result has the kind `result`.
pub(super) fn folded_unary(name: &str, ty: &str, operand: (&str, &Constant)) -> Option<Constant> {
    let (kind, value) = operand;
    let result = number_kind(ty)?;
    match name {
        // `Byte` and `Short` results are `int`s narrowed (`2.toByte()`, `2.toShort()`); their descriptor is kept by the caller.
        "toByte" | "toShort" if ty == "B" || ty == "S" => match cast_number(value, "I")? {
            Constant::Int(n) if ty == "B" => Some(Constant::Int(i32::from(n as i8))),
            Constant::Int(n) => Some(Constant::Int(i32::from(n as i16))),
            _ => None,
        },
        "unaryPlus" if kind == result => Some(value.clone()),
        // `Int.inv()` and `Long.inv()` are `@IntrinsicConstEvaluation` (`Primitives.kt`, `fun inv()`): `0xAB.inv()` is `-172`.
        // Upstream: libraries/stdlib/src/kotlin/Primitives.kt:Int.inv (`@kotlin.internal.IntrinsicConstEvaluation`)
        "inv" if kind == result => Some(match value {
            Constant::Int(n) => Constant::Int(!n),
            Constant::Long(n) => Constant::Long(!n),
            _ => return None,
        }),
        "unaryMinus" if kind == result => Some(match value {
            Constant::Int(n) => Constant::Int(n.wrapping_neg()),
            Constant::Long(n) => Constant::Long(n.wrapping_neg()),
            Constant::Float(f) => Constant::Float(-f),
            Constant::Double(d) => Constant::Double(-d),
            _ => return None,
        }),
        "toInt" | "toLong" | "toFloat" | "toDouble" => {
            let target = match name {
                "toInt" => "I",
                "toLong" => "J",
                "toFloat" => "F",
                _ => "D",
            };
            (target == result)
                .then(|| cast_number(value, target))
                .flatten()
        }
        _ => None,
    }
}

/// The numeric value of a constant expression of `Int`, `Long`, `Float` or `Double` kind: a literal, a primitive
/// companion constant (`Double.NaN`), a `const val` (through `lookup`), or an operator or conversion of such
/// operands (`2.5 + 2`, `-(2.5 + 1)`, `2.5.toInt()`, `1L shl 3`). `None` otherwise, and for an `Int` or `Long`
/// division by zero.
pub(super) fn folded_number(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<Constant> {
    if let Some(value) = folded_char_operator(expr, lookup) {
        return Some(Constant::Int(value));
    }
    // The UTF-16 length of a constant `String` (`"MEDIUM".length`, `Level.MEDIUM.name.length`) is an `Int` constant:
    // kotlinc folds it, and folds the operations on it (`"abc".length + 1` is `iconst_4`). Derived from kotlinc
    // output (sweep `y03`: `Level.MEDIUM.name.length` is `bipush 6`); the `length` of a `String` is `@IntrinsicConstEvaluation` (see `folded_string_member`).
    if let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch: Some(receiver),
        extension: None,
        ..
    } = expr
        && symbol.name == "length"
        && matches!(&symbol.owner, Owner::Class(class) if class.internal_name() == "kotlin/String")
    {
        let text = constant_string_text(receiver, lookup)?;
        return Some(Constant::Int(
            i32::try_from(text.encode_utf16().count()).ok()?,
        ));
    }
    let ty = descriptor(&expr.ty()).ok()?;
    let result = number_kind(&ty)?;
    if let Some(sign) = folded_compare(expr, lookup) {
        return Some(Constant::Int(sign));
    }
    if let Some(sign) = folded_boolean_compare(expr) {
        return Some(Constant::Int(sign));
    }
    let value = match expr {
        Expr::Const { value, .. } => match value {
            kt_front::fir::Constant::Int(n) => Constant::Int(*n),
            kt_front::fir::Constant::Long(n) => Constant::Long(*n),
            kt_front::fir::Constant::Float(f) => Constant::Float(*f),
            kt_front::fir::Constant::Double(d) => Constant::Double(*d),
            kt_front::fir::Constant::Short(n) => Constant::Int(i32::from(*n)),
            kt_front::fir::Constant::Byte(n) => Constant::Int(i32::from(*n)),
            _ => return None,
        },
        // `'a'.code` is an `Int` constant (kotlinc folds the intrinsic getter of a `Char` constant).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            dispatch: Some(receiver),
            ..
        } if symbol.name == "code"
            && matches!(&symbol.owner, Owner::Class(class) if class.internal_name() == "kotlin/Char") =>
        {
            match receiver.as_ref() {
                Expr::Const {
                    value: kt_front::fir::Constant::Char(c),
                    ..
                } => Constant::Int(i32::from(*c)),
                _ => return None,
            }
        }
        // `'a'.code` is an `Int` constant: an intrinsic extension property of `Char` (kotlinc folds the getter).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            dispatch: None,
            ..
        } if symbol.name == "code" && matches!(symbol.origin, Origin::Builtin | Origin::Kotlin) => {
            // The receiver is a `Char` literal or constant (`Char.MAX_VALUE.code` is `65535`).
            Constant::Int(i32::from(constant_char(receiver, lookup)?))
        }
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            dispatch,
            ..
        } => primitive_companion_constant(symbol)
            .or_else(|| is_const_property(symbol).then(|| lookup(symbol)).flatten())
            // A library's top-level `const val` (`kotlin.math.PI * 2`) folds as kotlinc's does.
            .or_else(|| {
                (symbol.is_const && symbol.origin == Origin::Kotlin && dispatch.is_none())
                    .then(|| lookup(symbol))
                    .flatten()
            })
            .or_else(|| {
                // A Java `static final` primitive with a `ConstantValue` is a constant too
                // (`java.lang.Long.MAX_VALUE / 2` is folded, `sweep y24`).
                (symbol.origin == Origin::Java && dispatch.is_none())
                    .then(|| lookup(symbol))
                    .flatten()
            })?,
        Expr::Call {
            function,
            dispatch: Some(receiver),
            extension: None,
            args,
            safe: false,
            ..
        } => {
            let Owner::Class(class) = &function.owner else {
                return None;
            };
            // A `Byte` or `Short` receiver takes the `int` operators of its operand (`2.toShort().toInt() + 3`).
            let owner = match class.internal_name().as_str() {
                "kotlin/Byte" | "kotlin/Short" | "kotlin/Int" => "I",
                "kotlin/Long" => "J",
                "kotlin/Float" => "F",
                "kotlin/Double" => "D",
                _ => return None,
            };
            let receiver_kind = number_kind(&descriptor(&receiver.ty()).ok()?)?;
            if receiver_kind != owner {
                return None;
            }
            let left = folded_number(receiver, lookup)?;
            match args.as_slice() {
                [] => return folded_unary(&function.name, &ty, (receiver_kind, &left)),
                [Argument::Value(argument)] => {
                    let argument_kind = number_kind(&descriptor(&argument.ty()).ok()?)?;
                    let right = folded_number(argument, lookup)?;
                    return folded_binary(
                        &function.name,
                        result,
                        (receiver_kind, &left),
                        (argument_kind, &right),
                    );
                }
                _ => return None,
            }
        }
        // `Int.mod(Int)`, `Int.floorDiv(Long)`, `Long.mod(Int)`, ...: stdlib extensions in `kotlin/NumbersKt`
        // (libraries/stdlib/src/kotlin/util/FloorDivMod.kt). `Int.mod(Long)` is `this.toLong().mod(other)`, and
        // `Long.mod(Int)` is `this.mod(other.toLong()).toInt()`, so both are folded in `long`.
        Expr::Call {
            function,
            dispatch: None,
            extension: Some(receiver),
            args,
            safe: false,
            ..
        } if matches!(function.name.as_str(), "mod" | "floorDiv")
            && matches!(&function.owner, Owner::Package { facade: Some(facade), .. } if facade == "kotlin/NumbersKt") =>
        {
            let [Argument::Value(argument)] = args.as_slice() else {
                return None;
            };
            let left_kind = number_kind(&descriptor(&receiver.ty()).ok()?)?;
            let right_kind = number_kind(&descriptor(&argument.ty()).ok()?)?;
            if !matches!(left_kind, "I" | "J") || !matches!(right_kind, "I" | "J") {
                return None;
            }
            let left = folded_number(receiver, lookup)?;
            let right = folded_number(argument, lookup)?;
            let kind = if left_kind == "J" || right_kind == "J" {
                "J"
            } else {
                "I"
            };
            let value = folded_binary(
                &function.name,
                kind,
                (left_kind, &left),
                (right_kind, &right),
            )?;
            return match (result, value) {
                ("I" | "J", value) if result == kind => Some(value),
                ("I", Constant::Long(n)) => Some(Constant::Int(n as i32)),
                _ => None,
            };
        }
        _ => return None,
    };
    // A leaf keeps its own kind; a folded operation was checked against `result` above.
    cast_number(&value, result)
}

/// The value of a `Char` operator on constants: `'a' + 1` is `'b'` (`Char.plus(Int)`, narrowed with `i2c`),
/// `'z' - 'a'` is `25` (`Char.minus(Char)`, an `Int`), `'z' - 1` is `'y'` (`Char.minus(Int)`). The `Char` result
/// is kept as its code, which is pushed like an `Int` constant (`bipush 98`). Derived from kotlinc output (probe
/// `p9`, row 15r44a1e); not more shapes are folded.
pub(super) fn folded_char_operator(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<i32> {
    let Expr::Call {
        function,
        dispatch: Some(receiver),
        extension: None,
        args,
        safe: false,
        ..
    } = expr
    else {
        return None;
    };
    let Owner::Class(class) = &function.owner else {
        return None;
    };
    if class.internal_name() != "kotlin/Char" {
        return None;
    }
    let [Argument::Value(argument)] = args.as_slice() else {
        return None;
    };
    let left = i32::from(constant_char(receiver, lookup)?);
    match (
        function.name.as_str(),
        descriptor(&argument.ty()).ok()?.as_str(),
    ) {
        ("plus", "I" | "S" | "B") => {
            let right = folded_number(argument, lookup)?;
            let Constant::Int(right) = right else {
                return None;
            };
            Some(i32::from((left.wrapping_add(right)) as u16))
        }
        ("minus", "C") => Some(left - i32::from(constant_char(argument, lookup)?)),
        ("minus", "I" | "S" | "B") => {
            let Constant::Int(right) = folded_number(argument, lookup)? else {
                return None;
            };
            Some(i32::from((left.wrapping_sub(right)) as u16))
        }
        _ => None,
    }
}

/// The `Int` value of `compareTo` on two constant `String`s or two constant `Char`s: `"b".compareTo("a")` is `1`,
/// `"a".compareTo("z")` is `-25`, `'a'.compareTo('z')` is `-1`. A `String` result is Java's `String.compareTo` (the
/// difference of the first two different UTF-16 units, else of the lengths); a `Char` result is the sign. The
/// numeric `compareTo`s are `folded_binary`'s. Derived from kotlinc output (probes `e1`, `e2`).
// Kotlin: compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/checker/EvaluationMode.kt:OnlyIntrinsicConst
// (`compareTo` of `String` and `Char` is `@IntrinsicConstEvaluation`: analysis/stubs/testData/builtins/stubs/kotlin.kotlin_builtins.decompiled.text.kt at 9180ce6a)
pub(super) fn folded_compare(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<i32> {
    let Expr::Call {
        function,
        dispatch: Some(receiver),
        extension: None,
        args,
        safe: false,
        ..
    } = expr
    else {
        return None;
    };
    let Owner::Class(class) = &function.owner else {
        return None;
    };
    let [Argument::Value(argument)] = args.as_slice() else {
        return None;
    };
    if function.name != "compareTo" {
        return None;
    }
    match class.internal_name().as_str() {
        "kotlin/String" => {
            let left = match const_property_value_in(receiver, lookup)? {
                Constant::String(text) => text,
                _ => return None,
            };
            let right = match const_property_value_in(argument, lookup)? {
                Constant::String(text) => text,
                _ => return None,
            };
            Some(java_string_compare(&left, &right))
        }
        "kotlin/Char" => {
            let left = constant_char(receiver, lookup)?;
            let right = constant_char(argument, lookup)?;
            Some(left.cmp(&right) as i32)
        }
        _ => None,
    }
}

/// A `Char` literal or a constant `Char` property (`Char.MAX_VALUE`, a `const val`): kotlinc folds its `code`.
pub(super) fn is_constant_char_expr(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Const { ty, .. } => descriptor(ty).is_ok_and(|d| d == "C"),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } => is_const_property(symbol) || primitive_companion_constant(symbol).is_some(),
        _ => false,
    }
}

/// The `Char` code of a constant expression of type `Char`: a literal, `Char.MIN_VALUE` or `Char.MAX_VALUE`, or a `const val`.
pub(super) fn constant_char(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<u16> {
    if descriptor(&expr.ty()).ok()?.as_str() != "C" {
        return None;
    }
    // A folded `Char` operator (`'a' + 1`) is a constant `Char` too (`('a' + 1).code`).
    if let Expr::Call { .. } = expr {
        return u16::try_from(folded_char_operator(expr, lookup)?).ok();
    }
    match const_property_value_in(expr, lookup)? {
        Constant::Int(n) => u16::try_from(n).ok(),
        _ => None,
    }
}

/// `String.compareTo` of the JVM: the difference of the first two UTF-16 units that differ, else the difference
/// of the lengths.
pub(super) fn java_string_compare(left: &str, right: &str) -> i32 {
    let left: Vec<u16> = left.encode_utf16().collect();
    let right: Vec<u16> = right.encode_utf16().collect();
    for (a, b) in left.iter().zip(&right) {
        if a != b {
            return i32::from(*a) - i32::from(*b);
        }
    }
    left.len() as i32 - right.len() as i32
}

/// `Double.compare`: `-0.0` is less than `0.0`, and `NaN` equals `NaN` and is greater than any other value.
pub(super) fn java_compare_f64(a: f64, b: f64) -> i32 {
    if a < b {
        return -1;
    }
    if a > b {
        return 1;
    }
    let bits = |v: f64| {
        if v.is_nan() {
            0x7FF8_0000_0000_0000_i64
        } else {
            v.to_bits() as i64
        }
    };
    bits(a).cmp(&bits(b)) as i32
}

/// `Float.compare`, as `java_compare_f64` on the `f32` bits.
pub(super) fn java_compare_f32(a: f32, b: f32) -> i32 {
    if a < b {
        return -1;
    }
    if a > b {
        return 1;
    }
    let bits = |v: f32| {
        if v.is_nan() {
            0x7FC0_0000_i32
        } else {
            v.to_bits() as i32
        }
    };
    bits(a).cmp(&bits(b)) as i32
}

/// The sign of `Boolean.compareTo` of two constants: `true.compareTo(false)` is `1`, folded as kotlinc folds it
/// (derived from kotlinc output, probe `bc`: `b()` is `iconst_1`; a sum of such calls folds as a whole, sweep
/// `s15r44f3`).
pub(super) fn folded_boolean_compare(expr: &Expr<'_>) -> Option<i32> {
    let Expr::Call {
        function,
        dispatch: Some(receiver),
        extension: None,
        args,
        ..
    } = expr
    else {
        return None;
    };
    if function.name != "compareTo"
        || !matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/Boolean")
    {
        return None;
    }
    let [Argument::Value(argument)] = args.as_slice() else {
        return None;
    };
    match (&**receiver, argument) {
        (
            Expr::Const {
                value: kt_front::fir::Constant::Boolean(left),
                ..
            },
            Expr::Const {
                value: kt_front::fir::Constant::Boolean(right),
                ..
            },
        ) => Some(left.cmp(right) as i32),
        _ => None,
    }
}

/// The value of a folded numeric expression read through a symbol lookup of the module's constants.
pub(super) fn folded_call(expr: &Expr<'_>, facades: &Module<'_>) -> Option<Constant> {
    if let Some(sign) = folded_boolean_compare(expr) {
        return Some(Constant::Int(sign));
    }
    let lookup = |symbol: &kt_front::symbols::PropertySymbol<'_>| {
        if symbol.origin == Origin::Java {
            let Owner::Class(class) = &symbol.owner else {
                return None;
            };
            return facades.java_const_value(&class.internal_name(), &symbol.name);
        }
        // A library's top-level `const val` (`kotlin.math.PI`) is its field's `ConstantValue` in the facade class.
        if symbol.is_const
            && symbol.origin == Origin::Kotlin
            && let Owner::Package {
                facade: Some(facade),
                ..
            } = &symbol.owner
        {
            return facades.java_const_value(facade, &symbol.name);
        }
        let (owner, name) = const_key(symbol, &|file| facades[file].clone())?;
        facades.const_value(&owner, &name)
    };
    folded_number(expr, &lookup)
}

/// `folded_string_member` with the module's `const val`s resolved.
pub(super) fn folded_string_call(expr: &Expr<'_>, facades: &Module<'_>) -> Option<Constant> {
    let lookup = |symbol: &kt_front::symbols::PropertySymbol<'_>| {
        let (owner, name) = const_key(symbol, &|file| facades[file].clone())?;
        facades.const_value(&owner, &name)
    };
    folded_string_member(expr, &lookup)
}

/// The underlying `Int` of `x.toUInt()` on an `Int` constant `x` (`kotlin/UIntKt.toUInt`, an `@InlineOnly`
/// `UInt(this)` whose constructor is `@IntrinsicConstEvaluation`). Derived from kotlinc output (probe `y31`:
/// `(-1).toUInt()` is `iconst_m1; box-impl`, `300.toUInt()` would be `sipush 300`).
// Kotlin: libraries/stdlib/unsigned/src/kotlin/UInt.kt:Int.toUInt (`UInt(this)`) and UInt.kt:UInt (`@IntrinsicConstEvaluation`)
pub(super) fn folded_unsigned_conversion(expr: &Expr<'_>, facades: &Module<'_>) -> Option<i32> {
    let Expr::Call {
        function,
        dispatch: None,
        extension: Some(receiver),
        args,
        safe: false,
        ..
    } = expr
    else {
        return None;
    };
    let from_unsigned_file = matches!(&function.owner, Owner::Package { facade: Some(facade), .. } if facade == "kotlin/UIntKt");
    if !from_unsigned_file || function.name != "toUInt" || !args.is_empty() {
        return None;
    }
    // `Long.toUInt()` is `UInt(this.toInt())`: the `Long` constant is narrowed (`3L.toUInt()` is `iconst_3`).
    let lookup = |symbol: &kt_front::symbols::PropertySymbol<'_>| {
        let (owner, name) = const_key(symbol, &|file| facades[file].clone())?;
        facades.const_value(&owner, &name)
    };
    match (
        descriptor(&receiver.ty()).ok()?.as_str(),
        folded_number(receiver, &lookup)?,
    ) {
        ("I" | "S" | "B", Constant::Int(n)) => Some(n),
        ("J", Constant::Long(n)) => Some(n as i32),
        _ => None,
    }
}

/// The `Int` value of a constant expression whose `const val`s are resolved by `lookup`.
pub(super) fn constant_int_with(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<i32> {
    match expr {
        Expr::Const {
            value: kt_front::fir::Constant::Int(number),
            ..
        } => Some(*number),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if is_const_property(symbol) => match lookup(symbol)? {
            Constant::Int(n) => Some(n),
            _ => None,
        },
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if primitive_companion_constant(symbol).is_some() => {
            match primitive_companion_constant(symbol)? {
                Constant::Int(n) => Some(n),
                _ => None,
            }
        }
        Expr::Call {
            function,
            dispatch: Some(left),
            extension: None,
            args,
            safe: false,
            ..
        } if matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/Int") =>
        {
            let [Argument::Value(right)] = args.as_slice() else {
                return None;
            };
            int_binary(
                &function.name,
                constant_int_with(left, lookup)?,
                constant_int_with(right, lookup)?,
            )
        }
        _ => None,
    }
}

/// Emits the bytecode instruction that pushes a compile-time `Constant` onto the stack.
pub fn push_constant(code: &mut Code<'_>, constant: &Constant, descriptor: &str) {
    match constant {
        Constant::Int(n) => code.push_int(*n),
        Constant::Long(0) => code.op(op::LCONST_0),
        Constant::Long(1) => code.op(op::LCONST_1),
        Constant::Long(n) => code.insn(Insn::Ldc(Constant::Long(*n))),
        Constant::Float(f) if *f == 0.0 && f.is_sign_positive() => code.op(op::FCONST_0),
        Constant::Float(f) if *f == 1.0 => code.op(op::FCONST_1),
        Constant::Float(f) if *f == 2.0 => code.op(op::FCONST_2),
        Constant::Float(f) => code.insn(Insn::Ldc(Constant::Float(*f))),
        Constant::Double(d) if *d == 0.0 && d.is_sign_positive() => code.op(op::DCONST_0),
        Constant::Double(d) if *d == 1.0 => code.op(op::DCONST_1),
        Constant::Double(d) => code.insn(Insn::Ldc(Constant::Double(*d))),
        Constant::String(s) => {
            let _ = descriptor;
            code.insn(Insn::Ldc(Constant::String(s.clone())));
        }
        other => code.insn(Insn::Ldc(other.clone())),
    }
}

/// The `Int` operator `name` on two constants, as the JVM computes it (wrapping, shift distance masked).
/// Kotlin: compiler/frontend.common/src/org/jetbrains/kotlin/resolve/constants/evaluate/OperationsMapGenerated.kt:evalBinaryOp
pub(super) fn int_binary(name: &str, left: i32, right: i32) -> Option<i32> {
    match name {
        "plus" => Some(left.wrapping_add(right)),
        "minus" => Some(left.wrapping_sub(right)),
        "times" => Some(left.wrapping_mul(right)),
        "div" if right != 0 => Some(left.wrapping_div(right)),
        "rem" if right != 0 => Some(left.wrapping_rem(right)),
        "shl" => Some(left.wrapping_shl(right as u32)),
        "shr" => Some(left.wrapping_shr(right as u32)),
        "ushr" => Some((left as u32).wrapping_shr(right as u32) as i32),
        "and" => Some(left & right),
        "or" => Some(left | right),
        "xor" => Some(left ^ right),
        _ => None,
    }
}

pub(crate) fn constant_int(expr: &Expr<'_>) -> Option<i32> {
    constant_int_in(expr, None)
}

pub(super) fn constant_int_in(expr: &Expr<'_>, facades: Option<&Module<'_>>) -> Option<i32> {
    if let Some(facades) = facades
        && let Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } = expr
        && is_const_property(symbol)
    {
        let owner_key = match (&symbol.owner, &symbol.origin) {
            (Owner::Class(class), _) => Some(class.internal_name()),
            (Owner::Package { .. }, Origin::Source { file }) => Some(facades[*file].clone()),
            _ => None,
        };
        if let Some(owner_key) = owner_key
            && let Some(Constant::Int(n)) = facades.const_value(&owner_key, &symbol.name)
        {
            return Some(n);
        }
    }
    if let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        extension: None,
        ..
    } = expr
        && let Some(Constant::Int(n)) = primitive_companion_constant(symbol)
    {
        return Some(n);
    }
    // A Java `static final int` field with a `ConstantValue` (`Deflater.DEFLATED`) is a compile-time
    // constant too: `Deflater.DEFLATED.toByte()` is `bipush 8` in kotlinc 2.4.21 output (derived).
    if let Some(facades) = facades
        && let Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            dispatch,
            ..
        } = expr
        && symbol.java_field
        && symbol.is_static
        && (dispatch.is_none() || matches!(dispatch.as_deref(), Some(Expr::Object { .. })))
        && let Owner::Class(class) = &symbol.owner
        && descriptor(&symbol.ty).ok().as_deref() == Some("I")
        && let Some(Constant::Int(n)) =
            facades.java_const_value(&jvm_name(&class.internal_name()), &symbol.name)
    {
        return Some(n);
    }
    match expr {
        Expr::Const {
            value: kt_front::fir::Constant::Int(number),
            ..
        } => Some(*number),
        Expr::Call {
            function,
            dispatch: Some(left),
            extension: None,
            args,
            safe: false,
            ..
        } if matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/Int") =>
        {
            let [Argument::Value(right)] = args.as_slice() else {
                return None;
            };
            let (left, right) = (
                constant_int_in(left, facades)?,
                constant_int_in(right, facades)?,
            );
            int_binary(&function.name, left, right)
        }
        _ => None,
    }
}

pub(super) fn double_operator(name: &str) -> Option<i32> {
    Some(match name {
        "plus" => op::DADD,
        "minus" => op::DSUB,
        "times" => op::DMUL,
        "div" => op::DDIV,
        "rem" => op::DREM,
        _ => return None,
    })
}

pub(super) fn float_operator(name: &str) -> Option<i32> {
    Some(match name {
        "plus" => op::FADD,
        "minus" => op::FSUB,
        "times" => op::FMUL,
        "div" => op::FDIV,
        "rem" => op::FREM,
        _ => return None,
    })
}

/// A `Short`, `Byte` or `Char` operator on an `Int` operand (`Char` also takes a `Char` for `minus`):
/// the instruction, the result's descriptor and the narrowing of the result. `Short` and `Byte` give an
/// `Int`; `Char.plus(Int)` and `Char.minus(Int)` give a `Char` narrowed with `i2c`.
pub(super) fn small_operator(
    class: &str,
    name: &str,
    receiver: &Expr<'_>,
    argument: &Expr<'_>,
) -> Option<(i32, &'static str, Option<i32>)> {
    let receiver = descriptor(&receiver.ty()).ok()?;
    let argument = descriptor(&argument.ty()).ok()?;
    let opcode = int_operator(name)?;
    match (class, receiver.as_str(), argument.as_str()) {
        ("kotlin/Short" | "kotlin/Byte", "S" | "B", "I")
            if matches!(name, "plus" | "minus" | "times" | "div" | "rem") =>
        {
            Some((opcode, "I", None))
        }
        ("kotlin/Char", "C", "I") if matches!(name, "plus" | "minus") => {
            Some((opcode, "C", Some(op::I2C)))
        }
        ("kotlin/Char", "C", "C") if name == "minus" => Some((opcode, "I", None)),
        _ => None,
    }
}

/// The kind that two numeric operands of an operator or a comparison are converted to: `S`, `B` and `I`
/// are `int`s (`I`), then `J`, `F` and `D`, each wider than the one before. `None` when a side is not
/// numeric (`Char`, `Boolean`, a reference).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/BinaryOp.kt (derived from kotlinc
// output, probes mix2, mix3: `i + l` is `iload; i2l; lload; ladd`, `d - f` is `dload; fload; f2d; dsub`)
pub(super) fn promoted_kind(left: &str, right: &str) -> Option<&'static str> {
    fn rank(desc: &str) -> Option<usize> {
        match desc {
            "I" | "S" | "B" => Some(0),
            "J" => Some(1),
            "F" => Some(2),
            "D" => Some(3),
            _ => None,
        }
    }
    Some(["I", "J", "F", "D"][rank(left)?.max(rank(right)?)])
}

/// Whether a pushed value is a numeric primitive (`S`, `B` and `C` are `int`s on the stack).
pub(super) fn numeric_pushed(pushed: &str) -> bool {
    matches!(pushed, "I" | "S" | "B" | "C" | "J" | "F" | "D")
}

/// Converts the primitive on the stack to the kind `to` and returns `to` (`promoted_kind`).
pub(super) fn convert_to_kind(code: &mut Code<'_>, pushed: &str, to: &'static str) -> String {
    convert_primitive(code, pushed, to);
    to.to_owned()
}

/// A boxed numeric operand of an arithmetic operator, a `compareTo` or a unary minus, read as the primitive `kind`
/// before the operation. An erased generic value of a primitive type (`d.value` of `Slot2<Double>`) is read as
/// `kind`: `checkcast Number` and its `xValue()`, the kind the operation promotes to (`i.value + 1L` is `getValue;
/// checkcast Number; longValue; lconst_1; ladd`). A platform `Int!`/`Long!` wrapper is read as its own primitive
/// (`Integer.getInteger(p) + 1L` is `intValue; i2l; lconst_1; ladd`, no null check). Other operands are pushed as
/// they are. Derived from kotlinc output, probe `r44f2` (`d13`, `p1`, `p2`, `p3` of `target/probe-15r44f2`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/BinaryOp.kt (derived from kotlinc output)
pub(super) fn boxed_numeric_operand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
    kind: &str,
    check: bool,
) -> Result<String, String> {
    if !matches!(kind, "I" | "J" | "F" | "D") {
        return expression(code, facades, expr);
    }
    let own = descriptor(&expr.ty()).ok();
    let own = own
        .as_deref()
        .filter(|own| matches!(*own, "I" | "J" | "F" | "D"));
    if let Some(own) = own
        && matches!(expr.ty(), Type::Flexible(..))
    {
        let pushed = platform_receiver(code, facades, expr, own)?;
        return unbox_platform_operand(code, pushed, expr, own, check);
    }
    let pushed = expression(code, facades, expr)?;
    if own.is_none() {
        return Ok(pushed);
    }
    Ok(erased_number_read_checked(
        code, facades, expr, &pushed, kind, check,
    ))
}

/// An arithmetic operator (`plus`, `minus`, `times`, `div`, `rem`) whose operands are of different numeric
/// kinds (`s + 1L`, `b * 2.0`, `i + s`, `i + d`, `d - f`): both operands are converted to the wider kind, the
/// receiver first, and the operator of that kind is applied. The same-kind operators and `Long` with an `Int`
/// have their own lowering, so they return `None` before anything is emitted.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/BinaryOp.kt (derived from kotlinc
// output, probes mix2 `a1`..`a8`, `f4`..`f6`, mix4 `h1`, `h6`: `2` as a `Double` is `iconst_2; i2d`)
pub(super) fn mixed_arithmetic<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    name: &str,
    argument: &Expr<'a>,
    line: u32,
) -> Result<Option<String>, String> {
    if !matches!(name, "plus" | "minus" | "times" | "div" | "rem") {
        return Ok(None);
    }
    let (Ok(left), Ok(right)) = (descriptor(&receiver.ty()), descriptor(&argument.ty())) else {
        return Ok(None);
    };
    let Some(kind) = promoted_kind(&left, &right) else {
        return Ok(None);
    };
    let same_kind = left == right && !matches!(left.as_str(), "S" | "B");
    let int_argument = matches!(
        (left.as_str(), right.as_str()),
        ("I", "I") | ("J", "I") | ("S" | "B", "I")
    );
    if same_kind || int_argument {
        return Ok(None);
    }
    let opcode = match kind {
        "I" => int_operator(name),
        "J" => long_operator(name),
        "F" => float_operator(name),
        _ => double_operator(name),
    }
    .ok_or_else(|| format!("`{name}` of these operands is not lowered yet (row 15r44f)"))?;
    let entries_before = code.lines.len();
    let pushed = boxed_numeric_operand(code, facades, receiver, kind, false)?;
    if !numeric_pushed(&pushed) {
        return Err(format!(
            "`{name}` on a boxed operand is not lowered yet (row 15r44f2)"
        ));
    }
    convert_to_kind(code, &pushed, kind);
    // The operator's line is written again after a receiver that expanded inline, after its conversion and
    // before the argument: the entry the expansion wrote before the conversion moves there (derived from
    // kotlinc output: `kotlin.math.abs(twice) / 2.0` has `line 2: 0, 2: 5` (`ldc2_w 2.0`), not an entry at
    // the `l2d`; sweep `e27`, fixture `lines15u41l1`).
    if line != 0 && expands_inline(receiver) {
        let mapped = code.map_line(line);
        if code.lines.len() > entries_before
            && code.lines.last().is_some_and(|&(_, last)| last == mapped)
        {
            code.lines.pop();
        }
        code.line_again(line);
    }
    code.operands.push(kind.to_owned());
    let pushed = boxed_numeric_operand(code, facades, argument, kind, true);
    code.operands.pop();
    let pushed = pushed?;
    if !numeric_pushed(&pushed) {
        return Err(format!(
            "`{name}` on a boxed operand is not lowered yet (row 15r44f2)"
        ));
    }
    convert_to_kind(code, &pushed, kind);
    code.op(opcode);
    Ok(Some(kind.to_owned()))
}

/// The numeric value of a constant operand of type `Int`, `Long`, `Float` or `Double`: a literal, a
/// primitive companion constant (`Double.NaN`) or a `const val`.
pub(super) fn constant_number(expr: &Expr<'_>, facades: &Module<'_>) -> Option<ConstantNumber> {
    let value = match expr {
        Expr::Const { value, .. } => match value {
            kt_front::fir::Constant::Int(n) => Constant::Int(*n),
            kt_front::fir::Constant::Long(n) => Constant::Long(*n),
            kt_front::fir::Constant::Float(f) => Constant::Float(*f),
            kt_front::fir::Constant::Double(d) => Constant::Double(*d),
            _ => return None,
        },
        Expr::Call { .. } => folded_call(expr, facades)?,
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } => match primitive_companion_constant(symbol) {
            Some(value) => value,
            None if is_const_property(symbol) => {
                let owner = match (&symbol.owner, &symbol.origin) {
                    (Owner::Class(class), _) => class.internal_name(),
                    (Owner::Package { .. }, Origin::Source { file }) => facades[*file].clone(),
                    _ => return None,
                };
                facades.const_value(&owner, &symbol.name)?
            }
            None => return None,
        },
        _ => return None,
    };
    if !matches!(descriptor(&expr.ty()).as_deref(), Ok("I" | "J" | "F" | "D")) {
        return None;
    }
    match value {
        Constant::Int(n) => Some(ConstantNumber::Integral(i64::from(n))),
        Constant::Long(n) => Some(ConstantNumber::Integral(n)),
        Constant::Float(f) => Some(ConstantNumber::Floating(f64::from(f))),
        Constant::Double(d) => Some(ConstantNumber::Floating(d)),
        _ => None,
    }
}
