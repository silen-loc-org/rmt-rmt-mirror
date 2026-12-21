use super::*;

/// `x = value`: `iinc` when it adds or subtracts a small constant to `x` itself, as kotlinc does.
/// Reads a custom setter's backing field: `aload_0; getfield` for a member, `getstatic` for a top-level
/// property (kotlinc: `getfield; istore_2` for a `field` read into a temporary).
pub(super) fn backing_field_load<'a>(
    code: &mut Code<'a>,
    field: &BackingField,
) -> Result<String, String> {
    if let Some(outer) = &field.companion_outer {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            outer.clone(),
            crate::access::companion_field_accessor(&field.name),
            format!("(){}", field.descriptor),
            false,
        ));
        return Ok(field.descriptor.clone());
    }
    if !field.is_static {
        code.insn(Insn::Var(op::ALOAD, 0));
    }
    code.insn(Insn::Field(
        if field.is_static {
            op::GETSTATIC
        } else {
            op::GETFIELD
        },
        field.owner.clone(),
        field.name.clone(),
        field.descriptor.clone(),
    ));
    Ok(field.descriptor.clone())
}

/// Stores into a custom setter's backing field: the receiver is pushed first, then the value
/// (`aload_0; iload_1; iconst_1; iadd; putfield`, derived from kotlinc output, fixture `setbody15r19j`).
pub(super) fn backing_field_store<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    field: &BackingField,
    value: &Expr<'a>,
) -> Result<(), String> {
    if let Some(outer) = &field.companion_outer {
        let pushed = expression(code, facades, value)?;
        if pushed != field.descriptor
            && !(pushed.starts_with('L') && field.descriptor.starts_with('L'))
        {
            return Err(format!(
                "the value of the backing field {} does not have its type",
                field.name
            ));
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            outer.clone(),
            crate::access::companion_field_setter_accessor(&field.name),
            format!("({})V", field.descriptor),
            false,
        ));
        return Ok(());
    }
    if !field.is_static {
        code.insn(Insn::Var(op::ALOAD, 0));
    }
    let pushed = expression(code, facades, value)?;
    if pushed != field.descriptor && !(pushed.starts_with('L') && field.descriptor.starts_with('L'))
    {
        return Err(format!(
            "the value of the backing field {} does not have its type",
            field.name
        ));
    }
    code.insn(Insn::Field(
        if field.is_static {
            op::PUTSTATIC
        } else {
            op::PUTFIELD
        },
        field.owner.clone(),
        field.name.clone(),
        field.descriptor.clone(),
    ));
    Ok(())
}

/// The line of a block's closing brace, which a method's last line is on (kotlinc, fixture `setbody15r19j`).
pub fn block_end_line<'a>(code: &mut Code<'a>, body: &Expr<'a>) {
    if let Expr::Block { end_line, .. } = body {
        code.line(*end_line);
    }
}

/// The line that ends a custom setter. A setter written as `set(v) = expr` is a block of one line: the
/// return is on that line again, an entry of its own (kotlinc, fixture `setexpr15r19k`). A `{ }` block
/// on one line gets no entry of its own: the return shares the line (derived from kotlinc output,
/// fixture `accsemi15u29`, `set(v) { field = v }` after `get() = field;`).
/// Lowers a setter's body. A body that is one `Unit` inline call (`set(v) = run { println(v) }`, or the same in
/// braces) is a statement: its expansion ends with the two `nop`s of a discarded `Unit` call and no `Unit.INSTANCE`
/// push, as kotlinc has it (derived from kotlinc output, probe `b29a`). Any other body is an expression.
pub fn setter_body<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &Expr<'a>,
) -> Result<String, String> {
    if let Expr::Block { statements, .. } = body
        && let [Statement::Expr(call @ Expr::Call { function, .. })] = statements.as_slice()
        && function.flags.inline
        && is_unit(&call.ty())
    {
        block_statements(code, facades, statements)?;
        // The call's value is discarded, so the setter's `return` does not drop the expansion's last `nop`, as an
        // `@InlineOnly` call's returned value does (`return_value`).
        code.expansion_inline_only = false;
        return Ok("V".to_owned());
    }
    expression(code, facades, body)
}

/// The value a setter body leaves: an expression setter whose value is the `Unit` object (`set(v) = Unit`) emits no
/// `Unit.INSTANCE` push, so its value is `V` (derived from kotlinc output, probe `p29a`: `setX(int)` is a bare `return`).
pub fn setter_body_value(code: &mut Code<'_>, pushed: String) -> String {
    if pushed == "Lkotlin/Unit;" && code.drop_last_unit_push() {
        "V".to_owned()
    } else {
        pushed
    }
}

pub fn setter_end_line<'a>(code: &mut Code<'a>, body: &Expr<'a>, expression: bool) {
    // A one-line block whose last inline call reset the line (`set(v) { run { println(v) } }`) writes its return's
    // line again (derived from kotlinc output, probe `b29a`, `line 7: 22`).
    if let Expr::Block { line, end_line, .. } = body
        && line == end_line
        && (expression || code.line_reset_at == Some(code.line_count()))
    {
        code.line_forced(*end_line);
    } else {
        block_end_line(code, body);
    }
}

/// The `setter_flags` of a property whose setter is not the default: `0x40`, with the setter's visibility bits
/// (`66` for a `private set`). A setter with a body is not the default whatever its visibility
/// (kotlinc `DescriptorSerializer.propertyProto`, derived from kotlinc output, fixtures `cvar15r19f`, `setbody15r19j`).
pub fn setter_flags(property: &kt_front::symbols::PropertySymbol<'_>) -> i32 {
    // The accessor's modality is the property's: an `override` or `open` setter is open (`0x10`), an
    // abstract one abstract (`0x20`). Derived from kotlinc output: `b08` (`DoubleCounter.step`, setter
    // flags `0x54` = not default, open, protected).
    let modality = if property.modality == kt_front::symbols::Modality::Abstract {
        2 << 4
    } else if property.modality == kt_front::symbols::Modality::Open
        || crate::class::overrides(property)
    {
        1 << 4
    } else {
        0
    };
    if has_custom_setter(property) {
        let visibility = explicit_setter_visibility(property).unwrap_or(property.visibility);
        return 0x40 | modality | (crate::class::visibility_bits(visibility) << 1);
    }
    match explicit_setter_visibility(property) {
        Some(visibility) if visibility != property.visibility => {
            0x40 | modality | (crate::class::visibility_bits(visibility) << 1)
        }
        _ => 0,
    }
}

/// The name of the setter's `value` parameter in the metadata, when the setter is not the default: `value`
/// for a `private set` of a wider property, and the name the setter gives its parameter for a setter with a body.
pub fn setter_parameter_name(property: &kt_front::symbols::PropertySymbol<'_>) -> Option<String> {
    if has_custom_setter(property) {
        let name = property
            .declaration
            .and_then(|declaration| declaration.setter.as_ref())
            .and_then(|setter| setter.parameter.as_ref())
            .map_or_else(|| "value".to_owned(), |parameter| parameter.name.clone());
        return Some(name);
    }
    explicit_setter_visibility(property)
        .filter(|visibility| *visibility != property.visibility)
        .map(|_| "value".to_owned())
}

/// Whether a property's getter is written with a body (`get() { .. }` or `get() = expr`), which the getter
/// method runs.
pub fn has_custom_getter(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property
        .declaration
        .and_then(|declaration| declaration.getter.as_ref())
        .is_some_and(|getter| getter.body.is_some())
}

/// Whether a property's setter is written with a body (`set(v) { .. }`), which the setter method runs.
pub fn has_custom_setter(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property
        .declaration
        .and_then(|declaration| declaration.setter.as_ref())
        .is_some_and(|setter| setter.body.is_some())
}

/// The line of an assignment is written again at its store when its value is an `if` or a `when`: the store
/// follows the branches, which may be on other lines (`cur = if (n < 2) n + 1` / `else n + 2`). A declaration
/// is not (derived from kotlinc output, rows 15u39r, probes `r2`, `s4`, `r1b`).
pub(super) fn mark_store_line<'a>(code: &mut Code<'a>, value: &Expr<'a>, line: u32) {
    if matches!(value, Expr::If { .. } | Expr::When { .. }) {
        code.line(line);
    }
}

