use super::*;

/// The value of `Double.equals(Double)` on two `Double` constants: `Double.equals` compares the bits, with every
/// `NaN` equal to every other, so `-0.0` and `0.0` differ. Derived from kotlinc output (fixture `dbleq15u38k`).
pub(super) fn double_equals_fold(
    receiver: &Expr<'_>,
    other: &Expr<'_>,
    facades: &Module<'_>,
) -> Option<bool> {
    if descriptor(&receiver.ty()).ok()? != "D" || descriptor(&other.ty()).ok()? != "D" {
        return None;
    }
    let ConstantNumber::Floating(a) = constant_number(receiver, facades)? else {
        return None;
    };
    let ConstantNumber::Floating(b) = constant_number(other, facades)? else {
        return None;
    };
    Some((a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits())
}

/// The value of a comparison (`==`, `!=`, `<`, ...) of two numeric constants, which kotlinc folds to a
/// `Boolean`. A `NaN` operand is unordered: every comparison of it is false, but `!=`.
// Kotlin: compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/transformer/IrConstTransformer.kt:runConstOptimizations
// (derived from kotlinc 2.4.21 output: `Double.NaN == Double.NaN` is `iconst_0`, `1.5 < 2.0` is `iconst_1`).
/// The value of `x != null` or `x == null` on a local of a non-null primitive type (`x` smart cast from
/// `Int?` after `x!!`): the local holds a value, so the test is a constant (`true` for `!=`). Only a local
/// read is folded, as it has no side effect. Derived from kotlinc output (`if (n != null)` on a smart-cast
/// `Int?` local has no test).
pub(super) fn primitive_null_test(expr: &Expr<'_>) -> Option<bool> {
    use kt_front::fir::EqualityOperator as Eq;
    let Expr::Equality {
        operator: operator @ (Eq::Equals | Eq::NotEquals),
        left,
        right,
        ..
    } = expr
    else {
        return None;
    };
    let operand = match (is_null_constant(left), is_null_constant(right)) {
        (false, true) => left,
        (true, false) => right,
        _ => return None,
    };
    let Expr::GetLocal { .. } = unwrap_smart_cast(operand) else {
        return None;
    };
    let primitive = matches!(
        descriptor(&operand.ty()).ok()?.as_str(),
        "I" | "J" | "D" | "F" | "Z" | "C" | "B" | "S"
    ) && !matches!(operand.ty(), Type::Flexible(..));
    primitive.then_some(matches!(operator, Eq::NotEquals))
}

/// The values of two constant `String` operands of a comparison (`"abc" < "abd"`, `"a" == "a"`), or `None`
/// when an operand is not a constant `String`.
pub(super) fn constant_strings(
    left: &Expr<'_>,
    right: &Expr<'_>,
    facades: &Module<'_>,
) -> Option<(String, String)> {
    let lookup = |symbol: &kt_front::symbols::PropertySymbol<'_>| {
        let (owner, name) = const_key(symbol, &|file| facades[file].clone())?;
        facades.const_value(&owner, &name)
    };
    let text = |expr: &Expr<'_>| constant_string_text(expr, &lookup);
    Some((text(left)?, text(right)?))
}

/// The text of `toString()` of a primitive constant receiver (`Boolean`, `Char`, `Byte`, `Short`, `Int`, `Long`,
/// `Float`, `Double`), which kotlinc folds to the string conversion of the value: `('a' + 2).toString()` is `"c"`,
/// `5.toString()` is `"5"`. Derived from kotlinc output (probe `x2`) and the `@IntrinsicConstEvaluation` `toString` of each
/// primitive class at 9180ce6a (`analysis/stubs/testData/builtins/stubs/kotlin.kotlin_builtins.decompiled.text.kt`).
pub(super) fn primitive_to_string_text(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<String> {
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
    let primitive = matches!(
        class.internal_name().as_str(),
        "kotlin/Boolean"
            | "kotlin/Char"
            | "kotlin/Byte"
            | "kotlin/Short"
            | "kotlin/Int"
            | "kotlin/Long"
            | "kotlin/Float"
            | "kotlin/Double"
    );
    if !primitive || function.name != "toString" || !args.is_empty() {
        return None;
    }
    primitive_text(receiver, lookup)
}

/// The string conversion of a constant of a primitive type: a literal, a `Char` operator, or a folded numeric expression.
pub(super) fn primitive_text(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<String> {
    let ty = descriptor(&expr.ty()).ok()?;
    if let Expr::Const { value, .. } = expr {
        return literal_text(value);
    }
    match ty.as_str() {
        "C" => constant_value_text(&Constant::Int(folded_char_operator(expr, lookup)?), "C"),
        // A `Boolean` comparison (`(3 > 2).toString()`) is not folded yet: `open` row 15u35x2.
        "Z" => None,
        number => constant_value_text(&folded_number(expr, lookup)?, number),
    }
}

/// The text of a constant `String` expression: a literal, a template or `const val` (`const_property_value_in`), or
/// a `String` member that kotlinc folds (`toString()` and `plus(x)` of constants, see `folded_string_member`).
// Kotlin: analysis/stubs/testData/builtins/stubs/kotlin.kotlin_builtins.decompiled.text.kt (`String.plus`, `toString`,
// `get`, `equals`, `length` are `@IntrinsicConstEvaluation` at 9180ce6a); evaluated by
// compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/checker/EvaluationMode.kt:OnlyIntrinsicConst.
pub(crate) fn constant_string_text(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<String> {
    if let Some(text) = primitive_to_string_text(expr, lookup) {
        return Some(text);
    }
    // The `name` of an enum entry is the entry's name (`Level.MEDIUM.name`, as the backend loads it).
    if let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch: Some(receiver),
        ..
    } = expr
        && symbol.name == "name"
        && matches!(symbol.origin, Origin::Builtin)
        && let Expr::EnumEntry { name, .. } = &**receiver
    {
        return Some(name.clone());
    }
    if let Expr::Call {
        function,
        dispatch: Some(receiver),
        extension: None,
        args,
        safe: false,
        ..
    } = expr
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/String")
    {
        let text = constant_string_text(receiver, lookup)?;
        return match (function.name.as_str(), args.as_slice()) {
            ("toString", []) => Some(text),
            ("plus", [Argument::Value(argument)]) => {
                let ty = descriptor(&argument.ty()).ok()?;
                // A `String` operand may itself fold (`"k" + 'a'.toString()`).
                if ty == "Ljava/lang/String;" {
                    return Some(format!("{text}{}", constant_string_text(argument, lookup)?));
                }
                let value = const_property_value_in(argument, lookup)?;
                Some(format!("{text}{}", constant_value_text(&value, &ty)?))
            }
            _ => None,
        };
    }
    match const_property_value_in(expr, lookup)? {
        Constant::String(text) => Some(text),
        _ => None,
    }
}

/// A `String` member of a constant `String` receiver that kotlinc folds: `get(i)` (a `Char`, in bounds only),
/// `equals(x)` (a constant `String` or `null`), `length` (an `Int`), and `toString()` and `plus(x)` (a `String`).
/// `None` when the call is not one of these, or an operand is not constant (`"ab".equals("ab", ignoreCase = true)`
/// stays a call).
// Kotlin: analysis/stubs/testData/builtins/stubs/kotlin.kotlin_builtins.decompiled.text.kt (`get`, `equals`, `length`
// are `@IntrinsicConstEvaluation`). Derived from kotlinc output (probe `p1`: `"ab"[1]` is `bipush 98`, `"abc".equals("abd")`
// is `iconst_0`, `"ab".equals(null)` is `iconst_0`, `"x".plus("y").length` is `iconst_2`, `"x".plus(1).toString()` is `ldc "x1"`).
pub(super) fn folded_string_member(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<Constant> {
    match expr {
        // `toString()` of a primitive constant (`('a' + 2).toString()`, `5.toString()`) is folded to its text.
        Expr::Call { .. } if primitive_to_string_text(expr, lookup).is_some() => {
            primitive_to_string_text(expr, lookup).map(Constant::String)
        }
        Expr::Call {
            function,
            dispatch: Some(receiver),
            extension: None,
            args,
            safe: false,
            ..
        } if matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/String") => {
            match (function.name.as_str(), args.as_slice()) {
                ("get", [Argument::Value(index)]) => {
                    let text = constant_string_text(receiver, lookup)?;
                    let index = constant_int_with(index, lookup)?;
                    let unit = *text
                        .encode_utf16()
                        .collect::<Vec<u16>>()
                        .get(usize::try_from(index).ok()?)?;
                    Some(Constant::Int(i32::from(unit)))
                }
                ("equals", [Argument::Value(other)]) => {
                    let text = constant_string_text(receiver, lookup)?;
                    if let Expr::Const {
                        value: kt_front::fir::Constant::Null,
                        ..
                    } = other
                    {
                        return Some(Constant::Int(0));
                    }
                    let other = constant_string_text(other, lookup)?;
                    Some(Constant::Int(i32::from(text == other)))
                }
                ("toString" | "plus", _) => {
                    constant_string_text(expr, lookup).map(Constant::String)
                }
                _ => None,
            }
        }
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            dispatch: Some(receiver),
            extension: None,
            ..
        } if symbol.name == "length"
            && matches!(&symbol.owner, Owner::Class(class) if class.internal_name() == "kotlin/String") =>
        {
            let text = constant_string_text(receiver, lookup)?;
            Some(Constant::Int(text.encode_utf16().count() as i32))
        }
        // `"abc"[1].code` is the `Int` of a folded `Char` (the `code` of a `Char` operand, as `'a'.code`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            dispatch: None,
            ..
        } if symbol.name == "code"
            && matches!(symbol.origin, Origin::Builtin | Origin::Kotlin)
            && descriptor(&receiver.ty()).ok()?.as_str() == "C" =>
        {
            match folded_string_member(receiver, lookup)? {
                Constant::Int(n) => Some(Constant::Int(n)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// `x is String` and `x !is String` on a constant `String` `x`: kotlinc folds the test to its result, for a `String`
/// target only (`"s" is String?` too). `"s" is Any`, `is CharSequence` and `is Comparable<*>` are not folded and stay
/// `instanceof`. Derived from kotlinc output (probe `p1`: `"s" is String` `iconst_1`, `!is String` `iconst_0`,
/// `"s" is CharSequence` `instanceof`). The interpreter's `INSTANCEOF` is `isSubtypeOf`
/// (compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/IrInterpreter.kt); why the supertypes of a
/// `String` constant fail there is not traced.
pub(super) fn constant_instance(expr: &Expr<'_>, facades: &Module<'_>) -> Option<bool> {
    let Expr::TypeOp {
        operator,
        operand,
        target,
        ..
    } = expr
    else {
        return None;
    };
    let negated = match operator {
        kt_front::fir::TypeOperator::Is => false,
        kt_front::fir::TypeOperator::NotIs => true,
        _ => return None,
    };
    if let Expr::Const { value, ty, .. } = operand.as_ref()
        && !matches!(
            value,
            kt_front::fir::Constant::String(_) | kt_front::fir::Constant::Null
        )
    {
        return primitive_literal_instance(value, ty, target, negated);
    }
    if bound_class(target).ok()? != "java/lang/String" {
        return None;
    }
    let lookup = |symbol: &kt_front::symbols::PropertySymbol<'_>| {
        let (owner, name) = const_key(symbol, &|file| facades[file].clone())?;
        facades.const_value(&owner, &name)
    };
    constant_string_text(operand, &lookup)?;
    Some(!negated)
}

/// A type check whose operand is a primitive literal (`1 is Number`).
pub(super) fn is_primitive_literal_check(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::TypeOp { operand, .. }
        if matches!(operand.as_ref(), Expr::Const { value, .. }
            if !matches!(value, kt_front::fir::Constant::String(_) | kt_front::fir::Constant::Null)))
}

/// `1 is Number`, `1 is Any`, `1L is Comparable<*>`, `'c' is Int?`: kotlinc folds the type check of a primitive
/// literal to `true` when the target is the literal's own class, `Any` or `Comparable`, or `Number` for a number
/// (`iconst_1`). `1 is java.io.Serializable` is not folded (`Integer.valueOf; instanceof`), and a `!is` on a literal
/// keeps its own shape, so both return `None` and are refused. Derived from kotlinc output (probe `a7d1`:
/// `1 is Number`, `1 is Any`, `1 is Int`, `1 is Comparable<Int>`, `1 is Number?`, `1L is Number` fold).
pub(super) fn primitive_literal_instance(
    value: &kt_front::fir::Constant,
    ty: &Type,
    target: &Type,
    negated: bool,
) -> Option<bool> {
    use kt_front::fir::Constant;
    if negated || matches!(value, Constant::String(_) | Constant::Null) {
        return None;
    }
    let descriptor = descriptor(ty).ok()?;
    if descriptor.len() != 1 {
        return None;
    }
    let target_class = bound_class(target).ok()?;
    let numeric = !matches!(descriptor.as_str(), "Z" | "C");
    let folds = target_class == class_constant_name(&descriptor)
        || target_class == "java/lang/Object"
        || target_class == "java/lang/Comparable"
        || (numeric && target_class == "java/lang/Number");
    folds.then_some(true)
}

pub(super) fn constant_comparison(expr: &Expr<'_>, facades: &Module<'_>) -> Option<bool> {
    use kt_front::fir::{ComparisonOperator as Cmp, EqualityOperator as Eq};
    use std::cmp::Ordering;
    let (left, right) = match expr {
        Expr::Equality {
            operator: Eq::Equals | Eq::NotEquals,
            left,
            right,
            ..
        }
        | Expr::Comparison { left, right, .. } => (left, right),
        _ => return None,
    };
    // Two `String` constants: `==` is the JVM's `equals`, and `<` and the others are `compareTo`, whose
    // sign is the ordering (Java's `String.compareTo` is zero exactly when the strings are equal).
    let ordering = match constant_strings(left, right, facades) {
        Some((a, b)) => Some(java_string_compare(&a, &b).cmp(&0)),
        None => match (
            constant_number(left, facades)?,
            constant_number(right, facades)?,
        ) {
            (ConstantNumber::Integral(a), ConstantNumber::Integral(b)) => Some(a.cmp(&b)),
            (ConstantNumber::Floating(a), ConstantNumber::Floating(b)) => a.partial_cmp(&b),
            (ConstantNumber::Integral(a), ConstantNumber::Floating(b)) => {
                (a as f64).partial_cmp(&b)
            }
            (ConstantNumber::Floating(a), ConstantNumber::Integral(b)) => {
                a.partial_cmp(&(b as f64))
            }
        },
    };
    Some(match expr {
        Expr::Equality {
            operator: Eq::Equals,
            ..
        } => ordering == Some(Ordering::Equal),
        Expr::Equality { .. } => ordering != Some(Ordering::Equal),
        Expr::Comparison { operator, .. } => match operator {
            Cmp::Less => ordering == Some(Ordering::Less),
            Cmp::Greater => ordering == Some(Ordering::Greater),
            Cmp::LessOrEqual => matches!(ordering, Some(Ordering::Less | Ordering::Equal)),
            Cmp::GreaterOrEqual => matches!(ordering, Some(Ordering::Greater | Ordering::Equal)),
        },
        _ => return None,
    })
}

pub(super) fn compare_kind(left: &str, right: &str) -> Option<&'static str> {
    match (left, right) {
        ("C", "C") => Some("I"),
        ("Z", "Z") => Some("Z"),
        _ => promoted_kind(left, right),
    }
}

pub(super) fn long_operator(name: &str) -> Option<i32> {
    Some(match name {
        "plus" => op::LADD,
        "minus" => op::LSUB,
        "times" => op::LMUL,
        "div" => op::LDIV,
        "rem" => op::LREM,
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:binaryOp
        "shl" => op::LSHL,
        "shr" => op::LSHR,
        "ushr" => op::LUSHR,
        "and" => op::LAND,
        "or" => op::LOR,
        "xor" => op::LXOR,
        _ => return None,
    })
}

/// A value of a type parameter, erased to `Object` (a property `Stat<Long>.value`, a generic member's result), read as
/// the primitive `wanted` of its type (`J`): cast to `Number` and read with `longValue`, as kotlinc does. `None` when
/// the value is not such a read.
// Derived from kotlinc output, probe `b` of row 15u36t: `getValue; checkcast Number; longValue; lconst_1; ladd`.
pub(super) fn erased_primitive_read<'a>(
    code: &mut Code<'a>,
    expr: &Expr<'a>,
    pushed: &str,
    wanted: &str,
) -> Result<Option<String>, String> {
    if pushed != OBJECT_DESCRIPTOR || wanted != "J" {
        return Ok(None);
    }
    // An `Int` of a type parameter is read the same way as an argument (`a.value + b.value` with `b: Box<Int>` is
    // `Number.longValue`, derived from kotlinc output, probe `e` of row 15u36t).
    if !descriptor(&expr.ty()).is_ok_and(|d| matches!(d.as_str(), "I" | "J")) {
        return Ok(None);
    }
    let erased = match expr {
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            ..
        } => matches!(symbol.ty, Type::Param { .. }),
        Expr::Call { function, .. } => matches!(function.return_type, Type::Param { .. }),
        _ => false,
    };
    if !erased {
        return Ok(None);
    }
    code.insn(Insn::Type(op::CHECKCAST, "java/lang/Number".to_owned()));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/Number".to_owned(),
        "longValue".to_owned(),
        "()J".to_owned(),
        false,
    ));
    Ok(Some(wanted.to_owned()))
}