pub(super) fn set_local<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    id: LocalId,
    value: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    // `t = t?.plus("y")`, `t = t?.uppercase()`, `t = t?.substring(0)`, `t = t?.let { }`, `t = t?.replace("a", "b")`: a safe
    // call on the local it assigns reads its receiver in place or from a temporary, as in its value form (rows 15u36ah,
    // 15u36ah1, 15u36ah2: measured identical to kotlinc). A call with a lambda other than `let` (`takeIf { }`) is
    // byte-different in its value form too (its line and `goto` differ, row 15u36ah2a), so it stays refused.
    if let Expr::Call {
        function,
        dispatch,
        extension,
        args,
        safe: true,
        ..
    } = value
        && [dispatch, extension].into_iter().flatten().any(|receiver| {
            matches!(
                unwrap_smart_cast(receiver),
                Expr::GetLocal { id: source, .. } if *source == id
            )
        })
        && !(on_dispatch_string_plus(function, args, extension.is_some()) || args.is_empty())
        && function.name != "let"
        && args
            .iter()
            .any(|arg| matches!(arg, Argument::Value(Expr::Lambda(_))))
    {
        return Err(format!(
            "line {}: a safe call with a lambda on the local it assigns is not lowered yet (row 15u36ah2)",
            value.line()
        ));
    }
    if let Some(field) = code.backing_field.clone()
        && field.local == id
    {
        return backing_field_store(code, facades, &field, value);
    }
    if code.shared_locals.contains(&id)
        && let Some((slot, cell)) = code.slots.get(&id).cloned()
    {
        return store_shared(code, facades, slot, &cell, value);
    }
    if let Some(cell) = load_captured_cell(code, id)? {
        return store_element(code, facades, &cell, value);
    }
    let Some((slot, descriptor)) = code.slots.get(&id).cloned() else {
        return Err("assigning a captured local is not lowered yet".to_owned());
    };
    if let Expr::Call {
        function,
        dispatch: Some(receiver),
        args,
        ..
    } = value
        && let (Owner::Class(class), Expr::GetLocal { id: read, .. }) =
            (&function.owner, &**receiver)
        && *read == id
        && class.internal_name() == "kotlin/Int"
        && descriptor == "I"
        && let [
            Argument::Value(Expr::Const {
                value: kt_front::fir::Constant::Int(amount),
                ..
            }),
        ] = args.as_slice()
        && (function.name == "plus" || function.name == "minus")
        && !matches!(receiver.ty(), Type::Flexible(..))
        // A `var` that an inlined lambda writes is a `Ref` cell while kotlinc generates the lambda, so its
        // assignment is not an `iinc` (`iload; iconst_2; iadd; istore`, derived from kotlinc output, probe `f3`).
        && !(code.inline_lambda_depth > 0 && code.defaulted_locals.contains(&id))
    {
        let delta = if function.name == "plus" {
            *amount
        } else {
            -*amount
        };
        if (-128..=127).contains(&delta) {
            code.insn(Insn::Iinc(i32::from(slot), delta));
            return Ok(());
        }
    }
    // An inline call stored in a local is an expression of a statement, which kotlinc marks with its
    // line again after the expansion's return (`library::expand`).
    code.stored_expansion = matches!(value, Expr::Call { function, .. } if function.flags.inline);
    code.local_elvis = matches!(value, Expr::Elvis { left, .. } if matches!(left.as_ref(), Expr::Call { safe: true, .. }));
    code.store_value = true;
    // The value is the whole initializer of this local, not a link of a chain (`library::expand` takes it).
    code.local_initializer = code.stored_expansion;
    code.chain_inline_receiver = chain_on_inline(value);
    let pushed = expression(code, facades, value);
    code.store_value = false;
    code.stored_expansion = false;
    code.local_initializer = false;
    code.local_elvis = false;
    code.chain_inline_receiver = false;
    let mut pushed = pushed?;
    // A platform local (`var v = ai(n)`) holds its wrapper: a primitive assigned to it is boxed with
    // `valueOf`, as kotlinc has it (`bipush 7; Integer.valueOf; astore`; derived from kotlinc output, row 15r35aq9).
    if pushed != descriptor
        && !pushed.starts_with('L')
        && descriptor == crate::lambda::boxed(&pushed)
        && matches!(code.types.get(&id), Some(Type::Flexible(..)))
    {
        pushed = box_for(code, &pushed, &value.ty());
    }
    // A primitive assigned to a local of a reference type (`var n: Int? = 5; n = 7`, `var a: Any`) is
    // boxed first, as the declaration is (`Local` statement).
    // A `null` assigned to a boxed local is stored as it is (`aconst_null; astore`).
    if matches!(
        value,
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        }
    ) && descriptor.starts_with('L')
    {
        pushed = descriptor.clone();
    }
    if matches!(
        pushed.as_str(),
        "I" | "Z" | "C" | "J" | "D" | "F" | "B" | "S"
    ) && descriptor.starts_with('L')
    {
        crate::lambda::box_value(code, &pushed);
        pushed = descriptor.clone();
    }
    // A reference value assigned to a local of another reference type is cast to the declared type, as the
    // declaration is (`var e: Expr = Num(1); e = Bin(..)` is `checkcast Expr; astore`, a subclass value; `var s: String?`
    // from an erased `HashMap.get` is `checkcast String; astore`). Derived from kotlinc output (fixture `varassign15u4c`),
    // the upstream source of the assignment was not read.
    if pushed != descriptor
        && pushed.starts_with('L')
        && descriptor.starts_with('L')
        && let Some(declared) = code.types.get(&id).cloned()
        && crate::code::descriptor(&declared).is_ok_and(|wanted| wanted == descriptor)
    {
        checkcast_parameter(code, value, &pushed, &declared)?;
        pushed = descriptor.clone();
    }
    if pushed != descriptor {
        return Err(format!(
            "an assignment of {pushed} to {descriptor} is not lowered yet (row 15u4a)"
        ));
    }
    // An assignment whose value is an `if` or a `when` that spans lines is on its own line again at the store, after
    // the branches (`cur = if (n < 2) n + 1` / `else n + 2`: `line 4` at the `istore`). A declaration (`val x = if ..`)
    // is not (derived from kotlinc output, rows 15u39r, probes `r2`, `s4`, `s5`).
    mark_store_line(code, value, line);
    // The expansion of an unsigned operation resets the last line, which the store of its value writes again
    // (`h = h xor v`: `line 59` at the `istore`, derived from kotlinc output, probe `p3`).
    if super::println::unsigned_operation(value) && code.line_reset_at == Some(code.line_count()) {
        code.line_again(line);
    }
    code.store(&descriptor, slot);
    Ok(())
}

/// The element descriptor of a progression over `ty`, when it is `Int`, `Long` or `Char`.
pub(super) fn progression_elem(ty: &Type) -> Option<&'static str> {
    match descriptor(ty).ok()?.as_str() {
        "I" => Some("I"),
        "J" => Some("J"),
        "C" => Some("C"),
        _ => None,
    }
}

/// The element descriptor and whether a progression value is a range (`IntRange`, `LongRange`, `CharRange`: step 1,
/// increasing, `true`) or an `IntProgression` with a step (`false`). `None` for the other progression types.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/DefaultProgressionHandler.kt:DefaultProgressionHandler
pub(super) fn progression_value(ty: &Type) -> Option<(&'static str, bool)> {
    match descriptor(ty).ok()?.as_str() {
        "Lkotlin/ranges/IntRange;" => Some(("I", true)),
        "Lkotlin/ranges/LongRange;" => Some(("J", true)),
        "Lkotlin/ranges/CharRange;" => Some(("C", true)),
        "Lkotlin/ranges/IntProgression;" => Some(("I", false)),
        // A `LongProgression` or `CharProgression` local (`val r = 1L..n step 2`, `val c = 'a' downTo 'c'`), read in place
        // through `getFirst`, `getLast`, `getStep` as the `IntProgression` one is (probes v2, v4).
        "Lkotlin/ranges/LongProgression;" => Some(("J", false)),
        "Lkotlin/ranges/CharProgression;" => Some(("C", false)),
        _ => None,
    }
}

/// The reversal of `constant..counter` (`counter` down to the constant): kotlinc's `asReversed` header has
/// a constant last, so its `canOverflow` is false (`ProgressionHeaderInfo.canOverflow` with a const last and
/// step -1 is `last < Int.MIN_VALUE + 1`, which only `Int.MIN_VALUE` is). `None` when the constant is not one
/// that kotlinc lowers this way (a non-constant first, or `Int.MIN_VALUE`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/HeaderInfo.kt:ProgressionHeaderInfo.asReversed
pub(super) fn reversed_constant_last<'e, 'a>(
    facades: &Module<'a>,
    constant: &'e Expr<'a>,
    counter: &'e Expr<'a>,
) -> Option<Progression<'e, 'a>> {
    // `Int.MIN_VALUE` is a constant last like any other (`(MIN..n).reversed()`, fixture forrev15r45a1a4).
    let last = constant_int_in(constant, Some(facades))?;
    Some(Progression {
        kind: Kind::Reversed(last),
        elem: "I",
        first: Some(counter),
        last: Bound::Expr(constant),
        value: None,
    })
}

/// The constant of a progression bound of element `elem` when it fits in an `i32`: a `Char` literal, a `Long`
/// literal, or an `Int` constant. `None` for anything else (a `Long` outside `i32` is refused by the callers).
pub(super) fn elem_constant_in(expr: &Expr<'_>, facades: &Module<'_>, elem: &str) -> Option<i32> {
    match (elem, expr) {
        (
            "C",
            Expr::Const {
                value: kt_front::fir::Constant::Char(c),
                ..
            },
        ) => Some(i32::from(*c)),
        (
            "J",
            Expr::Const {
                value: kt_front::fir::Constant::Long(v),
                ..
            },
        ) => i32::try_from(*v).ok(),
        ("I", _) => constant_int_in(expr, Some(facades)),
        _ => None,
    }
}

/// Pushes a progression constant of element `elem`: an `int` for `Int` and `Char`, a `long` for `Long`.
pub(super) fn push_elem(code: &mut Code<'_>, elem: &str, value: i32) {
    if elem == "J" {
        push_constant(code, &Constant::Long(i64::from(value)), "J");
    } else {
        code.push_int(value);
    }
}

/// `(a..b).reversed()` on a `Char` or `Long` progression whose first element `a` is a constant: kotlinc's `asReversed`
/// header with a constant reversed last, so `canOverflow` is false (`Kind::Reversed`), as on `Int`. A non-constant `a`
/// is not measured for these types (rows 15r45a1a3a, 15r45a1a3b).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/HeaderInfo.kt:ProgressionHeaderInfo.asReversed
pub(super) fn reversed_char_or_long<'e, 'a>(
    facades: &Module<'a>,
    elem: &'static str,
    start: &'e Expr<'a>,
    end: &'e Expr<'a>,
) -> Result<Progression<'e, 'a>, String> {
    match elem_constant_in(start, facades, elem) {
        Some(last) => Ok(Progression {
            kind: Kind::Reversed(last),
            elem,
            first: Some(end),
            last: Bound::Expr(start),
            value: None,
        }),
        // A local `start` (`(k..n).reversed()`, `(k..'e').reversed()`): a descending loop from `end` to `start`, read
        // in place (`Kind::Down`, the bound tested at the head and before the step). Derived from kotlinc output
        // (probes g1, g2, g3: `istore` of the counter, `iload k; iload counter; if_icmpgt` at the head,
        // `iload counter; iload k; if_icmpeq` before the step, `iconst_m1; iadd; i2c` for `Char`, `ldc2_w -1; ladd` for `Long`).
        None if matches!(start, Expr::GetLocal { .. }) => {
            Ok(Progression {
                kind: Kind::Down,
                elem,
                first: Some(end),
                last: Bound::Expr(start),
                value: None,
            })
        }
        // A non-stable `start` (`(f()..'e').reversed()`, `(g()..n).reversed()`) is stored in a temporary before the counter
        // (`Bound::Early`), as on `Int` (fixture forrev15r45a1a1; probes v1, v2: `invokestatic f; istore_0`, the counter
        // `bipush 101`, `iload_0; iload_1; if_icmpgt` at the head).
        // Both bounds non-stable (`(f()..h()).reversed()`): the reversed last `f()` is stored first, then the counter `h()`
        // (`Bound::Early`, as on `Int`: probe a1 `invokestatic f; istore_0; invokestatic h; istore_1`, probe a2 for `Long`).
        None if !stable_bound(facades, start) => Ok(Progression {
            kind: Kind::Down,
            elem,
            first: Some(end),
            last: Bound::Early(start),
            value: None,
        }),
        // A `Long` constant outside the `Int` range is refused with the same row (its constant is not stored as an `int`).
        None => Err(
            "a for loop over a reversed Long progression whose bounds are not locals or constants is not lowered yet (row 15r45a1a3b2)"
                .to_owned(),
        ),
    }
}