/// A value of a type parameter, erased to `Object`, read as the primitive `kind` of its type (`I`, `J`, `F` or `D`):
/// `checkcast Number` and the `xValue()` of that kind, as kotlinc reads it before a conversion. Returns `pushed`
/// unchanged when the value is not such a read.
// Derived from kotlinc output (probes `n1`, `m2` of the `b23` sweep: `getValue; checkcast Number; intValue; i2d`;
// `d1`..`d3`: `doubleValue`, `longValue`, `floatValue`).
pub(crate) fn erased_number_read<'a>(
    code: &mut Code<'a>,
    expr: &Expr<'a>,
    pushed: &str,
    kind: &str,
) -> String {
    let (method, descriptor) = match kind {
        "I" => ("intValue", "()I"),
        "J" => ("longValue", "()J"),
        "F" => ("floatValue", "()F"),
        "D" => ("doubleValue", "()D"),
        _ => return pushed.to_owned(),
    };
    // The erasure is `Object` or the parameter's bound (`Comparable` of `T : Comparable<T>`, row 15u37l2m).
    if !pushed.starts_with('L') || (!is_erased_property(expr) && !is_erased_call(expr)) {
        return pushed.to_owned();
    }
    code.insn(Insn::Type(op::CHECKCAST, "java/lang/Number".to_owned()));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/Number".to_owned(),
        method.to_owned(),
        descriptor.to_owned(),
        false,
    ));
    kind.to_owned()
}

/// `erased_number_read` of an argument or a result. A `removeAt` of a Java list, directly or through a
/// source subclass (`class I : ArrayList<Int>()`), is a platform value: kotlinc checks it under the call's
/// text before the cast (`dup; ldc "removeAt(...)"; checkNotNullExpressionValue; checkcast Number;
/// intValue`). Derived from kotlinc output, sweep `s15u42a6b` and probes `pRemoveAt` and `q` (row 15u42a6b6).
pub(crate) fn erased_number_read_checked<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
    pushed: &str,
    kind: &str,
    check: bool,
) -> String {
    // A Java getter read as a synthetic property (`l.first`) is checked under the getter's text
    // (`getFirst(...)`), as the call `l.getFirst()` is (derived from kotlinc output, probe `r`).
    // The getter's result is checked whatever its type (`Int` after the substitution for `LinkedHashSet`).
    let accessor = match expr {
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::JavaAccessor { getter, .. },
            ..
        } if is_java_accessor_erased(expr) => Some(format!("{}(...)", getter.name)),
        _ => None,
    };
    let text = if is_java_list_remove_at(facades, expr) {
        Some("removeAt(...)".to_owned())
    } else {
        accessor.clone()
    };
    // A platform `Int!` value (`Flexible`) is checked even though its upper bound is nullable.
    if check
        && pushed == OBJECT_DESCRIPTOR
        && (accessor.is_some()
            || matches!(expr.ty(), Type::Flexible(..))
            || !is_nullable(&expr.ty()))
        && let Some(text) = text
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
    erased_number_read(code, expr, pushed, kind)
}

/// `platform_text` with the source subclasses of a Java list in view: `removeAt` of `class S : ArrayList<String>()`
/// is checked under its text too (row 15u42a6b6).
pub(crate) fn platform_text_in(facades: &Module<'_>, value: &Expr<'_>) -> Option<String> {
    if !is_nullable(&value.ty()) && is_java_list_remove_at(facades, value) {
        return Some("removeAt(...)".to_owned());
    }
    platform_text(value)
}

/// Whether `expr` is a built-in `getOrDefault` of a source class that extends the stdlib `AbstractMap`
/// (`class M : AbstractMap<String, Int>()`): kotlinc takes the built-in `Map.getOrDefault` there, whose
/// result is non-null `V`, so no check is written. A source class extending a Java map is not this case.
// Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/scopes/jvm/FirJvmDelegatedMembersFilter.kt:shouldNotGenerateDelegatedMember
// Derived from kotlinc output (probe `mapdef15u42a6b2baaa`, sweep `s15u42a6b2baaa`); the Kotlin source was not consulted.
/// The `TypeIntrinsics` cast method of a mutable collection type and its erased `java/util` type, for a
/// cast `x as MutableMap<..>`. Derived from kotlinc output (probe `target/probe-15u42a6b3baabaaa/cast`).
pub(super) fn mutable_cast_method(internal: &str) -> Option<(&'static str, &'static str)> {
    match internal {
        "kotlin/collections/MutableList" => Some(("asMutableList", "java/util/List")),
        "kotlin/collections/MutableSet" => Some(("asMutableSet", "java/util/Set")),
        "kotlin/collections/MutableMap" => Some(("asMutableMap", "java/util/Map")),
        "kotlin/collections/MutableCollection" => {
            Some(("asMutableCollection", "java/util/Collection"))
        }
        _ => None,
    }
}

pub(super) fn is_stdlib_abstract_map_call(facades: &Module<'_>, expr: &Expr<'_>) -> bool {
    let Expr::Call {
        function,
        dispatch: Some(receiver),
        ..
    } = expr
    else {
        return false;
    };
    if !(matches!(function.origin, Origin::Builtin) && function.name == "getOrDefault") {
        return false;
    }
    receiver_class(receiver).is_some_and(|class| {
        !class.internal_name().starts_with("kotlin/")
            && (source_has_supertype(facades, &class, "kotlin/collections/AbstractMap")
                || source_has_supertype(facades, &class, "kotlin/collections/AbstractMutableMap"))
    })
}

/// Whether `expr` is `removeAt` of a Java `ArrayList`, a receiver of that class or of a source class that
/// extends it (the fake override of `removeAt` keeps the Java origin, as kotlinc's `remove(int)` does).
// Derived from kotlinc output (sweep `s15u42a6b`, probes `pRemoveAt`, `q`); the Kotlin source was not consulted.
pub(super) fn is_java_list_remove_at(facades: &Module<'_>, expr: &Expr<'_>) -> bool {
    let Expr::Call {
        function,
        dispatch: Some(receiver),
        ..
    } = expr
    else {
        return false;
    };
    if !(matches!(function.origin, Origin::Builtin) && function.name == "removeAt") {
        return false;
    }
    let Some(class) = receiver_class(receiver) else {
        return false;
    };
    let name = class.internal_name();
    name == "java/util/ArrayList"
        || (!name.starts_with("kotlin/")
            && source_has_supertype(facades, &class, "java/util/ArrayList"))
}