/// A bound of a reversed progression that is read in place, with no side effect: a local (`Expr::GetLocal`) or a
/// constant. kotlinc stores any other bound in a temporary before the loop, in an order this lowering does not
/// measure (row 15r45a1a1a).
pub(super) fn stable_bound(facades: &Module<'_>, expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::GetLocal { .. }) || constant_int_in(expr, Some(facades)).is_some()
}

/// A `step` with a constant step below 1 on a `..` or `downTo` progression (`0..n step 0`, `5 downTo 0 step -1`,
/// `'a'..n step -2`): kotlinc's `StepHandler` checks a constant step at compile time and throws `IllegalArgumentException`
/// as the loop's first statement, so the loop is only that throw (probes b1, b2, b5, b6, b7, b10, d2, d3, d4, e1: the
/// message is `Step must be positive, was: <step>.`, the statements after the loop are dead). Returns the element and
/// the step. A nested bound that is not a local or a constant is refused (row 15r45b1a1: kotlinc evaluates it first).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
pub(super) fn step_below_one<'e, 'a>(
    facades: &Module<'a>,
    step: &Expr<'a>,
    nested: Option<&Progression<'e, 'a>>,
) -> Result<Option<(&'static str, i64)>, String> {
    let Some(nested) = nested else {
        return Ok(None);
    };
    if !matches!(nested.kind, Kind::Up | Kind::Down) {
        return Ok(None);
    }
    let by = if nested.elem == "J" {
        elem_constant_in(step, facades, "J")
            .map(i64::from)
            .or_else(|| constant_int_in(step, Some(facades)).map(i64::from))
    } else {
        constant_int_in(step, Some(facades)).map(i64::from)
    };
    let Some(by) = by.filter(|by| *by < 1) else {
        return Ok(None);
    };
    let stable = match (nested.first, &nested.last) {
        (Some(first), Bound::Expr(end)) => {
            stable_last_bound(facades, first, nested.elem)
                && stable_last_bound(facades, end, nested.elem)
        }
        _ => false,
    };
    if !stable {
        return Err(
            "`step` with a constant step below 1 on a progression whose bound is not a local or a constant is not lowered yet (row 15r45b1a1)"
                .to_owned(),
        );
    }
    Ok(Some((nested.elem, by)))
}

/// The last of an ascending `Char` or `Long` progression that `step` reads in place: a local or a constant of `elem`
/// (`'a'..k step 2`, `0L..n step 2`, probes s3, s5: `getProgressionLastElement(first, last, step)` reads the local).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
pub(super) fn stable_last_bound(facades: &Module<'_>, expr: &Expr<'_>, elem: &str) -> bool {
    matches!(expr, Expr::GetLocal { .. }) || elem_constant_in(expr, facades, elem).is_some()
}

pub(super) fn not_reversed_bounds() -> String {
    "a for loop over a reversed progression whose bound is not a local or a constant is not lowered yet (row 15r45a1a1a)"
        .to_owned()
}

/// The `step` of an `Int` `a..b` with a constant step from 1 to 127, as the inner of a reversal: `(k..n step 2).reversed()`
/// with a non-constant `k`. The forward form with a non-constant first is refused (row 15r45b1), but kotlinc's reversal of
/// it is measured (probe q4). `None` for any other receiver, so `progression` decides.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
pub(super) fn reversed_inner_step<'e, 'a>(
    facades: &Module<'a>,
    receiver: &'e Expr<'a>,
) -> Option<Progression<'e, 'a>> {
    let Expr::Call {
        function,
        dispatch,
        extension,
        args,
        ..
    } = receiver
    else {
        return None;
    };
    let Owner::Package {
        facade: Some(facade),
        ..
    } = &function.owner
    else {
        return None;
    };
    if facade.as_str() != "kotlin/ranges/RangesKt" || function.name != "step" {
        return None;
    }
    let range = extension.as_deref().or(dispatch.as_deref())?;
    let [Argument::Value(step)] = args.as_slice() else {
        return None;
    };
    let by = constant_int_in(step, Some(facades)).filter(|by| (1..=127).contains(by))?;
    let Expr::Call {
        function: range_function,
        dispatch: range_dispatch,
        args: range_args,
        ..
    } = range
    else {
        return None;
    };
    let (Some(first), Owner::Class(class)) = (range_dispatch.as_deref(), &range_function.owner)
    else {
        return None;
    };
    if range_function.name != "rangeTo" || class.internal_name().as_str() != "kotlin/Int" {
        return None;
    }
    let [Argument::Value(last)] = range_args.as_slice() else {
        return None;
    };
    Some(Progression {
        kind: Kind::Step(by),
        elem: "I",
        first: Some(first),
        last: Bound::Expr(last),
        value: None,
    })
}

/// The progression that `iterable` is, when `for` lowers it to a counted loop. `Ok(None)` leaves the
/// iterable to `element_loop`; an error refuses a progression that is not lowered yet.
pub(super) fn progression<'e, 'a>(
    code: &Code<'a>,
    facades: &Module<'a>,
    iterable: &'e Expr<'a>,
) -> Result<Option<Progression<'e, 'a>>, String> {
    if let Some(progression) = progression_header(code, facades, iterable)? {
        return Ok(Some(progression));
    }
    // `for (i in f())` with `f()` a progression value (`IntRange`, `LongRange`, `CharRange`, `IntProgression`, ...): kotlinc
    // stores the value in a temporary, then reads `getFirst`, `getLast` (and `getStep` unless a range) (probe v6 for
    // `IntRange`). A local is read in place (`progression_header`).
    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/DefaultProgressionHandler.kt:DefaultProgressionHandler
    if !matches!(iterable, Expr::GetLocal { .. })
        && let Some((elem, range)) = progression_value(&iterable.ty())
    {
        return Ok(Some(Progression {
            kind: Kind::Value { range },
            elem,
            first: None,
            last: Bound::Expr(iterable),
            value: Some(ValueSource::Computed(iterable)),
        }));
    }
    Ok(None)
}

/// The progression shape of a `for` iterable that is a `..`, `until`, `downTo`, `step`, `reversed()`, `indices` or a
/// progression local. `None` for other iterables.
pub(super) fn progression_header<'e, 'a>(
    code: &Code<'a>,
    facades: &Module<'a>,
    iterable: &'e Expr<'a>,
) -> Result<Option<Progression<'e, 'a>>, String> {
    match iterable {
        Expr::Call {
            function,
            dispatch,
            extension,
            args,
            ..
        } => {
            // `until(..).reversed()` has no header: an `until` has no inclusive last to reverse, so the
            // reversed progression is a value (kotlinc's DefaultProgressionHandler). Other reversals are refused.
            // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/HeaderInfo.kt:ProgressionHeaderInfo.asReversed
            if let Owner::Package {
                facade: Some(facade),
                ..
            } = &function.owner
                && facade.as_str() == "kotlin/ranges/RangesKt"
                && function.name == "reversed"
            {
                let Some(receiver) = extension.as_deref() else {
                    return Ok(None);
                };
                // Char and Long progressions, and other reversed shapes (`downTo`, `until`, `step` inside a reversal,
                // Char and Long: row 15r45a1a3e).
                let not_lowered = || {
                    "a for loop over this reversed progression is not lowered yet (row 15r45a1a3e)"
                        .to_owned()
                };
                let inner = match reversed_inner_step(facades, receiver) {
                    Some(inner) => Some(inner),
                    None => progression(code, facades, receiver)?,
                };
                return match inner {
                    // `s.indices.reversed()`: `size - 1` down to `0`, last-inclusive with a constant last.
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/IndicesHandlers.kt:IndicesHandler
                    Some(inner)
                        if inner.kind == Kind::Until
                            && inner.elem == "I"
                            && inner.first.is_none() =>
                    {
                        Ok(Some(Progression {
                            kind: Kind::Reversed(0),
                            elem: "I",
                            first: None,
                            last: inner.last,
                            value: None,
                        }))
                    }
                    // `(0L until n).reversed()`: the same value, a `LongProgression` (probe v4).
                    Some(inner) if inner.kind == Kind::Until && matches!(inner.elem, "I" | "J") => {
                        Ok(Some(Progression {
                            kind: Kind::Value { range: false },
                            elem: inner.elem,
                            first: None,
                            last: Bound::Expr(iterable),
                            value: Some(ValueSource::Reversed(receiver)),
                        }))
                    }
                    Some(Progression {
                        kind: Kind::Up,
                        elem,
                        first: Some(start),
                        last: Bound::Expr(end),
                        ..
                    }) if elem != "I" => reversed_char_or_long(facades, elem, start, end).map(Some),
                    // `('e' downTo 'a').reversed()`: the ascending `Char` header from `'a'` to `'e'`, last-inclusive with a
                    // constant last (`Kind::Inclusive`, the same loop as `'a'..'e' step 1`; probe v3).
                    Some(Progression {
                        kind: Kind::Down,
                        elem: "C",
                        first: Some(start),
                        last: Bound::Expr(end),
                        ..
                    }) if elem_constant_in(start, facades, "C").is_some()
                        && elem_constant_in(end, facades, "C").is_some() =>
                    {
                        let last = elem_constant_in(start, facades, "C").unwrap_or_default();
                        Ok(Some(Progression {
                            kind: Kind::Inclusive(last),
                            elem: "C",
                            first: Some(end),
                            last: Bound::Expr(start),
                            value: None,
                        }))
                    }
                    // `(a..b).reversed()`: `b` down to `a`, last-inclusive (`asReversed`). A constant `a` is the
                    // reversed last, `canOverflow` false (`Kind::Reversed`). A non-constant `a` makes `canOverflow`
                    // true: the reversed header is a `downTo` from `b` to `a` with a bound (`Kind::Down`).
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/HeaderInfo.kt:ProgressionHeaderInfo.canOverflow
                    Some(Progression {
                        kind: Kind::Up,
                        elem: "I",
                        first: Some(start),
                        last: Bound::Expr(end),
                        ..
                    }) => {
                        if constant_int_in(start, Some(facades)).is_some() {
                            reversed_constant_last(facades, start, end)
                                .map(Some)
                                .ok_or_else(not_lowered)
                        } else if stable_bound(facades, end) || !stable_bound(facades, start) {
                            // `(g()..n).reversed()`: the non-stable `g()` is the reversed last, stored in a temporary
                            // before the counter `n` (`Bound::Early`, fixture forrev15r45a1a1). Both non-stable
                            // (`(g()..h()).reversed()`): the same, the counter `h()` is evaluated after the temporary
                            // (probe j1, `invokestatic g; istore_0; invokestatic h; istore_1`).
                            let last = if stable_bound(facades, start) {
                                Bound::Expr(start)
                            } else {
                                Bound::Early(start)
                            };
                            Ok(Some(Progression {
                                kind: Kind::Down,
                                elem: "I",
                                first: Some(end),
                                last,
                                value: None,
                            }))
                        } else {
                            Err(not_reversed_bounds())
                        }
                    }
                    // `(n downTo k).reversed()`: `k` up to `n`, last-inclusive. A constant `n` is the reversed last
                    // (`Kind::Inclusive`, `canOverflow` false); otherwise `k` up to `n` is a bounded `Up` loop.
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/HeaderInfo.kt:ProgressionHeaderInfo.asReversed
                    Some(Progression {
                        kind: Kind::Down,
                        elem: "I",
                        first: Some(start),
                        last: Bound::Expr(end),
                        ..
                    }) => {
                        // The reversed last is `start`, which must be read in place. A non-stable `end` is the
                        // counter's first element, evaluated into the counter (`(n downTo g()).reversed()`, a
                        // `Kind::Up` whose first is `g()`, fixture forrev15r45a1a1).
                        if !stable_bound(facades, start) {
                            // `(n * 2 downTo h()).reversed()`: the non-stable `n * 2` is stored in a temporary before the
                            // counter `h()`, a `Kind::Up` (probe j2). A stable `end` with a non-stable `start` is not measured.
                            if stable_bound(facades, end) {
                                return Err(not_reversed_bounds());
                            }
                            Ok(Some(Progression {
                                kind: Kind::Up,
                                elem: "I",
                                first: Some(end),
                                last: Bound::Early(start),
                                value: None,
                            }))
                        } else if let Some(last) = constant_int_in(start, Some(facades)) {
                            if !stable_bound(facades, end) {
                                return Err(not_reversed_bounds());
                            }
                            Ok(Some(Progression {
                                kind: Kind::Inclusive(last),
                                elem: "I",
                                first: Some(end),
                                last: Bound::Expr(start),
                                value: None,
                            }))
                        } else {
                            Ok(Some(Progression {
                                kind: Kind::Up,
                                elem: "I",
                                first: Some(end),
                                last: Bound::Expr(start),
                                value: None,
                            }))
                        }
                    }
                    // `(a..b step c).reversed()` on `Int`, `c` positive: the counter starts at `getProgressionLastElement(a, b, c)`
                    // (a call before the loop) and steps by `-c`. A constant `a` is the reversed last (`counted_inclusive_loop`);
                    // a local `a` is read in place (`reversed_step_loop`). Derived from kotlinc output (`(0..n step 2)`,
                    // `(1..n step 2)`, `(0..5 step 2)`, `(k..n step 2)`, probes r1 and q4).
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/HeaderInfo.kt:ProgressionHeaderInfo.asReversed
                    Some(Progression {
                        kind: Kind::Step(by),
                        elem: "I",
                        first: Some(start),
                        last: Bound::Expr(end),
                        ..
                    }) if by > 0 => {
                        // A non-stable first and bound at once is not measured. A non-stable bound is stored first, with
                        // a constant first (`counted_inclusive_loop`); a non-stable first is stored before the counter
                        // (`reversed_step_loop`), with a stable bound.
                        if !stable_bound(facades, start) && !stable_bound(facades, end) {
                            return Err(
                                "a for loop over a reversed `step` progression whose first element is not a local or a constant is not lowered yet (row 15r45a1a2a1)"
                                    .to_owned(),
                            );
                        }
                        // An empty constant one (`(5..4 step 2).reversed()`) is the same header: the counter is
                        // `getProgressionLastElement(5, 4, 2)` and the guard `5 > counter` exits (probe e3).
                        if !stable_bound(facades, end)
                            && constant_int_in(start, Some(facades)).is_none()
                        {
                            return Err(
                                "a for loop over a reversed `step` progression whose bound is not a local or a constant is not lowered yet (row 15r45a1a2a1)"
                                    .to_owned(),
                            );
                        }
                        Ok(Some(Progression {
                            kind: Kind::ReversedStep(by),
                            elem: "I",
                            first: Some(end),
                            last: Bound::Expr(start),
                            value: None,
                        }))
                    }
                    // `(a downTo b step c).reversed()`: the counter is the last element `getProgressionLastElement(a, b, -c)`,
                    // the loop ascends to `a` with the step `c` in a temporary (`reversed_down_step_loop`; probes k1, k2, k3, k5).
                    Some(Progression {
                        kind: Kind::Step(by),
                        elem,
                        first: Some(start),
                        last: Bound::Expr(end),
                        ..
                    }) if by < 0
                        && stable_last_bound(facades, start, elem)
                        && stable_last_bound(facades, end, elem) =>
                    {
                        Ok(Some(Progression {
                            kind: Kind::ReversedDownStep(-by),
                            elem,
                            first: Some(end),
                            last: Bound::Expr(start),
                            value: None,
                        }))
                    }
                    // `(0L..n step 2).reversed()` and `('a'..'e' step 2).reversed()` with a constant first: the counter is
                    // `getProgressionLastElement(a, b, c)` in the element's type, the counted loop of `ReversedStep`. A local
                    // first is not measured for these types (row 15r45a1a2c2).
                    Some(Progression {
                        kind: Kind::Step(by),
                        elem,
                        first: Some(start),
                        last: Bound::Expr(end),
                        ..
                    }) if by > 0
                        && matches!(elem, "C" | "J")
                        && elem_constant_in(start, facades, elem).is_some()
                        && stable_last_bound(facades, end, elem) =>
                    {
                        Ok(Some(Progression {
                            kind: Kind::ReversedStep(by),
                            elem,
                            first: Some(end),
                            last: Bound::Expr(start),
                            value: None,
                        }))
                    }
                    Some(Progression {
                        kind: Kind::Step(_),
                        elem,
                        ..
                    }) => Err(if matches!(elem, "C" | "J") {
                        "a for loop over a reversed `step` of a Char or Long progression whose first element is not a constant is not lowered yet (row 15r45a1a2c2)"
                            .to_owned()
                    } else {
                        "a for loop over a reversed `step` progression whose bounds are not locals or constants is not lowered yet (row 15r45a1a2c1)"
                            .to_owned()
                    }),
                    _ => Err(not_lowered()),
                };
            }
            let [Argument::Value(last)] = args.as_slice() else {
                return Ok(None);
            };
            // `first..last` as a member of `Int`, `Long` or `Char` (`Int.rangeTo`).
            if let (Some(first), Owner::Class(class)) = (dispatch.as_deref(), &function.owner)
                && function.name == "rangeTo"
                && matches!(
                    class.internal_name().as_str(),
                    "kotlin/Int" | "kotlin/Long" | "kotlin/Char"
                )
                && let Some(elem) = progression_elem(&first.ty())
            {
                return Ok(Some(Progression {
                    kind: Kind::Up,
                    elem,
                    first: Some(first),
                    last: Bound::Expr(last),
                    value: None,
                }));
            }
            let facade = match &function.owner {
                Owner::Package {
                    facade: Some(facade),
                    ..
                } => facade.as_str(),
                _ => return Ok(None),
            };
            if facade != "kotlin/ranges/RangesKt"
                || !matches!(function.name.as_str(), "until" | "downTo" | "step")
            {
                return Ok(None);
            }
            let Some(receiver) = extension.as_deref().or(dispatch.as_deref()) else {
                return Ok(None);
            };
            match function.name.as_str() {
                "until" | "downTo" => {
                    let Some(elem) = progression_elem(&receiver.ty()) else {
                        return Ok(None);
                    };
                    let kind = if function.name == "until" {
                        Kind::Until
                    } else {
                        Kind::Down
                    };
                    Ok(Some(Progression {
                        kind,
                        elem,
                        first: Some(receiver),
                        last: Bound::Expr(last),
                        value: None,
                    }))
                }
                _ => {
                    // `(a..b) step c` on `Int`, and `(a downTo b) step c`, with a constant `c` (kotlinc's
                    // `getProgressionLastElement`). The nested progression is a `..` or `downTo` with a
                    // constant last for `downTo`; other progressions and steps are refused.
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
                    let nested = progression(code, facades, receiver)?;
                    if let Some((elem, by)) = step_below_one(facades, last, nested.as_ref())? {
                        return Ok(Some(Progression {
                            kind: Kind::Value { range: false },
                            elem,
                            first: None,
                            last: Bound::Expr(iterable),
                            value: Some(ValueSource::StepBelowOne(by)),
                        }));
                    }
                    let inner = match nested {
                        // `'a'..'e' step 2`: an ascending `Char` progression with constant first and last; kotlinc's
                        // `getProgressionLastElement` takes ints and its result is narrowed with `i2c`.
                        // Derived from kotlinc output (fixture whenchar15u34: `bipush 97; bipush 101; iconst_2;
                        // invokestatic getProgressionLastElement(III)I; i2c; istore_1`).
                        Some(inner)
                            if inner.elem == "C"
                                && inner.kind == Kind::Up
                                && inner.first.is_some_and(|first| {
                                    elem_constant_in(first, facades, "C").is_some()
                                })
                                && matches!(inner.last, Bound::Expr(end) if stable_last_bound(facades, end, "C")) =>
                        {
                            inner
                        }
                        // `1L..5L step 2`: an ascending `Long` progression with constant first and last (probes c2, c5).
                        Some(inner)
                            if inner.elem == "J"
                                && inner.kind == Kind::Up
                                && inner.first.is_some_and(|first| {
                                    elem_constant_in(first, facades, "J").is_some()
                                })
                                && matches!(inner.last, Bound::Expr(end) if stable_last_bound(facades, end, "J")) =>
                        {
                            inner
                        }
                        // `'e' downTo 'a' step 2`: a descending `Char` progression with constant first and last (probe c4).
                        Some(inner)
                            if inner.elem == "C"
                                && inner.kind == Kind::Down
                                && inner.first.is_some_and(|first| {
                                    elem_constant_in(first, facades, "C").is_some()
                                })
                                && matches!(inner.last, Bound::Expr(end) if elem_constant_in(end, facades, "C").is_some()) =>
                        {
                            inner
                        }
                        // `10L downTo 0L step 3`: a descending `Long` progression with a constant last (fixture
                        // forrevchar15r45a1a3: `getProgressionLastElement(JJJ)J` with a `ldc2_w` step).
                        Some(inner)
                            if inner.elem == "J"
                                && inner.kind == Kind::Down
                                && matches!(inner.last, Bound::Expr(end) if elem_constant_in(end, facades, "J").is_some()) =>
                        {
                            inner
                        }
                        Some(inner)
                            if inner.elem == "I"
                                && match inner.kind {
                                    Kind::Up => inner.first.is_some(),
                                    Kind::Down => matches!(
                                        inner.last,
                                        Bound::Expr(end) if constant_int_in(end, Some(facades)).is_some()
                                    ),
                                    _ => false,
                                } =>
                        {
                            inner
                        }
                        // `0 until n step 2`: an `until` has no inclusive last for `step` to revert to, so the stepped
                        // value is an `IntProgression` temporary read through `getFirst`, `getLast`, `getStep`
                        // (`ValueSource::Stepped`). Derived from kotlinc output (fixtures forrange15r45a4, probes u1, u2).
                        // A positive constant step is the same form: `step 1` (row 15r45a4a) and steps 127, 128, 1000,
                        // 40000 were measured identical (probe `st`). Step 0 and a negative step throw at run time: refused.
                        // A `Char` step is an `Int`; a `Long` step is a `Long` constant (`'a' until 'e' step 2`,
                        // `0L until n step 2`: `CharProgression.step(I)`, `LongProgression.step(J)`, probes `cl`).
                        Some(inner)
                            if inner.kind == Kind::Until
                                && matches!(inner.elem, "I" | "C" | "J") =>
                        {
                            let step = if inner.elem == "J" {
                                elem_constant_in(last, facades, "J")
                            } else {
                                constant_int_in(last, Some(facades))
                            }
                            .filter(|step| *step >= 1);
                            let Some(step) = step else {
                                // A non-constant step, or a constant one below 1, is `RangesKt.step(until, k)` as a
                                // positive constant one is (probes s1, s3: the stdlib throws for a step below 1). The
                                // step is an `int` for `Int` and `Char`, a `long` for `Long` (row 15r45a4c1, probe s1:
                                // `RangesKt.step(CharProgression, I)`; probe s2: `RangesKt.step(LongProgression, J)`).
                                // A constant step below 1 on `Char` or `Long` is the same call with the constant (probes
                                // b3, b4, d5: `iconst_0; invokestatic RangesKt.step`, the stdlib throws at run time). Derived from kotlinc output.
                                let by_descriptor = if inner.elem == "J" { "J" } else { "I" };
                                if descriptor(&last.ty())? == by_descriptor {
                                    return Ok(Some(Progression {
                                        kind: Kind::Value { range: false },
                                        elem: inner.elem,
                                        first: None,
                                        last: Bound::Expr(iterable),
                                        value: Some(ValueSource::SteppedBy(receiver, last)),
                                    }));
                                }
                                return Err(
                                    "`step` of an `until` progression with a step that is not a positive constant is not lowered yet (row 15r45a4c1)"
                                        .to_owned(),
                                );
                            };
                            return Ok(Some(Progression {
                                kind: Kind::Value { range: false },
                                elem: inner.elem,
                                first: None,
                                last: Bound::Expr(iterable),
                                value: Some(ValueSource::Stepped(receiver, step)),
                            }));
                        }
                        // A `downTo` with a non-constant last, `Int` only. A local or a constant is read in place, as
                        // kotlinc reads it (`n downTo k step 2`); another bound is stored in a temporary before the
                        // counter (`Bound::Early`: `n downTo n - 5 step 2`, `n downTo g() step 2`).
                        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
                        Some(inner) if inner.kind == Kind::Down && inner.elem == "I" => {
                            let Bound::Expr(end) = inner.last else {
                                return Err(
                                    "`step` of this progression is not lowered yet (row 15r45b1)"
                                        .to_owned(),
                                );
                            };
                            Progression {
                                kind: Kind::Down,
                                elem: "I",
                                first: inner.first,
                                last: if stable_bound(facades, end) {
                                    Bound::Expr(end)
                                } else {
                                    Bound::Early(end)
                                },
                                value: None,
                            }
                        }
                        _ => {
                            // A `Char` or `Long` progression with a non-constant end or first (`'a'..n step 2`).
                            return Err(if progression_elem(&receiver.ty()) == Some("I") {
                                "`step` of this progression is not lowered yet (row 15r45b1)"
                            } else {
                                "`step` of this Char or Long progression is not lowered yet (row 15r45a1a3d1)"
                            }
                            .to_owned());
                        }
                    };
                    // A `Long` progression's step is a `Long` (`step 3` of `downTo` on `Long` is `3L`); a `Char` one is an `Int`.
                    let step = if inner.elem == "J" {
                        elem_constant_in(last, facades, "J")
                    } else {
                        constant_int_in(last, Some(facades))
                    }
                    // An ascending `Int` step may be any positive constant: kotlinc adds it with `iadd` above 127 (probes
                    // p3, p7: `sipush 200`, `iload; sipush 128; iadd`). A `downTo` keeps 1 to 127.
                    .filter(|step| {
                        if inner.elem == "I" && inner.kind == Kind::Up {
                            *step >= 1
                        } else {
                            (1..=127).contains(step)
                        }
                    });
                    let Some(step) = step else {
                        if constant_int_in(last, Some(facades)).is_some_and(|step| step < 1) {
                            return Err(
                                "`step` with a constant step below 1 of this progression is not lowered yet (row 15r45b1a2)"
                                    .to_owned(),
                            );
                        }
                        // `0..n step s` and `s..n step s` with a local or constant first and a local step `s` (probes t1, p1):
                        // `StepBy`. The last is read in place when it is stable, else stored before the step check (probe p2).
                        if inner.elem == "I"
                            && inner.kind == Kind::Up
                            && matches!(last, Expr::GetLocal { .. })
                            && descriptor(&last.ty())? == "I"
                            && let (Some(first), Bound::Expr(end)) = (inner.first, &inner.last)
                            && stable_bound(facades, first)
                        {
                            return Ok(Some(Progression {
                                kind: Kind::StepBy,
                                elem: "I",
                                first: Some(first),
                                last: Bound::Expr(end),
                                value: Some(ValueSource::StepBy(last)),
                            }));
                        }
                        return Err(
                            "`step` with a non-constant step is not lowered yet (row 15r45b1)"
                                .to_owned(),
                        );
                    };
                    // A `Char` or `Long` step of 1 is not measured (its header may differ from `Int`'s): row 15r45a1a3c.
                    if inner.elem != "I" && step == 1 {
                        // `'a'..'e' step 1` and `1L..5L step 1` with constant ends: the nested last-inclusive header
                        // (`Kind::Inclusive`, the counter copied, `iconst_1; iadd; i2c` for `Char`, `lconst_1; ladd`
                        // for `Long`, and a `Long` keeps its guard). Derived from kotlinc output (probes c1, c2).
                        if inner.kind == Kind::Up
                            && let (Some(first), Bound::Expr(end)) = (inner.first, &inner.last)
                            && elem_constant_in(first, facades, inner.elem).is_some()
                            && let Some(last) = elem_constant_in(end, facades, inner.elem)
                        {
                            return Ok(Some(Progression {
                                kind: Kind::Inclusive(last),
                                elem: inner.elem,
                                first: inner.first,
                                last: inner.last,
                                value: None,
                            }));
                        }
                        // `0L..n step 1` and `'a'..n step 1` with a constant first and a local last: kotlinc's `StepHandler` returns
                        // the nested `..` when the step equals the nested step (`if (stepArg == nestedStep.abs) return nestedInfo`), so
                        // the class is the one of `0L..n` (probes u4, u5, u3: the same bytes, `lcmp; ifgt` guard for `Long`,
                        // `if_icmpgt` guard for `Char`, `lconst_1; ladd` and `iconst_1; iadd; i2c`). Derived from kotlinc output.
                        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
                        if matches!(inner.elem, "J" | "C")
                            && inner.kind == Kind::Up
                            && let (Some(first), Bound::Expr(end)) = (inner.first, &inner.last)
                            && elem_constant_in(first, facades, inner.elem).is_some()
                            && matches!(end, Expr::GetLocal { .. })
                        {
                            return Ok(Some(inner));
                        }
                        return Err(
                            "a `step` of 1 on a Char or Long progression is not lowered yet (row 15r45a1a3d1)"
                                .to_owned(),
                        );
                    }
                    if inner.elem != "I" {
                        return Ok(Some(Progression {
                            kind: Kind::Step(if inner.kind == Kind::Down {
                                -step
                            } else {
                                step
                            }),
                            elem: inner.elem,
                            first: inner.first,
                            last: inner.last,
                            value: None,
                        }));
                    }
                    // A step of 1 is the nested progression itself, when it is last-inclusive (`..`). A `downTo`
                    // reverted to its inclusive last is a reversed loop, which is not lowered yet (row 15r45a1a).
                    if step == 1 {
                        if inner.kind == Kind::Up {
                            // `0..4 step 1`: kotlinc's `StepHandler` returns the nested header, which is `..` with a
                            // constant last that cannot overflow (`canOverflow` false). `RangeToHandler` had made
                            // it `until 5` for `preferJavaLikeCounterLoop`, but the reverted last-inclusive header
                            // keeps `canOverflow` false, so the loop is the if-guarded do-while, not the `until` one.
                            // Derived from kotlinc output (`0..4 step 1`, `n..4 step 1`); `..` with a last that is
                            // not constant keeps the nested header (`canOverflow` true).
                            // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
                            if let (Some(first), Bound::Expr(end)) = (inner.first, &inner.last)
                                && let Some(last) = constant_int_in(end, Some(facades))
                            {
                                return Ok(Some(Progression {
                                    kind: Kind::Inclusive(last),
                                    elem: "I",
                                    first: Some(first),
                                    last: Bound::Expr(end),
                                    value: None,
                                }));
                            }
                            return Ok(Some(inner));
                        }
                        // `n downTo 0 step 1`: the nested `downTo` reverted to its inclusive last (`0`), which is
                        // a constant, so the loop is the reversed one (`StepHandler` returns the nested header).
                        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
                        if let (Kind::Down, Some(start), Bound::Expr(end)) =
                            (inner.kind, inner.first, &inner.last)
                            && let Some(reversed) = reversed_constant_last(facades, end, start)
                        {
                            return Ok(Some(reversed));
                        }
                        return Err(
                            "a for loop over this reversed progression is not lowered yet (row 15r45a1a)"
                                .to_owned(),
                        );
                    }
                    let descending = inner.kind == Kind::Down;
                    // An ascending first may be a local too (`s..n step 4`, probe p4); a `downTo` needs a constant.
                    let first_constant = inner
                        .first
                        .is_some_and(|first| stable_bound(facades, first));
                    if !descending && !first_constant {
                        return Err(
                            "`step` with a non-constant first element is not lowered yet (row 15r45b1)"
                                .to_owned(),
                        );
                    }
                    Ok(Some(Progression {
                        kind: Kind::Step(if descending { -step } else { step }),
                        elem: "I",
                        first: inner.first,
                        last: inner.last,
                        value: None,
                    }))
                }
            }
        }
        // `array.indices`, `list.indices` (`0 until size`) and `string.indices` (`0 until length`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            ..
        } if symbol.name == "indices"
            && matches!(symbol.origin, Origin::Builtin | Origin::Kotlin) =>
        {
            let receiver_class = symbol
                .receiver
                .as_ref()
                .and_then(erased_class)
                .map(|class| class.internal_name());
            let sized = match receiver_class.as_deref() {
                Some("kotlin/collections/Collection") => Sized::Collection,
                // `CharSequence.indices` of any receiver: a `String` or a `CharSequence` (row 15r45a7).
                Some("kotlin/CharSequence") => Sized::Chars,
                Some(name) if name.starts_with("kotlin/") && name.ends_with("Array") => {
                    Sized::Array
                }
                _ => return Ok(None),
            };
            Ok(Some(Progression {
                kind: Kind::Until,
                elem: "I",
                first: None,
                last: Bound::Size { receiver, sized },
                value: None,
            }))
        }
        // An `IntRange` local (`val r = 0..n`), read in place: its first and last are read from it.
        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/DefaultProgressionHandler.kt:DefaultProgressionHandler
        // A progression local or parameter is read in place, `var` or `val`, whatever its element (kotlinc reads
        // `getFirst`, `getLast` before the body, so a `var` is not copied): `val r = 0..n step 3` (an
        // `IntProgression`), `var r = 0..n`, `fun f(r: LongRange)`. Measured with kotlinc (row 15r45a2b1).
        Expr::GetLocal { id, ty, .. }
            if code.slots.contains_key(id)
                && !code.shared_locals.contains(id)
                && progression_value(ty).is_some() =>
        {
            // `val r: IntProgression = 0..n` is read through its `IntRange` initializer. A `var` of the same declared type
            // is read in place, as its initializer is stored `checkcast IntProgression` (probe v1, fixture
            // forrange15r45a2a). Other widened progressions are not lowered yet (row 15r45a2a).
            if code.widened_progressions.contains(id) && !code.var_locals.contains(id) {
                if descriptor(ty).is_ok_and(|d| d != "Lkotlin/ranges/IntProgression;") {
                    return Err(
                        "a for loop over a progression local declared wider than its initializer is not lowered yet (row 15r45a2a)"
                            .to_owned(),
                    );
                }
                return Ok(Some(Progression {
                    kind: Kind::Value { range: true },
                    elem: "I",
                    first: None,
                    last: Bound::Expr(iterable),
                    value: Some(ValueSource::Widened(*id)),
                }));
            }
            let Some((elem, range)) = progression_value(ty) else {
                return Ok(None);
            };
            Ok(Some(Progression {
                kind: Kind::Value { range },
                elem,
                first: None,
                last: Bound::Expr(iterable),
                value: Some(ValueSource::Local(*id)),
            }))
        }
        _ => Ok(None),
    }
}