/// A `Long` operator on primitive longs: the right side is a `Long`, or an `Int` that is widened.
pub(super) fn long_operation<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    args: &[Argument<'a>],
    opcode: i32,
    line: u32,
) -> Result<String, String> {
    let [Argument::Value(argument)] = args else {
        return Err("a Long operator takes one argument".to_owned());
    };
    // A platform `Long!` receiver is read with `longValue`, with no check (kotlinc: `invokestatic; longValue`).
    let pushed = platform_receiver(code, facades, receiver, "J")?;
    let pushed = match erased_primitive_read(code, receiver, &pushed, "J")? {
        Some(read) => read,
        None => pushed,
    };
    if unbox_platform_operand(code, pushed, receiver, "J", false)? != "J" {
        return Err("a Long operator over a boxed Long is not lowered yet".to_owned());
    }
    // The operator's line is written again before the right operand when the left operand expanded inline, as
    // `int_operation` does: `run { x * 2L } + 1L` has `line 1` at `lconst_1` (derived from kotlinc output, probe
    // `h` of row 15u3c1c). Written before the literal path below, which pushes no line of its own.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
    if line != 0 && expands_inline(receiver) {
        let mapped = code.map_line(line);
        code.line_mark(mapped);
    }
    // A shift distance stays an `int`.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/BinaryOp.kt:toCallable
    let shift = matches!(opcode, op::LSHL | op::LSHR | op::LUSHR);
    // An integer literal argument of `Long.plus`, `minus`, `times`, `div` and `rem` is an `Int` (the
    // overload `plus(Int)`), pushed as an int and widened: `iconst_5; i2l; ladd`, `bipush 6; i2l`, `ldc 40000;
    // i2l`. Only 0 and 1 are long constants (`lconst_0`, `lconst_1`). `and`, `or` and `xor` take a `Long`, so
    // their literal is a long constant (`ldc2_w 3l`). Derived from kotlinc output (probes grid15r44a1c: `x + 2`,
    // `x - -2`, `x * 100000`, `x / 2`, `x % 2`; literals 0, 1, -1, 5, 6, 127, 128, 40000; no upstream rule read).
    // A shift distance literal stays an `int` (below).
    let widened_int = matches!(opcode, op::LADD | op::LSUB | op::LMUL | op::LDIV | op::LREM);
    if !shift
        && let Expr::Const {
            value: kt_front::fir::Constant::Int(number),
            ..
        } = argument
    {
        if widened_int && !matches!(number, 0 | 1) {
            constant(code, &kt_front::fir::Constant::Int(*number))?;
            code.op(op::I2L);
        } else {
            constant(code, &kt_front::fir::Constant::Long(i64::from(*number)))?;
        }
        code.op(opcode);
        return Ok("J".to_owned());
    }
    let left_pushed = std::mem::replace(&mut code.left_pushed, true);
    // The left operand is on the stack under the argument, as an `Int` operator's is (`int_operation`): an inline
    // call in the argument spills it (`minOf { it.toLong() }`, derived from kotlinc output, fixture `spillop15u41a5`).
    code.operands.push("J".to_owned());
    let argument_pushed = expression(code, facades, argument);
    code.operands.pop();
    code.left_pushed = left_pushed;
    let argument_pushed = argument_pushed?;
    // A shift distance is an `int` and is not read as a `Long` (the helper would emit `longValue`).
    let argument_pushed = if shift {
        argument_pushed
    } else {
        // A `Map.Entry` value given as the argument of a `Long` operator is checked under its getter before the
        // read (`1L + it.value`, derived from kotlinc output, probe `p2` `j`); the receiver of one is not (`p1` `d`).
        if argument_pushed == OBJECT_DESCRIPTOR {
            entry_value_check(code, argument);
        }
        match erased_primitive_read(code, argument, &argument_pushed, "J")? {
            Some(read) => read,
            None => argument_pushed,
        }
    };
    match argument_pushed.as_str() {
        "J" => {}
        "I" if shift => {}
        "I" => code.op(op::I2L),
        _ => {
            return Err(
                "a Long operator with a argument of another type is not lowered yet".to_owned(),
            );
        }
    }
    // The operator's line is written again after an argument that expanded inline (`a - xs.minOf { it.toLong() }`:
    // kotlinc's `lsub` has `line 3`), as `int_operation` does (derived from kotlinc output, fixture `spillop15u41a5`).
    if line != 0 && expands_inline(argument) {
        let mapped = code.map_line(line);
        code.line_mark(mapped);
    }
    code.op(opcode);
    Ok("J".to_owned())
}

/// A property whose declared type is a type parameter, so that its value is erased to `Object`.
/// A call whose result is a type parameter, read as its erased `Object` (`arr.get()` of `Box<IntArray>`).
pub(crate) fn is_erased_call(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, .. } if matches!(function.return_type, Type::Param { .. }))
}

pub(crate) fn is_erased_property(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        ..
    } if matches!(symbol.ty, Type::Param { .. }))
        || is_java_accessor_erased(expr)
}

/// A Java getter read as a synthetic property (`l.first` of `LinkedList<Int>`, `getFirst()` returning `E`)
/// whose JVM getter returns `Object`: it is erased the same way as the call `l.getFirst()`.
pub(super) fn is_java_accessor_erased(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::JavaAccessor { getter, .. },
        ..
    } if getter.jvm_descriptor.as_deref().is_some_and(|d| d.ends_with(")Ljava/lang/Object;")))
}

/// The array of a receiver read from an erased type parameter (`arr.value[0]` of `Box<IntArray>`, a property of type `T`
/// read as `IntArray`): the `Object` is cast to the array's descriptor, as kotlinc does (derived from kotlinc output,
/// probes `b` and `c` of row 15u36i: `getValue; checkcast [I; iastore`). Any other pushed value is returned as it is.
pub(super) fn erased_array_receiver<'a>(
    code: &mut Code<'a>,
    receiver: &Expr<'a>,
    pushed: &str,
    array: &str,
) -> String {
    // An erased generic call's array (`rows[0][1]` of a `List<IntArray>`) is cast before its element is read, as
    // `checkcast [I; iconst_1; iaload` (derived from kotlinc output, probe `V`, row 15u42c1a).
    let erased_call = matches!(receiver, Expr::Call { function, .. }
        if matches!(function.return_type, Type::Param { .. }));
    // A nested array result of an inline call with a type parameter (`nest<Int>(3, 7)[1]`) is cast to its
    // substituted array before its element is read, as kotlinc casts it (derived from kotlinc output, fixture
    // `sweep s15u1b1aa`: `checkcast [[Integer; iconst_1; aaload`). The cast is kept, as `[[` casts are.
    if matches!(receiver, Expr::Call { function, .. }
        if function.flags.inline && function.declaration.is_some() && mentions_type_parameter(&function.return_type))
        && array.starts_with("[[")
    {
        // The line of the read is written after the cast (`checkcast [[Integer; iconst_1`, the line at `iconst_1`).
        code.line_after_expansion = true;
        code.insn(Insn::Type(op::CHECKCAST, array.to_owned()));
        return array.to_owned();
    }
    if (is_erased_property(receiver) || erased_call)
        && pushed == OBJECT_DESCRIPTOR
        && array.starts_with('[')
    {
        code.insn(Insn::Type(op::CHECKCAST, array.to_owned()));
        return array.to_owned();
    }
    pushed.to_owned()
}

/// The lower bound of a platform type (`FLEX[CharArray .. CharArray?]`, the type of a Java method's `char[]` result).
/// kotlinc reads an array's element (`caload`, `caload` after `iconst_0`) and size (`arraylength`) through that bound,
/// with no null check. Derived from kotlinc output, probe `a` of row 15h242b (`bipush 66; invokestatic
/// Character.toChars; iconst_0; caload`) and probe `size` (`invokestatic Character.toChars; arraylength`). Other types
/// are returned as they are.
pub(super) fn lower_bound(ty: Type) -> Type {
    match ty {
        Type::Flexible(lower, _) => *lower,
        other => other,
    }
}

/// `array.get(i)` / `array.set(i, v)` on a JVM array: the array, the index (and the value), then the
/// typed `xaload` / `xastore`. `None` when the receiver is not an array, or when the element is a
/// type parameter (its erased load would need a cast, not lowered yet).
pub(super) fn array_access<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    name: &str,
    args: &[Argument<'a>],
) -> Result<Option<String>, String> {
    let array_ty = lower_bound(receiver.ty());
    let Type::Class {
        id,
        args: type_args,
        ..
    } = array_ty.clone()
    else {
        return Ok(None);
    };
    let primitive = matches!(
        id.internal_name().as_str(),
        "kotlin/ByteArray"
            | "kotlin/ShortArray"
            | "kotlin/IntArray"
            | "kotlin/LongArray"
            | "kotlin/FloatArray"
            | "kotlin/DoubleArray"
            | "kotlin/CharArray"
            | "kotlin/BooleanArray"
    );
    if !primitive && id.internal_name() != "kotlin/Array" {
        return Ok(None);
    }
    let Ok(array) = descriptor(&array_ty) else {
        return Ok(None);
    };
    let Some(element) = array.strip_prefix('[').map(str::to_owned) else {
        return Ok(None);
    };
    // An `Array<T>` of a type parameter is an `Object[]`: its elements are read with `aaload`, as kotlinc does
    // (derived from kotlinc output, probe `b3`: `fun <T> firstOf(xs: Array<T>): T = xs[0]` is `aaload`).
    if !primitive
        && type_args.iter().any(|argument| {
            // A platform element (`Array<out Annotation!>` of `Class.getAnnotations()`) is a flexible type: its
            // elements are read with `aaload` too (derived from kotlinc output, probe `p4`: `val y = c.annotations; y[0]`).
            !matches!(
                argument,
                TypeArg::Type(
                    _,
                    Type::Class { .. } | Type::Param { .. } | Type::Flexible(..)
                )
            )
        })
    {
        return Ok(None);
    }
    let (load, store) = match element.as_str() {
        "B" | "Z" => (op::BALOAD, op::BASTORE),
        "S" => (op::SALOAD, op::SASTORE),
        "C" => (op::CALOAD, op::CASTORE),
        "I" => (op::IALOAD, op::IASTORE),
        "J" => (op::LALOAD, op::LASTORE),
        "F" => (op::FALOAD, op::FASTORE),
        "D" => (op::DALOAD, op::DASTORE),
        _ => (op::AALOAD, op::AASTORE),
    };
    match (name, args) {
        ("get", [Argument::Value(index)]) => {
            let pushed = expression(code, facades, receiver)?;
            if erased_array_receiver(code, receiver, &pushed, &array) != array {
                return Err(
                    "an array read on a value of another type is not lowered yet".to_owned(),
                );
            }
            let pushed = expression(code, facades, index)?;
            if unbox_platform_operand(code, pushed, index, "I", true)? != "I" {
                return Err("an array index of another type is not lowered yet".to_owned());
            }
            code.op(load);
            // An element of a wrapper type read as its primitive (`Array<Int>`'s `a[i]` is an `Integer`) is
            // unboxed with the wrapper's accessor, with no cast: the `aaload` already has that type (derived
            // from kotlinc output, `arrayOf(1, 2)[1]` is `aaload; Integer.intValue`).
            if !primitive
                && let Some(TypeArg::Type(_, wanted_type)) = type_args.first()
                && let Ok(wanted) = descriptor(wanted_type)
                && matches!(
                    wanted.as_str(),
                    "I" | "J" | "D" | "F" | "Z" | "C" | "B" | "S"
                )
                && element == crate::lambda::boxed(&wanted)
            {
                let (wrapper, method) = match wanted.as_str() {
                    "I" => ("java/lang/Integer", "intValue"),
                    "J" => ("java/lang/Long", "longValue"),
                    "D" => ("java/lang/Double", "doubleValue"),
                    "F" => ("java/lang/Float", "floatValue"),
                    "Z" => ("java/lang/Boolean", "booleanValue"),
                    "C" => ("java/lang/Character", "charValue"),
                    "B" => ("java/lang/Byte", "byteValue"),
                    _ => ("java/lang/Short", "shortValue"),
                };
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    wrapper.to_owned(),
                    method.to_owned(),
                    format!("(){wanted}"),
                    false,
                ));
                return Ok(Some(wanted));
            }
            Ok(Some(element))
        }
        ("set", [Argument::Value(index), Argument::Value(value)]) => {
            let pushed = expression(code, facades, receiver)?;
            if erased_array_receiver(code, receiver, &pushed, &array) != array {
                return Err(
                    "an array write on a value of another type is not lowered yet".to_owned(),
                );
            }
            let pushed = expression(code, facades, index)?;
            if unbox_platform_operand(code, pushed, index, "I", true)? != "I" {
                return Err("an array index of another type is not lowered yet".to_owned());
            }
            let pushed = expression(code, facades, value)?;
            if primitive && pushed != element {
                return Err("an array element of another type is not lowered yet".to_owned());
            }
            // A primitive value stored in a reference element is boxed (`Integer.valueOf` for `Array<Int>`).
            if !primitive && !is_reference(&pushed) && pushed != "V" {
                crate::lambda::box_value(code, &pushed);
            }
            // The expansion of an inline value writes its line again after its result is merged, at the store;
            // kotlinc writes no line there (`cs[0] = cs[0].uppercaseChar()`, sweep `z03` line 17: `line 17: 56` is
            // rmt's extra entry). Derived from kotlinc output (probes `lnum1`, `lnum5`: the array store keeps the
            // statement's line only).
            if is_inline_call(value) {
                code.drop_line_at_end(value.line());
            }
            code.op(store);
            Ok(Some("V".to_owned()))
        }
        _ => Ok(None),
    }
}

pub(super) fn int_operator(name: &str) -> Option<i32> {
    Some(match name {
        "plus" => op::IADD,
        "minus" => op::ISUB,
        "times" => op::IMUL,
        "div" => op::IDIV,
        "rem" => op::IREM,
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:binaryOp
        "shl" => op::ISHL,
        "shr" => op::ISHR,
        "ushr" => op::IUSHR,
        "and" => op::IAND,
        "or" => op::IOR,
        "xor" => op::IXOR,
        _ => return None,
    })
}