/// Pushes the size of an `indices` receiver: `arraylength` of an array, `CharSequence.length` of a `String`,
/// `Collection.size` of a collection.
pub(super) fn push_size<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    sized: Sized,
) -> Result<(), String> {
    let pushed = expression(code, facades, receiver)?;
    if sized == Sized::Array {
        if !pushed.starts_with('[') {
            return Err("`indices` of this value is not lowered yet (row 15r45d)".to_owned());
        }
        // An array of arrays is cast to `Object[]` for its length, as `.size` is (derived from kotlinc output, probe `Rj`).
        if pushed.starts_with("[[") {
            code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Object;".to_owned()));
        }
        code.op(op::ARRAYLENGTH);
    } else if sized == Sized::Chars {
        // `"ab".indices` reads `CharSequence.length` of the `String`, as kotlinc does; a `CharSequence` receiver is
        // read without a cast (`cs.indices`, probe p8). Derived from kotlinc output.
        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/IndicesHandlers.kt:CharSequenceIndicesHandler
        if pushed != "Ljava/lang/CharSequence;" {
            code.insn(Insn::Type(
                op::CHECKCAST,
                "java/lang/CharSequence".to_owned(),
            ));
        }
        code.insn(Insn::Method(
            op::INVOKEINTERFACE,
            "java/lang/CharSequence".to_owned(),
            "length".to_owned(),
            "()I".to_owned(),
            true,
        ));
    } else {
        // The size of a collection is read through `Collection`, as kotlinc's inlined `indices` does. A receiver typed
        // `Collection` is read without the cast (`fun f(xs: Collection<Int>)`: `aload_0; invokeinterface size`).
        if pushed != "Ljava/util/Collection;" {
            code.insn(Insn::Type(op::CHECKCAST, "java/util/Collection".to_owned()));
        }
        code.insn(Insn::Method(
            op::INVOKEINTERFACE,
            "java/util/Collection".to_owned(),
            "size".to_owned(),
            "()I".to_owned(),
            true,
        ));
    }
    Ok(())
}

/// The bound of a progression, evaluated after the counter is stored: a local's slot is read in place,
/// any other value goes to a temporary (`n * 2`, `g()`, `list.size`), and `indices` takes the size.
pub(super) fn bound_operand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    last: &Bound<'_, 'a>,
    constant: Option<i32>,
    elem: &str,
) -> Result<Operand, String> {
    match last {
        // An early bound is stored by `progression_loop` before the counter, never read here.
        Bound::Early(_) => {
            Err("a for loop over this early bound is not lowered yet (row 15r45a1a1a)".to_owned())
        }
        Bound::Size { receiver, sized } => {
            push_size(code, facades, receiver, *sized)?;
            let slot = code.temporary("I");
            code.store("I", slot);
            Ok(Operand::Slot(slot))
        }
        Bound::Expr(expr) => {
            if let Some(constant) = constant {
                return Ok(Operand::Const(constant));
            }
            match expr {
                Expr::GetLocal { id, ty, .. }
                    if code.slots.contains_key(id)
                        && !code.shared_locals.contains(id)
                        && descriptor(ty).is_ok_and(|d| d == elem) =>
                {
                    Ok(Operand::Slot(code.slot_of(*id)?.0))
                }
                // A captured `val` is a field of the class, read at each test (row 15u35f2h1).
                Expr::GetLocal { id, ty, .. }
                    if !code.slots.contains_key(id)
                        && code.captured_fields.contains_key(id)
                        && !code.shared_locals.contains(id)
                        && descriptor(ty).is_ok_and(|d| d == elem) =>
                {
                    Ok(Operand::Captured(*id))
                }
                other => {
                    let pushed = expression(code, facades, other)?;
                    // `0L until n` with an `Int` bound: `Long.until(Int)` converts the bound (`i2l`).
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/ForLoopsLowering.kt:ForLoopsLowering
                    match (pushed.as_str(), elem) {
                        (found, wanted) if found == wanted => {}
                        ("I", "J") => code.op(op::I2L),
                        _ => {
                            return Err(
                                "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                                    .to_owned(),
                            );
                        }
                    }
                    let slot = code.temporary(elem);
                    code.store(elem, slot);
                    Ok(Operand::Slot(slot))
                }
            }
        }
    }
}

/// Jumps to `label` when `counter <icmp> bound` holds: `if_icmpXX` for `Int` and `Char`, `lcmp; ifXX` for `Long`.
pub(super) fn compare_and_jump(code: &mut Code<'_>, elem: &str, icmp: i32, label: usize) {
    if elem == "J" {
        code.op(op::LCMP);
        let jump = match icmp {
            op::IF_ICMPGE => op::IFGE,
            op::IF_ICMPGT => op::IFGT,
            op::IF_ICMPLE => op::IFLE,
            _ => op::IFEQ,
        };
        code.insn(Insn::Jump(jump, label));
    } else {
        code.insn(Insn::Jump(icmp, label));
    }
}

/// Adds `by` to the counter: `iinc` for `Int`, `iload; iconst_m1..5; iadd; i2c; istore` for `Char` (the step is
/// pushed as an `int`), `lload; lconst/ldc2_w; ladd; lstore` for `Long` (derived from kotlinc output: `iconst_m1`
/// and `ldc2_w -1l` for a step of -1, `iconst_2` for a step of 2).
pub(super) fn step_counter(code: &mut Code<'_>, elem: &str, counter: u16, by: i32) {
    match elem {
        "C" => {
            code.load("I", counter);
            code.push_int(by);
            code.op(op::IADD);
            code.op(op::I2C);
            code.store("I", counter);
        }
        "J" => {
            code.load("J", counter);
            push_constant(code, &Constant::Long(i64::from(by)), "J");
            code.op(op::LADD);
            code.store("J", counter);
        }
        // `iinc` takes a byte; a larger step is `iload; sipush 200; iadd; istore` (probe p3).
        _ if (-128..=127).contains(&by) => code.insn(Insn::Iinc(i32::from(counter), by)),
        _ => {
            code.load("I", counter);
            code.push_int(by);
            code.op(op::IADD);
            code.store("I", counter);
        }
    }
}