/// An operand whose expansion resets kotlinc's last line: a `Char.code` read (`@InlineOnly`) or an
/// inline call.
pub(super) fn expands_inline(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, .. } if function.flags.inline)
        || matches!(expr, Expr::GetProperty { property: kt_front::fir::PropertyTarget::Property(symbol), dispatch, extension, .. }
            if symbol.name == "code" && [dispatch, extension].into_iter().flatten().any(|receiver|
                // `'a'.code` is a constant that kotlinc folds, so it does not expand (derived from kotlinc output, probe mix2 `c5`).
                !matches!(&**receiver, Expr::Const { .. })
                    && matches!(&receiver.ty(), Type::Class { id, .. } if id.internal_name() == "kotlin/Char")))
}

// The operator's line is written again after an operand that expanded inline, as kotlinc's
// `markLineNumber` does once the expansion reset its last line (derived from kotlinc output:
// `c.code - d.code` has `line 1: 0, 1: 1, 1: 2`: the `1` after the left `c.code`, the `2` after the
// right `d.code`). Only an inline operand arms it: after a plain call the reset is spent (`aliasvis15m`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
/// Marks an operand that is a primitive inline call of kind `kind` as consumed as that primitive (`both(5) { .. } + 1`):
/// its box at the store is removed, as kotlinc does (row 15u21a5aac, probe `c1`). The caller resets the flag after
/// the operand is lowered.
pub(super) fn primitive_inline_operand(code: &mut Code<'_>, operand: &Expr<'_>, kind: &str) {
    code.inline_result_primitive = crate::inline::is_primitive_inline_call(operand)
        && descriptor(&operand.ty()).is_ok_and(|d| d == kind);
}

pub(super) fn int_operation<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    args: &[Argument<'a>],
    opcode: i32,
    line: u32,
) -> Result<String, String> {
    let [Argument::Value(argument)] = args else {
        return Err("an Int operator takes one argument".to_owned());
    };
    // A platform `Int!` Java call as the left operand is read with `intValue` and no check (kotlinc:
    // `invokestatic getInteger; invokevirtual intValue; iconst_1; iadd`; derived from kotlinc output, probe a3 of
    // row 15r35aq17). The right operand is checked (below), and a Kotlin call's wrapper is already unchecked.
    // The left operand is lowered with nothing pushed, on the operator's line (`s.substring(1).toInt() + 1`:
    // derived from kotlinc output, probes d, h, l of row 15u41i5c2).
    let outer_line = std::mem::replace(&mut code.operand_line, (line != 0).then_some(line));
    primitive_inline_operand(code, receiver, "I");
    let left = platform_receiver(code, facades, receiver, "I");
    code.inline_result_primitive = false;
    code.operand_line = outer_line;
    let mut left = left?;
    if platform_wrapper_primitive(receiver) == Some("I") && left == crate::lambda::boxed("I") {
        left = unbox_platform_operand(code, left, receiver, "I", false)?;
    }
    // An `Int` read from an erased generic (`it.second` of a `Pair<String, Int>`) is unboxed before the
    // operator: through `Number` from an `Object`, as kotlinc has it (derived from kotlinc output,
    // `pairsafe15s1k`: `getSecond; checkcast Number; intValue; iconst_1; iadd`).
    if left != "I" && descriptor(&receiver.ty()).is_ok_and(|d| d == "I") {
        // The erasure may be a bound (`Comparable` of `T : Comparable<T>`, row 15u37l2m, probe `rg`).
        let erased = left == OBJECT_DESCRIPTOR
            || (left.starts_with('L')
                && (is_erased_call(receiver) || is_erased_property(receiver)));
        left = if erased {
            crate::lambda::unbox_result(code, "I")?
        } else if left == crate::lambda::boxed("I") {
            unbox_wrapper(code, "I")
        } else {
            left
        };
    }
    if left != "I" {
        return Err("an Int operator over other types is not lowered yet".to_owned());
    }
    // `minOf { }` or `maxOf { }` of the `Comparable` overload (result a type parameter) as the right operand, over a
    // `List<Int>`: the receiver is copied to a local under the spilled left operand, and the body's `Int` result is
    // stored with `istore` after its box is removed (`library.rs`: `expand_call`, `int_result`). Measured with kotlinc:
    // fixture `spillop15u41a2` (row 15u41a2, rows 15u41a4).
    if line != 0 && expands_inline(receiver) {
        let mapped = code.map_line(line);
        code.line_mark(mapped);
    }
    code.operands.push("I".to_owned());
    primitive_inline_operand(code, argument, "I");
    let right = expression(code, facades, argument);
    code.inline_result_primitive = false;
    code.operands.pop();
    let mut right = right?;
    // A platform `Int!` call as the right operand (`a() + a()`) is checked under the call's text, then read
    // with `Number.intValue`, as kotlinc has it (derived from kotlinc output, row 15r35aq7:
    // `dup; ldc "a(...)"; checkNotNullExpressionValue; checkcast Number; intValue; iadd`).
    if right == crate::lambda::boxed("I")
        && let Expr::Call { function, .. } = argument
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
        right = crate::lambda::unbox_result(code, "I")?;
    }
    // An erased generic member as the right operand (`a.second` of `Pair<Int, Int>` in `a.first * a.second`,
    // in a lambda or an override too) is unboxed as the left one is. Derived from kotlinc output (row 15r35aq7c:
    // `getSecond; checkcast Number; intValue; imul`).
    right = unbox_erased_part(code, argument, right, "I")?;
    if right != "I" {
        return Err(
            "an Int operator over other types is not lowered yet (row 15r35aq7)".to_owned(),
        );
    }
    if line != 0 && expands_inline(argument) {
        let mapped = code.map_line(line);
        code.line_mark(mapped);
    }
    code.op(opcode);
    Ok("I".to_owned())
}

/// `enumValueOf<T>(name)`: `Enum.valueOf` of the class of `T`. In a method, the class is kotlinc's
/// `reifiedOperationMarker` (operation 5) and a `null` that the inlined call replaces with the class.
pub(super) fn enum_value_of<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    type_args: &[Type],
    args: &[Argument<'a>],
    ty: &Type,
) -> Result<String, String> {
    let ([argument], [Argument::Value(name)]) = (type_args, args) else {
        return Err("enumValueOf takes one type argument and a name".to_owned());
    };
    let class = match argument {
        Type::Param { id, .. } => code
            .reified
            .iter()
            .find(|(param, _)| param == id)
            .map(|(_, argument)| argument.clone()),
        other => Some(other.clone()),
    };
    if let Some(class) = &class {
        // A known enum class is read with its own `valueOf`, as kotlinc does for a reified `T` too.
        let owner = class_constant_name(&descriptor(class)?);
        expression(code, facades, name)?;
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.clone(),
            "valueOf".to_owned(),
            format!("(Ljava/lang/String;)L{owner};"),
            false,
        ));
        return if matches!(ty, Type::Param { .. }) {
            descriptor(class)
        } else {
            descriptor(ty)
        };
    }
    if class.is_none() {
        // A local name is copied to a temporary first, as kotlinc's inlined call stores its arguments.
        let copied = if let Expr::GetLocal { .. } = name {
            expression(code, facades, name)?;
            let slot = code.temporary("Ljava/lang/String;");
            code.store("Ljava/lang/String;", slot);
            Some(slot)
        } else {
            None
        };
        // The marker is named after the type parameter (`E` for `enumValueOf<E>`), as kotlinc writes it
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
        // (the marker's string names the parameter; fixture `reifiedname15r35aq`).
        let marker_name = match argument {
            Type::Param { id, .. } => code
                .type_names
                .iter()
                .find(|(param, _)| param == id)
                .map(|(_, name)| name.clone()),
            _ => None,
        };
        code.push_int(5);
        code.reified_marker = true;
        code.reified_enum = true;
        code.insn(Insn::Ldc(Constant::String(
            marker_name.unwrap_or_else(|| "T".to_owned()),
        )));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "reifiedOperationMarker".to_owned(),
            "(ILjava/lang/String;)V".to_owned(),
            false,
        ));
        code.op(op::ACONST_NULL);
        match copied {
            Some(slot) => code.load("Ljava/lang/String;", slot),
            None => {
                expression(code, facades, name)?;
            }
        }
    }
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "java/lang/Enum".to_owned(),
        "valueOf".to_owned(),
        "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;".to_owned(),
        false,
    ));
    Ok(if matches!(ty, Type::Param { .. }) {
        "Ljava/lang/Enum;".to_owned()
    } else {
        descriptor(ty)?
    })
}

/// Whether the function is the stdlib's `kotlin.jvm.isArrayOf` (in `JvmClassMapping.kt`), lowered as an intrinsic.
pub(super) fn is_array_of_intrinsic(function: &FunctionSymbol<'_>) -> bool {
    function.name == "isArrayOf"
        && matches!(&function.owner, Owner::Package { package, facade: Some(facade) }
            if package == "kotlin.jvm" && facade == "kotlin/jvm/JvmClassMappingKt")
}

/// `receiver.isArrayOf<T>()`: `instanceof` of the array class `T[]` on the receiver, read in place.
/// The element class of `T` is its boxed class (`Int` is `[Ljava/lang/Integer;`); a reified `T` is
/// the class of the call's type argument.
pub(super) fn is_array_of<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    type_args: &[Type],
) -> Result<String, String> {
    let [argument] = type_args else {
        return Err("isArrayOf takes one type argument".to_owned());
    };
    // A type parameter that is not reified here (the function's own method body) is its erasure, as kotlinc
    // tests it (derived from kotlinc output, sweep `s15u48ca`: `check<T>` tests `Object[]`, folded to `iconst_1`).
    let element = match argument {
        Type::Param { id, .. } => code
            .reified
            .iter()
            .find(|(param, _)| param == id)
            .map(|(_, argument)| argument.clone())
            .unwrap_or_else(|| argument.clone()),
        other => other.clone(),
    };
    let array = format!("[{}", crate::lambda::boxed(&descriptor(&element)?));
    let pushed = expression(code, facades, receiver)?;
    // An array of arrays (`Array<IntArray>`, `[[I`) is read as `Object[]` first, as the `size` of one is
    // (`checkcast [Ljava/lang/Object;`; derived from kotlinc output, probe 15u48cab: `aload_0; checkcast [Object; instanceof [Integer`).
    if pushed.starts_with("[[") {
        code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Object;".to_owned()));
    }
    code.insn(Insn::Type(op::INSTANCEOF, array));
    Ok("Z".to_owned())
}

/// `enumValues<T>()`: the `values()` of the enum class of `T`. In a method, the class is kotlinc's
/// `reifiedOperationMarker` (operation 5) and an empty `Enum[]` that the inlined call replaces.
pub(super) fn enum_values<'a>(
    code: &mut Code<'a>,
    type_args: &[Type],
    args: &[Argument<'a>],
) -> Result<String, String> {
    let ([argument], []) = (type_args, args) else {
        return Err("enumValues takes one type argument and no value".to_owned());
    };
    let class = match argument {
        Type::Param { id, .. } => code
            .reified
            .iter()
            .find(|(param, _)| param == id)
            .map(|(_, argument)| argument.clone()),
        other => Some(other.clone()),
    };
    // A type argument that is itself a type parameter of the function being compiled (a copy made in
    // another reified inline function, `Header.enum<T>()`) stays reified, under its own name.
    // A type parameter that is not bound here is named by the marker's own parameter (`E` for
    // `enumValues<E>()`), as kotlinc writes it. Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
    // (fixture `reifiedname15r35aq2`).
    let (class, marker_name) = match class {
        Some(Type::Param { id, .. }) => (
            None,
            code.type_names
                .iter()
                .find(|(param, _)| *param == id)
                .map(|(_, name)| name.clone()),
        ),
        Some(other) => (Some(other), None),
        None => (
            None,
            match argument {
                Type::Param { id, .. } => code
                    .type_names
                    .iter()
                    .find(|(param, _)| param == id)
                    .map(|(_, name)| name.clone()),
                _ => None,
            },
        ),
    };
    match class {
        Some(class) => {
            let name = class_constant_name(&descriptor(&class)?);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                name.clone(),
                "values".to_owned(),
                format!("()[L{name};"),
                false,
            ));
            Ok(format!("[L{name};"))
        }
        None => {
            code.push_int(5);
            code.reified_marker = true;
            code.reified_enum = true;
            code.insn(Insn::Ldc(Constant::String(
                marker_name.unwrap_or_else(|| "T".to_owned()),
            )));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "reifiedOperationMarker".to_owned(),
                "(ILjava/lang/String;)V".to_owned(),
                false,
            ));
            code.push_int(0);
            code.insn(Insn::Type(op::ANEWARRAY, "java/lang/Enum".to_owned()));
            Ok("[Ljava/lang/Enum;".to_owned())
        }
    }
}