/// A `for` over a progression value, as kotlinc's `DefaultProgressionHandler` lowers it: the first
/// element, the last element and the step are read from the value (`getFirst`, `getLast`, `getStep`),
/// and the loop variable is the counter. An `IntRange` has step 1 and increases, so its loop has no
/// step: a head test, and a test before the increment. Any other progression tests the sign of its
/// step at the head. Derived from kotlinc output (`val r = 0..n`, `(0 until n).reversed()`).
/// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/DefaultProgressionHandler.kt:DefaultProgressionHandler
#[allow(clippy::too_many_arguments)]
pub(super) fn value_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    progression: &Progression<'_, 'a>,
    range: bool,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    // A progression computed in a temporary (`reversed()` of an `until`, a `step`) marks its line again at that
    // computation when an inline call reset the last line, as `markLineNumber` does (probes sl, sl2 `f17`, `f23`;
    // not after `var t = 0`, probes sl4 `p5`, `p8`); a local is read in place.
    if matches!(
        progression.value,
        Some(ValueSource::Reversed(_) | ValueSource::Stepped(..) | ValueSource::SteppedBy(..))
    ) {
        code.line_mark_again(line);
    } else {
        code.line(line);
    }
    let scope = code.open_scope();
    // The element is `Int` (`IntProgression` and `IntRange`), `Long` (`LongRange`) or `Char` (`CharRange`); only a
    // range has the `J` and `C` forms, and an `IntProgression` with a step is `Int` alone (`progression_value`).
    let elem = progression.elem;
    // A stepped `Char` or `Long` progression is a `CharProgression` or a `LongProgression` (`'a' until 'e' step 2`).
    let (class, value_descriptor) = match (elem, range) {
        ("J", false) => (
            "kotlin/ranges/LongProgression",
            "Lkotlin/ranges/LongProgression;",
        ),
        ("C", false) => (
            "kotlin/ranges/CharProgression",
            "Lkotlin/ranges/CharProgression;",
        ),
        ("J", _) => ("kotlin/ranges/LongRange", "Lkotlin/ranges/LongRange;"),
        ("C", _) => ("kotlin/ranges/CharRange", "Lkotlin/ranges/CharRange;"),
        (_, true) => ("kotlin/ranges/IntRange", "Lkotlin/ranges/IntRange;"),
        _ => (
            "kotlin/ranges/IntProgression",
            "Lkotlin/ranges/IntProgression;",
        ),
    };
    // A local is read in place. `reversed()` of an `until` is stored in a temporary first, as kotlinc
    // does; its `until` is cast to `IntProgression` for `reversed`.
    let value = match progression.value {
        Some(ValueSource::Local(id)) => code.slot_of(id)?.0,
        Some(ValueSource::Widened(id)) => {
            let slot = code.temporary(value_descriptor);
            let local = code.slot_of(id)?.0;
            code.load("Lkotlin/ranges/IntProgression;", local);
            code.insn(Insn::Type(op::CHECKCAST, class.to_owned()));
            code.store(value_descriptor, slot);
            slot
        }
        Some(ValueSource::Reversed(until)) => {
            let slot = code.temporary(value_descriptor);
            // The `until` of the element and its progression: `IntRange` and `IntProgression`, or `LongRange` and
            // `LongProgression` (`RangesKt.reversed(LongProgression)`, probe v4).
            let (until_descriptor, progression_class) = if elem == "J" {
                ("Lkotlin/ranges/LongRange;", "kotlin/ranges/LongProgression")
            } else {
                ("Lkotlin/ranges/IntRange;", "kotlin/ranges/IntProgression")
            };
            if expression(code, facades, until)? != until_descriptor {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                        .to_owned(),
                );
            }
            code.insn(Insn::Type(op::CHECKCAST, progression_class.to_owned()));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/ranges/RangesKt".to_owned(),
                "reversed".to_owned(),
                format!("(L{progression_class};)L{progression_class};"),
                false,
            ));
            code.store(value_descriptor, slot);
            slot
        }
        // `0 until n step c`: `RangesKt.step(until as IntProgression, c)`, stored in a temporary (kotlinc's
        // `RangesKt.step`, derived from kotlinc output: `until; checkcast IntProgression; iconst_2; step; astore`).
        Some(ValueSource::SteppedBy(until, by)) => {
            let slot = code.temporary(value_descriptor);
            // The `until` of the element: `IntRange`, `CharRange` or `LongRange` (row 15r45a4c1).
            let until_descriptor = match elem {
                "J" => "Lkotlin/ranges/LongRange;",
                "C" => "Lkotlin/ranges/CharRange;",
                _ => "Lkotlin/ranges/IntRange;",
            };
            if expression(code, facades, until)? != until_descriptor {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                        .to_owned(),
                );
            }
            code.insn(Insn::Type(op::CHECKCAST, class.to_owned()));
            let step_descriptor = if elem == "J" { "J" } else { "I" };
            if expression(code, facades, by)? != step_descriptor {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                        .to_owned(),
                );
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/ranges/RangesKt".to_owned(),
                "step".to_owned(),
                format!("({value_descriptor}{step_descriptor}){value_descriptor}"),
                false,
            ));
            code.store(value_descriptor, slot);
            slot
        }
        Some(ValueSource::Stepped(until, by)) => {
            let slot = code.temporary(value_descriptor);
            let until_descriptor = match elem {
                "J" => "Lkotlin/ranges/LongRange;",
                "C" => "Lkotlin/ranges/CharRange;",
                _ => "Lkotlin/ranges/IntRange;",
            };
            if expression(code, facades, until)? != until_descriptor {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                        .to_owned(),
                );
            }
            code.insn(Insn::Type(op::CHECKCAST, class.to_owned()));
            // The step is an `int` for `Int` and `Char`, a `long` for `Long` (`RangesKt.step(LongProgression, J)`).
            push_elem(code, elem, by);
            let step_descriptor = if elem == "J" { "J" } else { "I" };
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/ranges/RangesKt".to_owned(),
                "step".to_owned(),
                format!("({value_descriptor}{step_descriptor}){value_descriptor}"),
                false,
            ));
            code.store(value_descriptor, slot);
            slot
        }
        Some(ValueSource::StepBy(_)) => {
            // Not reached from user input: `step_by_loop` takes a `StepBy` progression before this lowering runs.
            unreachable!("a `StepBy` progression is lowered by `step_by_loop`")
        }
        Some(ValueSource::StepBelowOne(_)) => {
            unreachable!("a `StepBelowOne` progression is lowered by `progression_loop`")
        }
        Some(ValueSource::Computed(source)) => {
            let slot = code.temporary(value_descriptor);
            if expression(code, facades, source)? != value_descriptor {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                        .to_owned(),
                );
            }
            code.store(value_descriptor, slot);
            slot
        }
        None => return Err("a for loop over this progression is not lowered yet".to_owned()),
    };
    // The counter is the first element, stored in the variable's slot.
    let read = |code: &mut Code<'a>, name: &str, descriptor: &str| {
        code.load(value_descriptor, value);
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class.to_owned(),
            name.to_owned(),
            format!("(){descriptor}"),
            false,
        ));
    };
    let counter = code.next_slot();
    read(code, "getFirst", elem);
    code.store(elem, counter);
    let after_init = code.here();
    name_inline_local(code, variable);
    code.declare(variable, elem, after_init, false);
    let last = code.temporary(elem);
    read(code, "getLast", elem);
    code.store(elem, last);
    let finish = code.new_label();
    let increment = code.new_label();
    let body_start = code.new_label();
    if range {
        // The head test, then the body, then the test before the increment (`if_icmpeq`).
        code.load(elem, counter);
        code.load(elem, last);
        compare_and_jump(code, elem, op::IF_ICMPGT, finish);
        code.mark(body_start);
        code.set_loop(loop_key, increment, finish);
        branch(code, facades, body)?;
        code.mark(increment);
        code.line_mark_again(line);
        code.load(elem, counter);
        code.load(elem, last);
        compare_and_jump(code, elem, op::IF_ICMPEQ, finish);
        step_counter(code, elem, counter, 1);
        code.insn(Insn::Jump(op::GOTO, body_start));
    } else {
        // The counter, the last element and the step are an `int` for `Int` and `Char`, a `long` for `Long`.
        let word = if elem == "J" { "J" } else { "I" };
        let step = code.temporary(word);
        read(code, "getStep", word);
        code.store(word, step);
        // `if (step > 0) { if (first <= last) body }`, then `if (step >= 0 || last > first) exit`. A `Long`
        // step is compared with `0L` (`lconst_0; lcmp`).
        let not_ascending = code.new_label();
        code.load(word, step);
        if word == "J" {
            code.op(op::LCONST_0);
            compare_and_jump(code, "J", op::IF_ICMPLE, not_ascending);
        } else {
            code.insn(Insn::Jump(op::IFLE, not_ascending));
        }
        code.load(word, counter);
        code.load(word, last);
        compare_and_jump(code, elem, op::IF_ICMPLE, body_start);
        code.mark(not_ascending);
        code.load(word, step);
        if word == "J" {
            code.op(op::LCONST_0);
            compare_and_jump(code, "J", op::IF_ICMPGE, finish);
        } else {
            code.insn(Insn::Jump(op::IFGE, finish));
        }
        code.load(word, last);
        code.load(word, counter);
        compare_and_jump(code, elem, op::IF_ICMPGT, finish);
        code.mark(body_start);
        code.set_loop(loop_key, increment, finish);
        branch(code, facades, body)?;
        code.mark(increment);
        code.line_mark_again(line);
        code.load(word, counter);
        code.load(word, last);
        compare_and_jump(code, elem, op::IF_ICMPEQ, finish);
        // The counter is stepped as its type: `i2c` for `Char`, `ladd` for `Long`.
        code.load(word, counter);
        code.load(word, step);
        code.op(if word == "J" { op::LADD } else { op::IADD });
        if elem == "C" {
            code.op(op::I2C);
        }
        code.store(word, counter);
        code.insn(Insn::Jump(op::GOTO, body_start));
    }
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// A last-inclusive progression with a constant last that cannot overflow, stepped by 1 (`Kind::Inclusive`, `..`
/// ascending) or by -1 (`Kind::Reversed`, descending): the counter starts at the first element (`size - 1` for
/// `indices`), a guard exits at the head when the first element is past the last, and the loop variable is copied
/// from the counter before the counter is stepped and the body runs. The tail tests the counter against the last
/// after the body and jumps back while it is in range. Derived from kotlinc output (`(0..n).reversed()`,
/// `s.indices.reversed()`, `n downTo 0 step 1`: `iconst_0; iload_1; if_icmpgt` as the guard, `iload_1; istore_2;
/// iinc 1, -1` before the body, `iconst_0; iload_1; if_icmple` as the tail; `0..4 step 1` and `n..4 step 1`: the
/// same with `iinc 1, 1` and `iload_1; iconst_4; if_icmple` as the tail).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/ProgressionLoopHeader.kt:ProgressionLoopHeader.buildLoop
#[allow(clippy::too_many_arguments)]
pub(super) fn counted_inclusive_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    progression: &Progression<'_, 'a>,
    last: i32,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    let ascending = matches!(progression.kind, Kind::Inclusive(_));
    // The element of the loop: `I`, or `C` and `J` for a reversed `Char` or `Long` progression (the counter is
    // stepped as that type: `i2c` for `Char`, `ldc2_w; ladd` for `Long`).
    let elem = progression.elem;
    // An empty constant reversed loop of `Int` (`(5..4).reversed()`, `(0..-3).reversed()`) or `Char`
    // (`('d'..'a').reversed()`): kotlinc writes no loop, only a `nop` on the loop's line, with a line entry at the
    // `nop` even after a statement of the same line (`print("x"); for (..) ..` on one line, probe `e1c`).
    // Derived from kotlinc output (probes c1, c2, c3: `nop` at the loop's line entry; probes `e1b`, `e1c`).
    if let Kind::Reversed(last) = progression.kind
        && matches!(elem, "I" | "C")
        && let Some(first) = progression
            .first
            .and_then(|first| elem_constant_in(first, facades, elem))
        && first < last
    {
        code.line_again(line);
        code.op(op::NOP);
        return Ok(());
    }
    // An empty constant ascending `Int` or `Char` loop (`5..4 step 1`, `'e'..'a' step 1`): the same, kotlinc writes only
    // a `nop` on the loop's line (probes e1, e2: `line 1: 9` with `nop` after a `print` on the line, `line 1: 0` with
    // `nop` alone). The `Char` form (row 15r45a6c1, probe a6/c7) folds its guard the same way; a `Long` one keeps it.
    // Derived from kotlinc output.
    if let Kind::Inclusive(last) = progression.kind
        && matches!(elem, "I" | "C")
        && let Some(first) = progression
            .first
            .and_then(|first| elem_constant_in(first, facades, elem))
        && first > last
    {
        code.line_again(line);
        code.op(op::NOP);
        return Ok(());
    }
    // A reversed loop marks its line again at the counter's first store, when an inline call (`print`) reset
    // the last line, as kotlinc's `markLineNumber` does (`print("x"); for (x in (0..3).reversed()) ..`, probes i1,
    // i2). Not after a plain statement (`var t = 0; for ..`, probe sl4), and an ascending one does not (probe i5).
    // Derived from kotlinc output.
    // A step of 1 (`Kind::Inclusive`, the nested header of `StepHandler`) marks its line the same way (probe st1).
    if matches!(
        progression.kind,
        Kind::Reversed(_) | Kind::ReversedStep(_) | Kind::Inclusive(_)
    ) {
        code.line_mark_again(line);
    } else {
        code.line(line);
    }
    let scope = code.open_scope();
    // A non-stable bound of a reversed `step` is stored in a temporary before the counter (probe r2:
    // `n * 2` is `imul; istore_1`, then the counter `getProgressionLastElement(0, t, 2)` in `istore_2`).
    let early = match progression.first {
        Some(bound)
            if matches!(progression.kind, Kind::ReversedStep(_))
                && !stable_last_bound(facades, bound, elem) =>
        {
            let slot = code.temporary(elem);
            if expression(code, facades, bound)? != elem {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                        .to_owned(),
                );
            }
            code.store(elem, slot);
            Some(slot)
        }
        _ => None,
    };
    // The counter is a temporary (no table entry): the first element, `size - 1` for `indices`.
    let counter = code.temporary(elem);
    match progression.first {
        // `(a..b step c).reversed()` with a constant `a`: the counter is `getProgressionLastElement(a, b, c)`, a call
        // before the loop (kotlinc's `StepHandler`, probe r1: `iconst_0; iload_0; iconst_2; invokestatic; istore`).
        Some(bound) if matches!(progression.kind, Kind::ReversedStep(_)) => {
            let Kind::ReversedStep(step) = progression.kind else {
                // Not reached from user input: the match guard above already matched this shape.
                unreachable!("matched above")
            };
            push_elem(code, elem, last);
            if let Some(slot) = early {
                code.load(elem, slot);
            } else if expression(code, facades, bound)? != elem {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                        .to_owned(),
                );
            }
            push_elem(code, elem, step);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/internal/ProgressionUtilKt".to_owned(),
                "getProgressionLastElement".to_owned(),
                if elem == "J" { "(JJJ)J" } else { "(III)I" }.to_owned(),
                false,
            ));
            // A `Char` result is narrowed with `i2c` (probe k6: `getProgressionLastElement(97, 101, 2); i2c; istore_0`).
            if elem == "C" {
                code.op(op::I2C);
            }
        }
        Some(first) => {
            if expression(code, facades, first)? != elem {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c1)"
                        .to_owned(),
                );
            }
        }
        None => {
            let Bound::Size { receiver, sized } = &progression.last else {
                return Err(
                    "a for loop over this reversed progression is not lowered yet (row 15r45a1a)"
                        .to_owned(),
                );
            };
            push_size(code, facades, receiver, *sized)?;
            code.push_int(-1);
            code.op(op::IADD);
        }
    }
    code.store(elem, counter);
    let finish = code.new_label();
    let increment = code.new_label();
    let body_start = code.new_label();
    // The guard of the `if`-guarded do-while: ascending exits when `counter > last`, descending when `last > counter`.
    // A constant first and last fold it away when the loop is not empty (`(0..5).reversed()`, `0..4 step 1`: no
    // guard); an empty constant loop is not measured (rows 15r45a1b, 15r45a6b).
    // Derived from kotlinc output (`reversedBothConstant`, `g` in probe `p2` for `n..4 step 1`).
    // A `ReversedStep` counter is a call's result, so its guard is never folded (`(0..5 step 2).reversed()`, probe q4).
    let first_constant = progression
        .first
        .filter(|_| !matches!(progression.kind, Kind::ReversedStep(_)))
        .and_then(|first| elem_constant_in(first, facades, elem));
    // A `Long` loop keeps its guard even when both ends are constant: `(0L..5L).reversed()` is `lconst_0; lload_0;
    // lcmp; ifgt` before the body (derived from kotlinc output, fixture probe `b2`). An empty one is not measured.
    // An empty `Long` reversed constant loop (`(5L..4L).reversed()`) keeps its guard too, as a loop with a
    // non-constant first (`ldc2_w 4l; lstore; ldc2_w 5l; lload; lcmp; ifgt` before the body, derived from kotlinc
    // output, probe `e1b`).
    let first_constant = match (elem, first_constant) {
        ("J", Some(_)) => None,
        (_, constant) => constant,
    };
    match first_constant {
        Some(first) if (ascending && first <= last) || (!ascending && first >= last) => {}
        Some(_) if ascending => {
            return Err(
                "a for loop over an empty constant progression with a step of 1 is not lowered yet (row 15r45a6c1)"
                    .to_owned(),
            );
        }
        Some(_) => {
            return Err(
                "a for loop over an empty reversed Char or Long constant progression is not lowered yet (row 15r45a1b1)"
                    .to_owned(),
            );
        }
        None if ascending => {
            code.load(elem, counter);
            push_elem(code, elem, last);
            compare_and_jump(code, elem, op::IF_ICMPGT, finish);
        }
        None => {
            push_elem(code, elem, last);
            code.load(elem, counter);
            compare_and_jump(code, elem, op::IF_ICMPGT, finish);
        }
    }
    code.mark(body_start);
    // `variable = counter; counter += 1` (ascending) or `-= 1`, then the body.
    let slot = code.next_slot();
    code.load(elem, counter);
    code.store(elem, slot);
    let start = code.here();
    name_inline_local(code, variable);
    code.declare(variable, elem, start, false);
    let by = match progression.kind {
        Kind::ReversedStep(step) => -step,
        _ if ascending => 1,
        _ => -1,
    };
    step_counter(code, elem, counter, by);
    code.set_loop(loop_key, increment, finish);
    branch(code, facades, body)?;
    code.mark(increment);
    code.line_mark_again(line);
    // The tail test after the step: `if (counter <= last) goto body_start` (ascending), `if (last <= counter)` (descending).
    if ascending {
        code.load(elem, counter);
        push_elem(code, elem, last);
    } else {
        push_elem(code, elem, last);
        code.load(elem, counter);
    }
    compare_and_jump(code, elem, op::IF_ICMPLE, body_start);
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// `(a..MIN).reversed()` on `Int` (`Kind::Reversed(Int.MIN_VALUE)`): `canOverflow` is true, so the loop is the
/// loop-variable form: the counter is the loop variable (no copy), the guard `MIN > counter` is at the head unless
/// the first element is a constant (no guard), and the tail is `counter == MIN` before the step of -1. Derived from
/// kotlinc output (probes p3 `(MIN..n).reversed()`, q3 `(MIN..5).reversed()`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/ProgressionLoopHeader.kt:ProgressionLoopHeader.buildLoop
#[allow(clippy::too_many_arguments)]
pub(super) fn reversed_min_loop<'a>(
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
            "a for loop over this reversed progression is not lowered yet (row 15r45a1a)"
                .to_owned(),
        );
    };
    code.line(line);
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
        code.push_int(i32::MIN);
        code.load("I", counter);
        compare_and_jump(code, "I", op::IF_ICMPGT, finish);
    }
    let body_start = code.here();
    code.set_loop(loop_key, increment, finish);
    branch(code, facades, body)?;
    code.mark(increment);
    code.line_mark_again(line);
    code.load("I", counter);
    code.push_int(i32::MIN);
    compare_and_jump(code, "I", op::IF_ICMPEQ, finish);
    step_counter(code, "I", counter, -1);
    code.insn(Insn::Jump(op::GOTO, body_start));
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}