/// `T::class.java`: the class constant of the class, the wrapper for a primitive. A reified `T` takes
/// the class of the call's type argument, and outside an expansion it is kotlinc's
/// `reifiedOperationMarker` (operation 4, the class of `T`) followed by an `Object` constant cast to
/// `Class`.
pub(super) fn class_java<'a>(
    code: &mut Code<'a>,
    class: &Type,
    reified: Option<&str>,
) -> Result<String, String> {
    class_literal(code, class, reified, true)?;
    Ok("Ljava/lang/Class;".to_owned())
}

/// `T::class` as a `KClass`: the `Class` of the type, through `Reflection.getOrCreateKotlinClass`.
pub(super) fn kclass_value<'a>(
    code: &mut Code<'a>,
    class: &Type,
    reified: Option<&str>,
) -> Result<String, String> {
    class_literal(code, class, reified, false)?;
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Reflection".to_owned(),
        "getOrCreateKotlinClass".to_owned(),
        "(Ljava/lang/Class;)Lkotlin/reflect/KClass;".to_owned(),
        false,
    ));
    Ok("Lkotlin/reflect/KClass;".to_owned())
}

/// The `Class` of a class literal. A reified `T` is the class of its call's type argument when the
/// function is inlined, else kotlinc's `reifiedOperationMarker` (operation 4) and an `Object` constant,
/// which `cast` casts to `Class` for `.java`.
pub(super) fn class_literal<'a>(
    code: &mut Code<'a>,
    class: &Type,
    reified: Option<&str>,
    cast: bool,
) -> Result<(), String> {
    if let Type::Param { id, .. } = class {
        let found = code.reified.iter().find(|(param, _)| param == id).cloned();
        // The argument is a reified type parameter of the function being compiled (`enum<T>()` calls
        // `BiDiMapping<String, T>(..)`): the class stays its marker, named after that parameter.
        let forwarded = match &found {
            Some((_, Type::Param { id: outer, .. })) => code
                .type_names
                .iter()
                .find(|(param, _)| param == outer)
                .map(|(_, name)| name.clone()),
            _ => None,
        };
        if let Some(argument) = found
            .map(|(_, argument)| argument)
            .filter(|_| forwarded.is_none())
        {
            // A value class is its own class, not its underlying value's (`kotlin/time/Duration`).
            let name = match &argument {
                Type::Class { id, .. } if value_class_underlying(id).is_some() => {
                    id.internal_name()
                }
                _ => class_constant_name(&descriptor(&argument)?),
            };
            if name.contains('$') {
                code.reified_names.push(name.clone());
            }
            code.insn(Insn::Ldc(Constant::Class(name)));
            return Ok(());
        }
        let name = forwarded.as_deref().or(reified).unwrap_or("T");
        code.push_int(4);
        code.reified_marker = true;
        code.insn(Insn::Ldc(Constant::String(name.to_owned())));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "reifiedOperationMarker".to_owned(),
            "(ILjava/lang/String;)V".to_owned(),
            false,
        ));
        // A `KClass` (`T::class`) is the class of `T`'s erasure (`Enum` for `T : Enum<T>`), a `Class`
        // (`T::class.java`) is `Object` cast to `Class` (derived from kotlinc output).
        // The erasure of `T` is its first bound (`Event` for `E : Event`), for `.java` as for `KClass`. Derived from
        // kotlinc output (fixture `classlit15u37i10`: `ldc Event; checkcast Class` in `subscribe`).
        let placeholder = descriptor(class)
            .ok()
            .filter(|d| d.starts_with('L'))
            .map_or_else(
                || "java/lang/Object".to_owned(),
                |d| class_constant_name(&d),
            );
        code.insn(Insn::Ldc(Constant::Class(placeholder)));
        if cast {
            code.insn(Insn::Type(op::CHECKCAST, "java/lang/Class".to_owned()));
        }
        return Ok(());
    }
    let descriptor = descriptor(class)?;
    if descriptor.len() == 1 && descriptor != "V" {
        // A primitive class literal is the primitive's `TYPE` field, as kotlinc reads it.
        code.insn(Insn::Field(
            op::GETSTATIC,
            class_constant_name(&descriptor),
            "TYPE".to_owned(),
            "Ljava/lang/Class;".to_owned(),
        ));
        return Ok(());
    }
    code.insn(Insn::Ldc(Constant::Class(class_constant_name(&descriptor))));
    Ok(())
}

/// The name of a class constant for a type's descriptor: the internal name of a class, the
/// descriptor of an array, and the wrapper of a primitive (`Int` is `java/lang/Integer`).
pub(super) fn class_constant_name(descriptor: &str) -> String {
    match descriptor {
        "I" => "java/lang/Integer",
        "Z" => "java/lang/Boolean",
        "C" => "java/lang/Character",
        "J" => "java/lang/Long",
        "B" => "java/lang/Byte",
        "S" => "java/lang/Short",
        "F" => "java/lang/Float",
        "D" => "java/lang/Double",
        other if other.starts_with('[') => return other.to_owned(),
        // Strips one `L` and one `;` (a descriptor's own), never the class name's own `L` (`LLogout;` is `Logout`).
        // Derived from kotlinc output: `inline fun <reified E : Any> nameOf(): String = E::class.java.name`
        // at `nameOf<Logout>()` is `ldc class Logout`, not `ogout`.
        other => {
            return other
                .strip_prefix('L')
                .and_then(|rest| rest.strip_suffix(';'))
                .unwrap_or(other)
                .to_owned();
        }
    }
    .to_owned()
}

/// The `lateinit` check of a value on the stack: `Intrinsics.throwUninitializedPropertyAccessException(name)`
/// with `aconst_null` in its place, after the value is popped (derived from kotlinc output, fixture
/// `lateinit15r19m`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/LateinitLowering.kt:LateinitLowering
pub(super) fn lateinit_throw<'a>(code: &mut Code<'a>, name: &str) {
    code.op(op::POP);
    lateinit_throw_only(code, name);
}

/// The `lateinit` exception thrown, with `aconst_null` in the value's place (no value on the stack; the local
/// is known to be `null`, derived from kotlinc output, fixture `lateinitlocal15u40k`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LateinitLowering.kt:visitGetValue
pub(super) fn lateinit_throw_only<'a>(code: &mut Code<'a>, name: &str) {
    code.insn(Insn::Ldc(Constant::String(name.to_owned())));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "throwUninitializedPropertyAccessException".to_owned(),
        "(Ljava/lang/String;)V".to_owned(),
        false,
    ));
    code.op(op::ACONST_NULL);
}

/// A read of a `lateinit` property's field outside its getter (a private top-level property, fixture
/// `lateinit15r19m`): `dup; ifnonnull end; pop; ldc name; throw...; aconst_null; end:`.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/LateinitLowering.kt:LateinitLowering
pub fn lateinit_read_check<'a>(code: &mut Code<'a>, name: &str) {
    let end = code.new_label();
    code.op(op::DUP);
    code.insn(Insn::Jump(op::IFNONNULL, end));
    lateinit_throw(code, name);
    code.mark(end);
}

/// The read of a `lateinit` local (row 15u40k). kotlinc's `LateinitLowering` makes each read `if (x == null) throw
/// else x`, and the JVM back end folds the test from the constants the local may hold: a local that may hold
/// only a non-null constant is read as is, a local that may hold only `null` throws without a test, and any
/// other local keeps `dup; ifnonnull` (derived from kotlinc output, fixtures `lateinitlocal15u40k`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LateinitLowering.kt:visitGetValue
pub(super) fn read_lateinit<'a>(code: &mut Code<'a>, id: LocalId) -> Result<String, String> {
    let (slot, descriptor) = code.slots.get(&id).cloned().ok_or_else(|| {
        "a lateinit local without a slot is not lowered yet (row 15u40k)".to_owned()
    })?;
    let name = code.names.get(&id).cloned().unwrap_or_default();
    let bits = code.lateinit_bits.get(&id).copied().unwrap_or(0);
    match bits {
        0 => Err(format!(
            "{name}: a read of a lateinit local that no store reaches is not lowered yet (row 15u40k)"
        )),
        LATE_NULL => {
            lateinit_throw_only(code, &name);
            Ok(descriptor)
        }
        bits if bits & !LATE_CONST == 0 => {
            code.load(&descriptor, slot);
            Ok(descriptor)
        }
        _ => {
            code.load(&descriptor, slot);
            lateinit_read_check(code, &name);
            Ok(descriptor)
        }
    }
}

/// The read of a `lateinit` local that a closure captures (row 15u40k1): it lives in a `Ref` cell, and every read
/// is checked, as the cell may be written by the closure at any time. Derived from kotlinc output (probes `a`, `c`):
/// `aload cell; getfield element; ifnonnull L; ldc name; invokestatic throwUninitializedPropertyAccessException;
/// aconst_null; goto end; L: aload cell; getfield element; checkcast T; end:`.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LateinitLowering.kt:visitGetValue
pub(super) fn read_shared_lateinit<'a>(
    code: &mut Code<'a>,
    id: LocalId,
    slot: u16,
    cell: &str,
) -> Result<String, String> {
    let name = code.names.get(&id).cloned().unwrap_or_default();
    let present = code.new_label();
    let end = code.new_label();
    code.load(cell, slot);
    let (class, element) = cell_element(cell);
    code.insn(Insn::Field(
        op::GETFIELD,
        class,
        "element".to_owned(),
        element,
    ));
    code.insn(Insn::Jump(op::IFNONNULL, present));
    lateinit_throw_only(code, &name);
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(present);
    let descriptor = load_shared(code, id, slot, cell)?;
    code.mark(end);
    Ok(descriptor)
}

/// The bits of a value stored in a `lateinit` local: a `String` or `Int` literal is a non-null constant, an `if`
/// is the union of its branches' (a `Nothing` branch adds nothing), anything else is other (row 15u40k).
pub(super) fn late_bits(value: &Expr<'_>) -> u8 {
    match value {
        Expr::Const {
            value: kt_front::fir::Constant::String(_) | kt_front::fir::Constant::Int(_),
            ..
        } => LATE_CONST,
        Expr::If {
            then,
            otherwise: Some(otherwise),
            ..
        } => late_branch_bits(then) | late_branch_bits(otherwise),
        _ => LATE_OTHER,
    }
}

/// The bits of an `if` branch's value: none for a `Nothing` branch, else the value's bits (a block's last statement).
pub(super) fn late_branch_bits(branch: &Expr<'_>) -> u8 {
    if is_nothing(&branch.ty()) {
        return 0;
    }
    match branch {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(last)) => late_bits(last),
            _ => LATE_OTHER,
        },
        _ => late_bits(branch),
    }
}

/// Records a store to a `lateinit` local (row 15u40k): its bits are those of the stored value, and the store counts
/// for `Code::lateinit_writes`.
pub(super) fn note_lateinit_store(code: &mut Code<'_>, id: LocalId, value: &Expr<'_>) {
    if code.lateinit_locals.contains(&id) {
        code.lateinit_bits.insert(id, late_bits(value));
        code.lateinit_writes += 1;
    }
}

/// Starts the flow of an `if`'s branches from the current state.
pub(crate) fn lateinit_split(code: &Code<'_>) -> LateinitSplit {
    LateinitSplit {
        start: code.lateinit_bits.clone(),
        then: None,
    }
}

/// Ends the `then` branch: its state is kept, and the `else` starts from the state before the `if`. A `Nothing`
/// branch reaches no store (no bits).
pub(crate) fn lateinit_then_done(code: &mut Code<'_>, split: &mut LateinitSplit, then: &Expr<'_>) {
    let mut after = std::mem::replace(&mut code.lateinit_bits, split.start.clone());
    if is_nothing(&then.ty()) {
        after.values_mut().for_each(|bits| *bits = 0);
    }
    split.then = Some(after);
}

/// Joins the two branches of an `if`: the state is the union of the two (a `Nothing` `else` adds no bits).
pub(crate) fn lateinit_join(code: &mut Code<'_>, split: LateinitSplit, otherwise_nothing: bool) {
    let mut otherwise = std::mem::take(&mut code.lateinit_bits);
    if otherwise_nothing {
        otherwise.values_mut().for_each(|bits| *bits = 0);
    }
    let then = split.then.unwrap_or(split.start);
    let mut joined = otherwise;
    for (id, bits) in then {
        *joined.entry(id).or_insert(0) |= bits;
    }
    code.lateinit_bits = joined;
}

/// The getter of a `lateinit` property with its field on the stack: the value is returned when it is
/// not null, else the `lateinit` exception is thrown (`dup; ifnull L; areturn; L: pop; ldc; throw;
/// aconst_null; areturn`, fixture `lateinit15r19m`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/LateinitLowering.kt:LateinitLowering
pub fn lateinit_getter_return<'a>(code: &mut Code<'a>, name: &str, descriptor: &str) {
    let null = code.new_label();
    code.op(op::DUP);
    code.insn(Insn::Jump(op::IFNULL, null));
    code.return_value(descriptor);
    code.mark(null);
    lateinit_throw(code, name);
    code.return_value(descriptor);
}

/// `::name.isInitialized` of a `lateinit` property (row 15r19p): the backing field is read, not the
/// getter, and tested with `ifnull`; the value is `Boolean` (`iconst_1` or `iconst_0`, the branches
/// meet with an `int` on the stack). Only the field of the class being written (`this`) and of the
/// file's facade are read; other shapes are refused (row 15r19p).
/// Derived from kotlinc output (fixtures `lateinit15r19p`, `lateinit15r19p_this`, `lateinit15r19p_top`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/LateinitLowering.kt:LateinitLowering
pub(super) fn is_initialized<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    dispatch: Option<&Expr<'a>>,
) -> Result<String, String> {
    push_initialized_field(code, facades, symbol, dispatch)?;
    let null = code.new_label();
    let end = code.new_label();
    code.insn(Insn::Jump(op::IFNULL, null));
    code.push_int(1);
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(null);
    code.push_int(0);
    code.mark(end);
    Ok("Z".to_owned())
}

/// The backing field of a `lateinit` property that `::name.isInitialized` tests, pushed (`getfield` of `this`, or
/// `getstatic` of the file's facade). The test itself is `ifnull`, as a value or as a jump (`jump`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/LateinitLowering.kt:LateinitLowering
pub(super) fn push_initialized_field<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    dispatch: Option<&Expr<'a>>,
) -> Result<(), String> {
    let descriptor = descriptor(&symbol.ty)?;
    match &symbol.owner {
        Owner::Class(class) => {
            let owner = class.internal_name();
            let Some(
                receiver @ Expr::This {
                    target: kt_front::fir::ThisTarget::Class(_),
                    ..
                },
            ) = dispatch
            else {
                return Err(format!(
                    "isInitialized of {} needs `this` (row 15r19p)",
                    symbol.name
                ));
            };
            if code.this_class.as_deref() != Some(owner.as_str()) || code.foreign_this {
                return Err(format!(
                    "isInitialized of {} outside its class is not lowered yet (row 15r19p)",
                    symbol.name
                ));
            }
            expression(code, facades, receiver)?;
            code.insn(Insn::Field(
                op::GETFIELD,
                owner,
                symbol.name.clone(),
                descriptor,
            ));
        }
        Owner::Package { .. } => {
            let Origin::Source { file } = symbol.origin else {
                return Err(format!(
                    "isInitialized of {} of a library is not lowered yet (row 15r19p)",
                    symbol.name
                ));
            };
            let facade = facades
                .get(file)
                .ok_or_else(|| format!("{}: the file of the property is unknown", symbol.name))?
                .clone();
            if dispatch.is_some()
                || file != code.file
                || (symbol.visibility == kt_front::symbols::Visibility::Private
                    && code.owner != facade)
            {
                return Err(format!(
                    "isInitialized of {} from another file or class is not lowered yet (row 15r19p)",
                    symbol.name
                ));
            }
            code.insn(Insn::Field(
                op::GETSTATIC,
                facade,
                symbol.name.clone(),
                descriptor,
            ));
        }
        Owner::Local(_) => {
            return Err(format!(
                "isInitialized of local {} is not lowered yet (row 15r19p)",
                symbol.name
            ));
        }
    }
    Ok(())
}

/// A read of a `val` of a source class. Inside the class it is the field (`getfield`); elsewhere the
/// getter (`invokevirtual`).
/// A top-level property: read from its field in the file that declares it, and through its getter
/// from any other file.
pub(super) fn package_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    dispatch: Option<&Expr<'a>>,
) -> Result<String, String> {
    if dispatch.is_some() {
        return Err(format!(
            "property {} with a receiver is not lowered yet",
            symbol.name
        ));
    }
    let Origin::Source { file } = symbol.origin else {
        return Err(format!(
            "property {} of a library is not lowered yet",
            symbol.name
        ));
    };
    let facade = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the property is unknown", symbol.name))?
        .clone();
    let descriptor = descriptor(&symbol.ty)?;
    let delegated = symbol
        .declaration
        .is_some_and(|declaration| declaration.delegate.is_some());
    // A property written with `get() = expr` and no initializer has no field: it is read through its getter.
    // A getter written with a body is called too, with or without an initializer (kotlinc, fixture `topget15r19k`).
    let computed = symbol.declaration.is_some_and(|declaration| {
        has_custom_getter(symbol)
            || (declaration.getter.is_some() && declaration.initializer.is_none())
    });
    // A public `lateinit` property is read through its getter, which checks it (fixture `lateinit15r19m`).
    let lateinit_getter =
        symbol.is_lateinit && symbol.visibility != kt_front::symbols::Visibility::Private;
    let computed = computed || lateinit_getter;
    // A `ReadWriteProperty` delegate (`Delegates.observable`) keeps its getter, which a private property has too (probe `rf`).
    // A private `Delegates` property read from another class of its file is read through the same
    // `access$getX` accessor as a private `Lazy` property (derived from kotlinc output, probe `cc`: the
    // class's `bump` calls `MainKt.access$getCount()I`, and `main` calls `getLabel()` directly).
    if delegated && symbol.visibility == kt_front::symbols::Visibility::Private {
        // A private delegated property is read through its private static getter `getX()` of the file
        // facade, which unwraps the `Lazy` field (derived from kotlinc output, probe `privlazy15r44a1a2d1b`:
        // kotlinc's `main` calls `getFixed()`, never the field). The facade's getter is written in
        // `facade.rs` (`delegated_property_getter`). From another class of its file, the facade's
        // `access$getX` accessor calls it (`Synthetic::StaticCall`, as kotlinc's `SyntheticAccessorLowering`).
        let getter = getter_name(&symbol.name);
        let getter_descriptor = format!("(){descriptor}");
        if code.owner == facade {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade,
                getter,
                getter_descriptor,
                false,
            ));
        } else {
            facades.request_member_at(
                &facade,
                crate::access::Synthetic::StaticCall {
                    name: getter.clone(),
                    descriptor: getter_descriptor.clone(),
                    names: Vec::new(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade,
                crate::access::call_accessor(&getter),
                getter_descriptor,
                false,
            ));
        }
    } else if file == code.file
        && !delegated
        && !computed
        && symbol.visibility == kt_front::symbols::Visibility::Private
        && code.owner != facade
    {
        // A private top-level property read from another class of its file goes through the
        // facade's static accessor (`CookieKt.access$getRFC822$p()`).
        facades.request_member_at(
            &facade,
            crate::access::Synthetic::StaticField {
                field: symbol.name.clone(),
                descriptor: descriptor.clone(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade,
            crate::access::field_accessor(&symbol.name),
            format!("(){descriptor}"),
            false,
        ));
        // The accessor returns the field unchecked: the `lateinit` check is at the read (fixture `lateinit15r19q_d`).
        if symbol.is_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else if ((file == code.file && code.owner == facade) || is_jvm_field(symbol))
        && !delegated
        && !computed
    {
        // A `@JvmField` property is read with `getstatic` from any file (derived from kotlinc output, probe `i`).
        // Any other field is private to the facade: another class of the file (a class, a lambda class) calls the
        // getter (kotlinc output, lead probe `target/probe-lead/tg/b.kt`: `K.g` is `invokestatic BKt.getName()`;
        // a `getstatic` there was an `IllegalAccessError`, row 15u20j1f2a).
        code.insn(Insn::Field(
            op::GETSTATIC,
            facade,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        // A private `lateinit` field is checked where it is read (fixture `lateinit15r19m`).
        if symbol.is_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade,
            getter_name(&symbol.name),
            format!("(){descriptor}"),
            false,
        ));
    }
    Ok(descriptor)
}

/// An assignment to a Java property: the receiver, then the value, and the setter is called. A
/// Kotlin property is not assigned yet.
pub(super) fn set_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &kt_front::fir::PropertyTarget<'a>,
    dispatch: Option<&Expr<'a>>,
    extension: Option<&Expr<'a>>,
    value: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    if let kt_front::fir::PropertyTarget::Property(symbol) = property
        && symbol.origin != Origin::Java
        && let Owner::Class(owner) = &symbol.owner
        && symbol.receiver.is_some()
        && let (Some(dispatch), Some(extension)) = (dispatch, extension)
    {
        return set_member_extension_property(
            code, facades, symbol, owner, dispatch, extension, value,
        );
    }
    if let kt_front::fir::PropertyTarget::Property(symbol) = property
        && symbol.origin != Origin::Java
        && let Owner::Class(owner) = &symbol.owner
    {
        // A property of a class set on a receiver read from a type parameter (`nested.value.value = 5` of
        // `Box<Box<Int>>`) is cast to the receiver's class by `set_source_property` (row 15u36i2).
        return set_source_property(code, facades, symbol, owner, dispatch, value, line);
    }
    // The other forms of a store on an erased receiver are not cast yet (row 15u36i2).
    if let Some(receiver) = dispatch
        && (is_erased_property(receiver) || is_erased_call(receiver))
        && matches!(receiver.ty(), Type::Class { .. })
    {
        return Err("a property of a class set on a receiver of a type parameter is not lowered yet (row 15u36i2)".to_owned());
    }
    if let kt_front::fir::PropertyTarget::Property(symbol) = property
        && matches!(symbol.origin, Origin::Source { .. })
        && let Owner::Package { .. } = &symbol.owner
    {
        return set_package_property(code, facades, symbol, dispatch, extension, value, line);
    }
    let kt_front::fir::PropertyTarget::JavaAccessor {
        setter: Some(setter),
        ..
    } = property
    else {
        return set_java_property(code, facades, property, dispatch, value);
    };
    let Owner::Class(class) = &setter.owner else {
        return Err(format!(
            "the setter {} of a package is not lowered yet",
            setter.name
        ));
    };
    let receiver =
        dispatch.ok_or_else(|| format!("the setter {} needs a receiver", setter.name))?;
    expression(code, facades, receiver)?;
    let parameter = setter
        .params
        .first()
        .ok_or_else(|| format!("the setter {} has no parameter", setter.name))?;
    let pushed = expression(code, facades, value)?;
    checkcast_parameter(code, value, &pushed, &parameter.ty)?;
    let owner = receiver_class(receiver).unwrap_or_else(|| class.clone());
    let interface = owner_is_interface(facades, &owner);
    code.insn(Insn::Method(
        if interface {
            op::INVOKEINTERFACE
        } else {
            op::INVOKEVIRTUAL
        },
        jvm_name(&owner.internal_name()),
        setter.name.clone(),
        function_descriptor(setter)?,
        interface,
    ));
    Ok(())
}

/// A store to a member extension property (`with(h) { xs.total = 3 }`): the setter of the holder takes the
/// extension receiver first, then the value, and the holder itself is the dispatch receiver (`aload h; aload xs;
/// iconst_3; invokevirtual setTotal(List, int)`, derived from kotlinc output, probe `pc`). Its own setter is always
/// called, as the property has no field.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/ExpressionCodegen.kt:visitSetField (setter call)
pub(super) fn set_member_extension_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    owner: &ClassId,
    dispatch: &Expr<'a>,
    extension: &Expr<'a>,
    value: &Expr<'a>,
) -> Result<(), String> {
    let Some(receiver_ty) = &symbol.receiver else {
        return Err(format!("{}: a property without a receiver", symbol.name));
    };
    let owner_name = owner.internal_name();
    if facades.is_interface(&owner_name) {
        return Err(format!(
            "the member extension property {} of an interface is not lowered yet",
            symbol.name
        ));
    }
    let owner_descriptor = format!("L{owner_name};");
    let pushed = expression(code, facades, dispatch)?;
    if pushed != owner_descriptor {
        return Err(format!(
            "the member extension property {} set on a receiver of another class is not lowered yet",
            symbol.name
        ));
    }
    let receiver_descriptor = descriptor(receiver_ty)?;
    let pushed = expression(code, facades, extension)?;
    if pushed != receiver_descriptor {
        checkcast_parameter(code, extension, &pushed, receiver_ty)?;
    }
    let value_descriptor = descriptor(&symbol.ty)?;
    let pushed = expression(code, facades, value)?;
    checkcast_parameter(code, value, &pushed, &symbol.ty)?;
    let private =
        symbol.visibility == kt_front::symbols::Visibility::Private || private_setter(symbol);
    code.insn(Insn::Method(
        if private {
            op::INVOKESPECIAL
        } else {
            op::INVOKEVIRTUAL
        },
        owner_name,
        module_setter_accessor(symbol, setter_name(&symbol.name), facades),
        format!("({receiver_descriptor}{value_descriptor})V"),
        false,
    ));
    Ok(())
}

/// The receiver of an access to an object's static backing field, from the object's own code. The
/// default accessor of a property is replaced by the field with the receiver coerced to `Unit`
/// (`patchReceiver`): a method's own `this` is discarded with no code, and any other receiver (the
/// object named as `S.a`, or `this` in a lambda, the singleton) is computed and popped
/// (`getstatic INSTANCE; pop`). A private property is a field access from the start, whose receiver
/// is dropped (`RemapObjectFieldAccesses`), so it has no code (derived from kotlinc output, measured
/// on `objprop15r35d`: `S.b` and `b` in a lambda are a bare `getstatic`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmPropertiesLowering.kt:patchReceiver
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/MoveCompanionObjectFieldsLowering.kt:RemapObjectFieldAccesses
/// Whether `receiver` is the receiver of an inline lambda with a receiver (`apply { }`) whose type is the class of the
/// code being lowered, as the object's or companion's own `this` in its method. An object's static field read or
/// written through it needs no receiver value (derived from kotlinc output, probes `o1`, `o2` of row 15r44c8b1:
/// `aload_2; checkcast Counter` is copied and never read, and `getstatic k` / `putstatic k` follow directly).
pub(super) fn is_own_lambda_receiver(code: &Code<'_>, receiver: &Expr<'_>) -> bool {
    matches!(
        receiver,
        Expr::This {
            target: kt_front::fir::ThisTarget::Receiver(key),
            ..
        } if code.inline_receivers.contains_key(key)
            || code.receiver_key == Some(*key)
            || code
                .outer_receivers
                .iter()
                .any(|(slot, found)| slot.is_some() && *found == Some(*key))
    ) && matches!(
        receiver.ty(),
        Type::Class { id, .. } if code.this_class.as_deref() == Some(id.internal_name().as_str())
    )
}

pub(super) fn object_field_receiver<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    receiver: &Expr<'a>,
) -> Result<(), String> {
    if symbol.visibility == kt_front::symbols::Visibility::Private {
        return Ok(());
    }
    if is_own_lambda_receiver(code, receiver) && code.this_slot.is_some() && !code.foreign_this {
        return Ok(());
    }
    let own_this = match receiver {
        Expr::This {
            target: kt_front::fir::ThisTarget::Class(class),
            ..
        }
        | Expr::Object {
            class,
            implicit: true,
            companion_of: None,
            ..
        } => code.this_class.as_deref() == Some(class.internal_name().as_str()),
        _ => false,
    };
    // In an inlined lambda's body (receiver-less inline call) the object's `this` is its singleton
    // (see `load_this`), so the receiver is computed and popped even inside the object's own method.
    // Derived from kotlinc output (fixture `objlam15u41ja`: `require(..) { "$now" }` in an object is
    // `getstatic INSTANCE; pop; getstatic now`). An extension's receiver temporary (`run { .. }` on
    // `this`) is read from its local as before.
    let in_lambda = !code.marker_scope.is_empty()
        && code.inline_this.is_none()
        && code.inline_receivers.is_empty();
    if own_this && code.this_slot.is_some() && !code.foreign_this && !in_lambda {
        return Ok(());
    }
    let pushed = expression(code, facades, receiver)?;
    discard(code, &pushed);
    Ok(())
}

/// An assignment to a `var` of a source class: inside the class (on its `this`) the field is stored
/// directly; any other value of the class goes through its setter, as kotlinc does.
/// The receiver of an assignment to a member of its own class: an implicit `this` inside a lambda
/// with a receiver (`apply { f = 2 }`) is the lambda's receiver, which is loaded from its own slot;
/// any other `this` is the method's (derived from kotlinc output: `aload_2; iconst_2; putfield`).
pub(super) fn load_setter_receiver<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    owner: &ClassId,
) -> Result<(), String> {
    if let Expr::This {
        target: kt_front::fir::ThisTarget::Receiver(_),
        ..
    } = receiver
    {
        expression(code, facades, receiver)?;
        return Ok(());
    }
    load_this(code, owner)?;
    Ok(())
}

pub(super) fn set_source_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    owner: &ClassId,
    dispatch: Option<&Expr<'a>>,
    value: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    let receiver =
        dispatch.ok_or_else(|| format!("the property {} needs a receiver", symbol.name))?;
    let descriptor = descriptor(&symbol.ty)?;
    let owner_name = owner.internal_name();
    let inside = matches!(receiver, Expr::This { .. })
        && code.this_class.as_deref() == Some(owner_name.as_str());
    // An object's own code with no receiver written (`n = 3`) is inside it too (fixture `objset15r19k`).
    let in_object =
        is_object_class(&owner_name) && code.this_class.as_deref() == Some(owner_name.as_str());
    // A property with a custom setter is assigned through the setter, from inside its class too; a
    // private one is called without virtual dispatch (`invokespecial`, fixture `setbody15r19j`).
    // A `lateinit` property is assigned through its setter from inside its class too (fixture `lateinit15r19m`).
    // A private `lateinit` property has no setter: its field is assigned directly (fixture `lateinit15r19q_a`).
    let lateinit_setter =
        symbol.is_lateinit && symbol.visibility != kt_front::symbols::Visibility::Private;
    // A delegated property has no field to store: its setter, which calls the delegate, is called from
    // inside its class too (derived from kotlinc output, fixture `delegprop15r44a1a`: `n = 5` is `setN(5)`).
    let delegated = symbol
        .declaration
        .is_some_and(|declaration| declaration.delegate.is_some());
    // A companion's own `private` delegated property is assigned by its private setter from inside the companion,
    // with `invokespecial` and no `access$` (derived from kotlinc output, probe `comppriv15r44a1a2c9`: `bump` is
    // `aload_0; aload_0; invokespecial getY; iconst_1; iadd; invokespecial setY`).
    // A public delegated property with a `private set` is the same: its private setter is called with `invokespecial`
    // (derived from kotlinc output, probe `compset15r44a1a5a3`).
    let companion_private_delegate = delegated
        && (symbol.visibility == kt_front::symbols::Visibility::Private || private_setter(symbol))
        && code.this_class.as_deref() == Some(owner_name.as_str())
        && facades.companion_of(&owner_name).is_some();
    // A companion's own store through its private setter, a custom one of a private `var` or of a `private set` with a body,
    // is the same `invokespecial` (derived from kotlinc output, probe `a` of row 15r44a5a1: `n = 5` is `aload_0; iconst_5;
    // invokespecial setN`).
    let companion_private_custom = has_custom_setter(symbol)
        && (symbol.visibility == kt_front::symbols::Visibility::Private || private_setter(symbol))
        && code.this_class.as_deref() == Some(owner_name.as_str())
        && facades.companion_of(&owner_name).is_some();
    // An abstract `var` has no field: it is assigned through its setter, a virtual call on the receiver, from
    // the declaring class too (derived from kotlinc output, fixture `absval15h246a`: `step = 5` in `reset` is
    // `aload_0; iconst_5; invokevirtual setStep(I)V`).
    if symbol.modality == kt_front::symbols::Modality::Abstract {
        expression(code, facades, receiver)?;
        let pushed = expression(code, facades, value)?;
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        // The setter is called on the receiver's class (`invokevirtual B.setY` for `y = x + 1` in `B`, fixture `absval15h246a`, `both`).
        let named = receiver_class(receiver).map_or(owner_name, |class| class.internal_name());
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            named,
            setter_name(&symbol.name),
            format!("({descriptor})V"),
            false,
        ));
        return Ok(());
    }
    // A private property's custom setter, stored from a lambda of an inner class that captured the outer `this`, is not
    // called with `invokespecial` from the lambda's class: `this_class` is the outer class there, but the lambda is
    // another class, so it goes through the owner's `access$setX` below (derived from kotlinc output, probe `pf4` of row
    // 15h246d2: `total = a` in a lambda of `A` is `invokestatic Bank.access$setTotal`).
    let inside_custom = inside
        && !(code.foreign_this && symbol.visibility == kt_front::symbols::Visibility::Private);
    if (has_custom_setter(symbol) || lateinit_setter || delegated)
        && (inside_custom || in_object || companion_private_delegate || companion_private_custom)
    {
        load_setter_receiver(code, facades, receiver, owner)?;
        let pushed = expression(code, facades, value)?;
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        let private =
            symbol.visibility == kt_front::symbols::Visibility::Private || private_setter(symbol);
        code.insn(Insn::Method(
            if private {
                op::INVOKESPECIAL
            } else {
                op::INVOKEVIRTUAL
            },
            owner_name,
            module_setter_accessor(symbol, setter_name(&symbol.name), facades),
            format!("({descriptor})V"),
            false,
        ));
        return Ok(());
    }
    // A companion's private `var` with a custom setter, or a `private set` with a body, stored from another class (the
    // outer class) is written by the companion's synthetic `access$setN(LCompanion;D)V`, which calls the private setter
    // with `invokespecial` (derived from kotlinc output, probe `a` of row 15r44a5a1: `Companion.n = 9` is `getstatic
    // Companion; bipush 9; invokestatic Outer$Companion.access$setN`). Upstream source not fetched.
    let companion_private_setter = has_custom_setter(symbol)
        && !delegated
        && (symbol.visibility == kt_front::symbols::Visibility::Private || private_setter(symbol))
        && code.this_class.as_deref() != Some(owner_name.as_str())
        && facades
            .companion_of(&owner_name)
            .is_some_and(|(outer, _)| !facades.is_interface(&outer));
    if companion_private_setter {
        expression(code, facades, receiver)?;
        let setter = module_setter_accessor(symbol, setter_name(&symbol.name), facades);
        facades.request_member_at(
            &owner_name,
            crate::access::Synthetic::Call {
                name: setter.clone(),
                descriptor: format!("({descriptor})V"),
                names: vec![setter_value_name(symbol)],
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        let pushed = expression(code, facades, value)?;
        let pushed = box_for_field(code, pushed, &descriptor);
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner_name.clone(),
            crate::access::call_accessor(&setter),
            format!("(L{owner_name};{descriptor})V"),
            false,
        ));
        return Ok(());
    }
    // The companion of an interface owns its field: its own code stores it with `putstatic`, with no receiver
    // (derived from kotlinc output, probe `e`-based fixture `compiface15r44a5e`).
    // A `Delegates` property of this companion has no field: it is assigned through its setter (probe
    // `sweep s15r44a1a2c6`: `y = y + 1` in `bump` is `aload_0; ...; invokevirtual setY`).
    if !has_custom_setter(symbol)
        && !is_jvm_field(symbol)
        && !delegated
        && code.this_class.as_deref() == Some(owner_name.as_str())
        && facades
            .companion_of(&owner_name)
            .is_some_and(|(outer, _)| facades.is_interface(&outer))
        && !private_setter(symbol)
    {
        let pushed = expression(code, facades, value)?;
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        code.insn(Insn::Field(
            op::PUTSTATIC,
            owner_name,
            symbol.name.clone(),
            descriptor,
        ));
        return Ok(());
    }
    // A companion's `private set` is stored by the outer class's `access$setX$cp` from the companion, with no
    // receiver (derived from kotlinc output, probe `a`: `p = 5` is `iconst_5; invokestatic access$setP$cp`).
    if private_setter(symbol)
        && !has_custom_setter(symbol)
        && (inside || code.this_class.as_deref() == Some(owner_name.as_str()))
        && let Some((outer, _)) = facades.companion_of(&owner_name)
        && !facades.is_interface(&outer)
    {
        let pushed = expression(code, facades, value)?;
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        facades.request_member_at(
            &outer,
            crate::access::Synthetic::CompanionFieldSet {
                field: symbol.name.clone(),
                descriptor: descriptor.clone(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            outer.clone(),
            crate::access::companion_field_setter_accessor(&symbol.name),
            format!("({descriptor})V"),
            false,
        ));
        return Ok(());
    }
    // The backing field of an object's property is static: code of the object (its methods and the
    // lambdas they hold) stores it with `putstatic`, after the receiver's discarded value. An inline
    // function keeps the setter.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmPropertiesLowering.kt:isDefaultAccessorForCompanionPropertyBackingFieldOnCurrentClass, substituteSetter
    // A `@JvmField` var of an object is a static field that any code stores with `putstatic`, after the receiver is
    // evaluated and popped (derived from kotlinc output, probe `d`: `getstatic INSTANCE; pop; iconst_2; putstatic n`).
    if is_object_class(&owner_name)
        && !code.public_inline
        && !code.foreign_this
        && (inside
            || is_jvm_field(symbol)
            || code.this_class.as_deref() == Some(owner_name.as_str())
            || code.this_class.is_none() && code.owner == owner_name)
    {
        object_field_receiver(code, facades, symbol, receiver)?;
        let pushed = expression(code, facades, value)?;
        let pushed = box_for_field(code, pushed, &descriptor);
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        code.insn(Insn::Field(
            op::PUTSTATIC,
            owner_name,
            symbol.name.clone(),
            descriptor,
        ));
        return Ok(());
    }
    // Inside its class, only a property that is not open is stored to its field. An `open` or `override`
    // property (also in a final class) is assigned through its setter, which kotlinc calls. Derived from kotlinc
    // output (fixture `overridesetter15u41g1`: `ov = ov + 1` in `open class` is `invokevirtual setOv`; `override
    // var granted` in `final class User` is `invokevirtual setGranted`; a final `var plain` in an open class is
    // `putfield`). Same rule as the read path above. Upstream source not fetched.
    // A companion's `var` has no field in the companion: its static field lives in the outer class, so a store on the
    // companion's own `this` (also the receiver of `run { n = 3 }` inside the companion) goes through the companion
    // branch below (`invokevirtual setN`, derived from kotlinc output, probe `c2` of row 15r44c8b; a `putfield` on the
    // companion failed with `NoSuchFieldError`).
    // A private field stored from a lambda of an inner class that captured the outer `this` is not a `putfield` of the
    // lambda's method: it goes through the owner's `access$setX$p` below (derived from kotlinc output, probe `pd` of row 15h246d).
    let direct_store = inside
        && !(code.foreign_this
            && (symbol.visibility == kt_front::symbols::Visibility::Private
                || private_setter(symbol)))
        && facades.companion_of(&owner_name).is_none()
        && symbol.modality != kt_front::symbols::Modality::Open
        && !symbol
            .declaration
            .is_some_and(|d| d.modifiers.has("override"))
        && !symbol
            .constructor_parameter
            .is_some_and(|p| p.modifiers.has("override"));
    // A `@JvmField` property of a class (not a companion or an object) is a public field with no setter: any code
    // stores it with `putfield` after the receiver and the value (derived from kotlinc output, probe `a`:
    // `c.limit = 5` is `aload_0; iconst_5; putfield limit`).
    let jvm_field_member = is_jvm_field(symbol)
        && !is_object_class(&owner_name)
        && facades.companion_of(&owner_name).is_none();
    if direct_store || jvm_field_member {
        // From other code the receiver is an expression (`c`, `make()`), not the method's `this`.
        if jvm_field_member && !inside {
            expression(code, facades, receiver)?;
        } else {
            load_setter_receiver(code, facades, receiver, owner)?;
        }
        let pushed = expression(code, facades, value)?;
        let pushed = box_for_field(code, pushed, &descriptor);
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        mark_store_line(code, value, line);
        code.insn(Insn::Field(
            op::PUTFIELD,
            owner_name,
            symbol.name.clone(),
            descriptor,
        ));
        return Ok(());
    }
    // A companion's `var` is a static field of its outer class (row 15r44a5): the outer class's own code
    // stores it with `putstatic` (the companion is not loaded); a private one is stored by the outer class's
    // static setter `access$setX$cp` from the companion. Any other store calls the companion's setter.
    // A custom setter is called from the outer class too (`Companion.setN(v)`, probe `compset15r44a5a`).
    // A user-delegated companion `var` has no static field of the outer class (its field is `n$delegate`): the outer
    // class's store calls the companion's setter `Companion.setN$main(v)` (derived from kotlinc output, fixture
    // `deleg15r44a1a6a`: `getstatic Companion; getstatic Companion; getN$main; iconst_2; iadd; setN$main`).
    if let Some((outer, _)) = facades.companion_of(&owner_name)
        && !facades.is_interface(&outer)
        && !delegated
        && (code.owner == outer && !has_custom_setter(symbol)
            || symbol.visibility == kt_front::symbols::Visibility::Private
            || is_jvm_field(symbol))
    {
        // A `@JvmField` companion property is a public static field: the outer class's code and other code
        // store it with `putstatic` (other code after the companion receiver is popped, as kotlinc does).
        let field_store = code.owner == outer || is_jvm_field(symbol);
        // Inside the companion the receiver is not loaded (`getstatic`/`putstatic` alone, probe `p16`).
        let in_companion = code.this_class.as_deref() == Some(owner_name.as_str());
        // A value receiver (a call or a property read, `make().raw += 2`) is evaluated and popped first from any code,
        // the outer class's and the companion's included (derived from kotlinc output, probes `b` and `e`: `make();
        // pop; getstatic raw; iconst_2; iadd; putstatic raw`).
        let value_receiver = matches!(receiver, Expr::Call { .. } | Expr::GetProperty { .. });
        if is_jvm_field(symbol) && (code.owner != outer && !in_companion || value_receiver) {
            expression(code, facades, receiver)?;
            code.op(op::POP);
        }
        let direct = field_store;
        if !direct {
            facades.request_member_at(
                &outer,
                crate::access::Synthetic::CompanionFieldSet {
                    field: symbol.name.clone(),
                    descriptor: descriptor.clone(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
        }
        let pushed = expression(code, facades, value)?;
        let pushed = box_for_field(code, pushed, &descriptor);
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        if direct {
            code.insn(Insn::Field(
                op::PUTSTATIC,
                outer.clone(),
                symbol.name.clone(),
                descriptor,
            ));
        } else {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                outer.clone(),
                crate::access::companion_field_setter_accessor(&symbol.name),
                format!("({descriptor})V"),
                false,
            ));
        }
        return Ok(());
    }
    // A public `var` with a `private set` is stored from another class through the owner's accessor as well, since its
    // setter is private: with a body, `access$setX(LOwner;D)V` calls the private setter (probe `pf8` of row 15h246d2:
    // `total = a` is `invokestatic Bank.access$setTotal`); without one, `access$setX$p` does the `putfield` (probe `pf11`:
    // `access$setTotal$p(LBank;I)V` is `aload_0; iload_1; putfield total`).
    let private_setter_store = symbol.visibility != kt_front::symbols::Visibility::Private
        && private_setter(symbol)
        && !delegated;
    if symbol.visibility == kt_front::symbols::Visibility::Private || private_setter_store {
        // A private `var` of a class, stored from another class (an inner or nested class's `balance = a` on its outer
        // class's private field) is written by the owner's static setter `access$setBalance$p(LBank;J)V`, which does the
        // `putfield` (derived from kotlinc output, probe `pa` of row 15h246d: `set(a)` is `aload_0; getfield this$0;
        // lload_1; invokestatic Bank.access$setBalance$p`; `add(a)` is `aload_0; getfield this$0` twice around
        // `access$getBalance$p`). The setter is requested before the value, as kotlinc's lowering visits the setter call
        // first (`count += 2` asks for `access$setCount$p` before `access$getCount$p`). Derived from kotlinc output,
        // probes `pa` and `pc`. Upstream source not fetched.
        let plain_owner = !is_object_class(&owner_name)
            && facades.companion_of(&owner_name).is_none()
            && (code.this_class.as_deref() != Some(owner_name.as_str()) || code.foreign_this);
        if !plain_owner || delegated {
            return Err(format!(
                "assigning the private property {} of another class is not lowered yet",
                symbol.name
            ));
        }
        if has_custom_setter(symbol) {
            // A private `var` with a custom setter, stored from another class, is written by the owner's static
            // `access$setTotal(LOwner;I)V`, which calls the private setter `setTotal(I)V` with `invokespecial`; the field
            // is not stored directly. The setter is requested before the receiver and the value, as the field store is.
            // Derived from kotlinc output, probe `pf1` of row 15h246d2: `access$setTotal` is `aload_0; iload_1;
            // invokespecial setTotal:(I)V; return`, with the parameter named `value`. Upstream source not fetched.
            let setter = setter_name(&symbol.name);
            facades.request_member_at(
                &owner_name,
                crate::access::Synthetic::Call {
                    name: setter.clone(),
                    descriptor: format!("({descriptor})V"),
                    names: vec![setter_value_name(symbol)],
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            let pushed_receiver = expression(code, facades, receiver)?;
            if pushed_receiver == OBJECT_DESCRIPTOR
                && (is_erased_property(receiver) || is_erased_call(receiver))
            {
                checkcast_parameter(code, receiver, &pushed_receiver, &receiver.ty())?;
            }
            let pushed = expression(code, facades, value)?;
            let pushed = box_for_field(code, pushed, &descriptor);
            checkcast_parameter(code, value, &pushed, &symbol.ty)?;
            mark_store_line(code, value, line);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                owner_name.clone(),
                crate::access::call_accessor(&setter),
                format!("(L{owner_name};{descriptor})V"),
                false,
            ));
            return Ok(());
        }
        facades.request_member_at(
            &owner_name,
            crate::access::Synthetic::FieldSet {
                field: symbol.name.clone(),
                descriptor: descriptor.clone(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        let pushed_receiver = expression(code, facades, receiver)?;
        if pushed_receiver == OBJECT_DESCRIPTOR
            && (is_erased_property(receiver) || is_erased_call(receiver))
        {
            checkcast_parameter(code, receiver, &pushed_receiver, &receiver.ty())?;
        }
        let pushed = expression(code, facades, value)?;
        let pushed = box_for_field(code, pushed, &descriptor);
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        mark_store_line(code, value, line);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner_name.clone(),
            crate::access::field_setter_accessor(&symbol.name),
            format!("(L{owner_name};{descriptor})V"),
            false,
        ));
        return Ok(());
    }
    let pushed_receiver = expression(code, facades, receiver)?;
    // An erased receiver (`getValue` of a `Box<Box<Int>>`) is cast to its class before the setter: `getValue; checkcast
    // Box; <value>; setValue` (derived from kotlinc output, probe `p20`; row 15u36i2).
    if pushed_receiver == OBJECT_DESCRIPTOR
        && (is_erased_property(receiver) || is_erased_call(receiver))
    {
        checkcast_parameter(code, receiver, &pushed_receiver, &receiver.ty())?;
    }
    // A primitive stored into a reference-typed property (`b.value = 5` of a `Box<Int>`, where the setter takes the
    // erased `T`) is boxed first (derived from kotlinc output, probes `p20` and `p23`; row 15u36i2).
    let mut pushed = expression(code, facades, value)?;
    if !pushed.starts_with('L') && descriptor.starts_with('L') {
        pushed = crate::lambda::box_value(code, &pushed);
    }
    checkcast_parameter(code, value, &pushed, &symbol.ty)?;
    // The setter is called on the receiver's class, as the getter is (`Ledger.setCount` for `ledger.count = 10`
    // where `Ledger : Counter`). An interface's `var` on an interface receiver is called through the interface.
    // Derived from kotlinc output (sweep `s15u46bcb`: `invokevirtual Ledger.setCount`, not `invokeinterface
    // Counter.setCount`). Upstream source not fetched.
    let accessor_owner = receiver_class(receiver).unwrap_or_else(|| owner.clone());
    let owner_name = accessor_owner.internal_name();
    let interface = owner_is_interface(facades, &accessor_owner);
    // An `internal` property of a source class has its setter mangled with the module name, as its getter is
    // (`code.rs`, the getter call; derived from kotlinc output, probe `b1`: `Outer$Companion.setQ$main`).
    let mut setter = setter_name(&symbol.name);
    if matches!(symbol.origin, Origin::Source { .. }) && setter_module_mangled(symbol) {
        setter = format!("{setter}${}", facades.module_suffix());
    }
    code.insn(Insn::Method(
        if interface {
            op::INVOKEINTERFACE
        } else {
            op::INVOKEVIRTUAL
        },
        owner_name,
        setter,
        format!("({descriptor})V"),
        interface,
    ));
    Ok(())
}

/// The name of a custom setter's parameter (`v` in `set(v) { ... }`), `value` when it has none: the name of the
/// parameter of the setter's synthetic accessor (`access$setN`, its local variable table).
pub(super) fn setter_value_name(symbol: &kt_front::symbols::PropertySymbol<'_>) -> String {
    symbol
        .declaration
        .and_then(|declaration| declaration.setter.as_ref())
        .and_then(|setter| setter.parameter.as_ref())
        .map_or_else(|| "value".to_owned(), |parameter| parameter.name.clone())
}

/// A primitive stored into a reference-typed field (`c.x = 5` of a `@JvmField var x: Int?`) is boxed first, as the
/// setter path does: kotlinc writes `iconst_5; invokestatic Integer.valueOf; putfield x` (derived from kotlinc output,
/// probe `p7` of row 15r44a5g1b1b2). A primitive left on the stack would fail verification.
fn box_for_field(code: &mut Code<'_>, pushed: String, descriptor: &str) -> String {
    if !pushed.starts_with('L') && !pushed.starts_with('[') && descriptor.starts_with('L') {
        crate::lambda::box_value(code, &pushed)
    } else {
        pushed
    }
}
