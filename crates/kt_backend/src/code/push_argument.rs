use super::*;

/// Whether a source class of the module implements `kotlin.CharSequence` through its supertypes (`class`
/// is its JVM name).
pub(crate) fn implements_char_sequence(facades: &Module<'_>, class: &str) -> bool {
    implements_builtin(facades, class, "kotlin/CharSequence")
}

/// Whether a source class of the module is a collection or a map through its supertypes: it extends a
/// built-in collection class (`AbstractList`, `AbstractSet`, `AbstractMap`, ...) or implements one of
/// the collection interfaces (`class` is its JVM name). The built-in classes are not in the module's
/// hierarchy, so their names are checked.
pub(crate) fn implements_collection(facades: &Module<'_>, class: &str) -> bool {
    const COLLECTIONS: &[&str] = &[
        "kotlin/collections/Collection",
        "kotlin/collections/MutableCollection",
        "kotlin/collections/List",
        "kotlin/collections/MutableList",
        "kotlin/collections/Set",
        "kotlin/collections/MutableSet",
        "kotlin/collections/Map",
        "kotlin/collections/MutableMap",
        "kotlin/collections/AbstractCollection",
        "kotlin/collections/AbstractList",
        "kotlin/collections/AbstractSet",
        "kotlin/collections/AbstractMap",
        "kotlin/collections/AbstractMutableList",
        "kotlin/collections/AbstractMutableCollection",
        "kotlin/collections/AbstractMutableSet",
        "kotlin/collections/AbstractMutableMap",
    ];
    COLLECTIONS
        .iter()
        .any(|builtin| implements_builtin(facades, class, builtin))
}

/// Whether a source class of the module is a map through its supertypes (`class` is its JVM name), as
/// `implements_collection` checks for collections.
pub(crate) fn implements_map(facades: &Module<'_>, class: &str) -> bool {
    const MAPS: &[&str] = &[
        "kotlin/collections/Map",
        "kotlin/collections/MutableMap",
        "kotlin/collections/AbstractMap",
        "kotlin/collections/AbstractMutableMap",
    ];
    MAPS.iter()
        .any(|builtin| implements_builtin(facades, class, builtin))
}

/// Whether a source class of the module extends `kotlin.Number` through its supertypes (`class` is its JVM name).
pub(crate) fn implements_number(facades: &Module<'_>, class: &str) -> bool {
    implements_builtin(facades, class, "kotlin/Number")
}

/// The Java `Number` conversion that a `Number` member of Kotlin name `name` is on the JVM: `toInt()I` is
/// `intValue()I` (the others alike), and its descriptor. Derived from kotlinc output (probe `15u42a6b3a` p).
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/SpecialGenericSignatures.kt:SIGNATURE_TO_JVM_REPRESENTATION_NAME
pub(crate) fn number_value_method(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "toInt" => ("intValue", "()I"),
        "toLong" => ("longValue", "()J"),
        "toFloat" => ("floatValue", "()F"),
        "toDouble" => ("doubleValue", "()D"),
        "toByte" => ("byteValue", "()B"),
        "toShort" => ("shortValue", "()S"),
        _ => return None,
    })
}

/// Whether a source class of the module has `builtin` (a JVM name) among its supertypes, transitively.
pub(super) fn implements_builtin(facades: &Module<'_>, class: &str, builtin: &str) -> bool {
    let mut pending = vec![class.to_owned()];
    while let Some(current) = pending.pop() {
        if current == builtin {
            return true;
        }
        for supertype in facades.direct_supertypes(&current).unwrap_or(&[]) {
            if let Type::Class { id, .. } = supertype {
                pending.push(id.internal_name());
            }
        }
    }
    false
}

/// The JVM method of a built-in collection property that is not named by its getter.
pub(super) fn special_builtin_getter(class: &ClassId, name: &str) -> Option<&'static str> {
    // The size of an atomic array is the JDK's `length()`.
    // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/SpecialGenericSignatures.kt (the atomics of its JVM builtins)
    if name == "size"
        && matches!(
            class.internal_name().as_str(),
            "kotlin/concurrent/atomics/AtomicIntArray"
                | "kotlin/concurrent/atomics/AtomicLongArray"
                | "kotlin/concurrent/atomics/AtomicArray"
        )
    {
        return Some("length");
    }
    if !matches!(
        class.internal_name().as_str(),
        "kotlin/collections/Map" | "kotlin/collections/MutableMap"
    ) {
        return None;
    }
    match name {
        "keys" => Some("keySet"),
        "values" => Some("values"),
        "entries" => Some("entrySet"),
        _ => None,
    }
}

/// The JVM name of the getter of a property: `get` and the name with a capital first letter.
/// The JVM name of a property's setter: `setX`.
pub fn setter_name(property: &str) -> String {
    // `setOn` for `isOn`: the setter drops the `is` prefix (`JvmAbi.setterName`, commit 9180ce6a).
    if let Some(rest) = property
        .strip_prefix("is")
        .filter(|_| crate::mangle::starts_with_is_prefix(property))
    {
        return format!("set{rest}");
    }
    let mut chars = property.chars();
    match chars.next() {
        Some(first) => format!("set{}{}", first.to_uppercase(), chars.as_str()),
        None => "set".to_owned(),
    }
}

/// The visibility of a `var`'s setter when it is written with one (`private set`, `protected set`); None for
/// a setter with the property's visibility or none. The setter's visibility is its own, not the property's.
/// Derived from kotlinc output (fixture `cvar15r19f`: `Box` has no `setSize`; `privset15r19g`: `protected
/// set` is a `protected final setProt`).
pub fn setter_visibility(
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> Option<kt_front::symbols::Visibility> {
    if !property.is_var {
        return None;
    }
    let modifiers = &property.declaration?.setter.as_ref()?.modifiers;
    if modifiers.has("private") {
        Some(kt_front::symbols::Visibility::Private)
    } else if modifiers.has("protected") {
        Some(kt_front::symbols::Visibility::Protected)
    } else {
        None
    }
}

/// The visibility of a `var`'s setter as written: any explicit modifier (`public set`, `internal set`, `protected set`,
/// `private set`), None for a setter without one. Derived from kotlinc output (probes `intset15r19i1`: `internal set`
/// on a public `var` is `setX$main` with `value` and setter flags `0x40`).
pub fn explicit_setter_visibility(
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> Option<kt_front::symbols::Visibility> {
    if !property.is_var {
        return None;
    }
    let modifiers = &property.declaration?.setter.as_ref()?.modifiers;
    if modifiers.has("private") {
        Some(kt_front::symbols::Visibility::Private)
    } else if modifiers.has("protected") {
        Some(kt_front::symbols::Visibility::Protected)
    } else if modifiers.has("internal") {
        Some(kt_front::symbols::Visibility::Internal)
    } else if modifiers.has("public") {
        Some(kt_front::symbols::Visibility::Public)
    } else {
        None
    }
}

/// The line of a default setter (no body) that is written with a visibility modifier other than `private`
/// (`public set`, `internal set`, `protected set`): kotlinc maps its store to the setter's own line, not the
/// property's. A setter without a modifier, or a `private` one (no method), keeps `line`. Derived from kotlinc
/// output (probes `p1`, `p2`: `public set` on line 8 of `B2` gives `line 8: 0` in `setX`, `internal set` gives
/// the setter's line 3 in `B1`, `protected set` of `Base` gives line 6 in `setProt`).
pub fn default_setter_line(property: &kt_front::symbols::PropertySymbol<'_>, line: u32) -> u32 {
    if !property.is_var {
        return line;
    }
    match property
        .declaration
        .and_then(|declaration| declaration.setter.as_ref())
    {
        Some(setter)
            if setter.body.is_none()
                && ["public", "internal", "protected"]
                    .iter()
                    .any(|keyword| setter.modifiers.has(keyword)) =>
        {
            setter.line
        }
        _ => line,
    }
}

/// The line of a default getter (no body) written with its own `public`, `internal` or `protected` modifier, which
/// is the property's visibility: kotlinc puts it on the getter's line (`protected get` on line 3 gives `line 3: 0` in
/// `getX`; derived from kotlinc output, fixture `getvis15r19i2`). Its flags are the default's: no getter flags.
pub fn default_getter_line(property: &kt_front::symbols::PropertySymbol<'_>, line: u32) -> u32 {
    match property
        .declaration
        .and_then(|declaration| declaration.getter.as_ref())
    {
        Some(getter)
            if getter.body.is_none()
                && ["public", "internal", "protected"]
                    .iter()
                    .any(|keyword| getter.modifiers.has(keyword)) =>
        {
            getter.line
        }
        _ => line,
    }
}

/// Whether a property's setter is `private`: kotlinc writes no setter method for it, and the property's
/// reference is read-only (fixture `cvar15r19f`).
pub fn private_setter(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    setter_visibility(property) == Some(kt_front::symbols::Visibility::Private)
}

/// Whether a function is `@PublishedApi` (no use-site target). kotlinc does not mangle the name of a
/// `@PublishedApi internal` member: it is public in the class file (derived from kotlinc output, fixture
/// `publishedapi15u37i9`).
pub fn function_published_api(function: &FunctionSymbol<'_>) -> bool {
    function.declaration.is_some_and(|declaration| {
        declaration.modifiers.annotations.iter().any(|annotation| {
            annotation.target.is_none() && annotation.simple_name() == Some("PublishedApi")
        })
    })
}

/// Whether a property is `@PublishedApi` (no use-site target), see `function_published_api`.
pub fn property_published_api(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property.declaration.is_some_and(|declaration| {
        declaration.modifiers.annotations.iter().any(|annotation| {
            annotation.target.is_none() && annotation.simple_name() == Some("PublishedApi")
        })
    })
}

/// Whether an accessor of a property carries the module name: an `internal` one does, unless it is
/// `@PublishedApi` (`getListeners`, `setCount`; derived from kotlinc output, fixture `publishedapi15u37i9`).
pub fn module_mangled(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property.visibility == kt_front::symbols::Visibility::Internal
        && !property_published_api(property)
}

/// Whether a property's setter carries the module name: the setter's own visibility decides, so `internal set` on a
/// public `var` is mangled (`setX$main`), and the getter of that property is not (`getX`). A setter without a modifier
/// takes the property's visibility. Derived from kotlinc output, fixture `intset15r19i1`. `@PublishedApi` as in
/// `module_mangled`.
pub fn setter_module_mangled(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    explicit_setter_visibility(property).unwrap_or(property.visibility)
        == kt_front::symbols::Visibility::Internal
        && !property_published_api(property)
}

/// The name of a property's accessor as a call of a source class names it: an `internal` one carries the module
/// name (`getQ$main`), as the accessors of the companion do (derived from kotlinc output, probe `b1`).
pub fn module_accessor(
    symbol: &kt_front::symbols::PropertySymbol<'_>,
    accessor: String,
    facades: &Module<'_>,
) -> String {
    if matches!(symbol.origin, Origin::Source { .. }) && module_mangled(symbol) {
        format!("{accessor}${}", facades.module_suffix())
    } else {
        accessor
    }
}

/// The setter's name as a call of a source class names it (`module_accessor` for the setter, see
/// `setter_module_mangled`).
pub fn module_setter_accessor(
    symbol: &kt_front::symbols::PropertySymbol<'_>,
    setter: String,
    facades: &Module<'_>,
) -> String {
    if matches!(symbol.origin, Origin::Source { .. }) && setter_module_mangled(symbol) {
        format!("{setter}${}", facades.module_suffix())
    } else {
        setter
    }
}

pub fn getter_name(property: &str) -> String {
    let mut chars = property.chars();
    match chars.next() {
        _ if crate::mangle::starts_with_is_prefix(property) => property.to_owned(),
        Some(first) => format!("get{}{}", first.to_uppercase(), chars.as_str()),
        None => "get".to_owned(),
    }
}

/// The type of a parameter without its platform flexibility (`K!` of a Java generic is `K`).
pub(super) fn parameter_bound(ty: &Type) -> &Type {
    if let Type::Flexible(lower, _) = ty {
        parameter_bound(lower)
    } else {
        ty
    }
}

/// Pushes one argument for the parameter at `index` of a function, as a call passes it. Returns
/// whether the argument is a default, whose placeholder is passed with its bit set in the mask.
pub fn push_argument<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    index: usize,
    argument: &Argument<'a>,
) -> Result<bool, String> {
    let unboxed_inline = std::mem::take(&mut code.inline_unboxed_argument);
    // The raw marker of an enclosing argument (`id(l.get(0))`: the marker of `get` is set while its own argument `0`
    // is pushed) is restored at the end: the nested argument's reset must not clear it before the outer call checks it.
    let outer_raw = code.raw_generic_argument;
    let value = match argument {
        Argument::Value(value) => value,
        Argument::Default => {
            let parameter = function
                .params
                .get(index)
                .ok_or_else(|| format!("{}: a default argument has no parameter", function.name))?;
            placeholder(code, &descriptor(&parameter.ty)?)?;
            return Ok(true);
        }
        Argument::Vararg(elements, element) => {
            code.vararg_argument = true;
            vararg_array(code, facades, function, elements, element.as_ref())?;
            return Ok(false);
        }
    };
    // A nullable value class of the module smart cast to its class and given to an `Object` parameter of a library
    // method (`discounts[sku]` of a `HashMap<Sku, Pct>` with `sku: Sku?`): the operand is the underlying value, and
    // kotlinc boxes it with `box-impl` before the call (`aload; box-impl; invokevirtual HashMap.get`; derived from
    // kotlinc output, probe `p5`, row 15u39e10i9d).
    let smart_cast_module = match value {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } if matches!(operand.ty(), Type::Class { nullable: true, .. })
            && is_module_value_class(&operand.ty())
            && !matches!(function.origin, Origin::Source { .. })
            && function.params.get(index).is_some_and(|parameter| {
                parameter_descriptor(parameter).as_deref() == Ok(OBJECT_DESCRIPTOR)
            }) =>
        {
            Some(operand.ty())
        }
        _ => None,
    };
    // A smart cast passed on as its declared type needs no cast: the operand is passed.
    let value = match value {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } => &**operand,
        other => other,
    };
    // A value class value given to a parameter of another class type (`takeAny(Label("p"))` with `Any?`) is boxed by
    // kotlinc (`box-impl`), which is not lowered yet (row 15u40f). Library parameters are left as they are.
    if matches!(function.origin, Origin::Source { .. })
        && is_any_value_class(&value.ty())
        && !is_primitive_value_class(&value.ty())
        && !is_array_value_class(&value.ty())
        && !is_non_null_result(&value.ty())
        && function.params.get(index).is_some_and(|parameter| {
            matches!(&parameter.ty, Type::Class { id, .. } if value_class_underlying(id).is_none())
                && !descriptor(&parameter.ty)
                    .is_ok_and(|wanted| value_boxed_as(&value.ty(), &wanted))
        })
    {
        return Err(format!(
            "{}: a value class given to a parameter of another class type is not boxed yet (row 15u40f)",
            function.name
        ));
    }
    // A callable reference of a Kotlin function type given to a Java functional interface is passed as the
    // `FunctionN` it is, cast to the interface (`m.merge(k, 1, Integer::sum)`), which is not lowered yet (row 15s4i16).
    if let Some(parameter) = function.params.get(index)
        && (matches!(value, Expr::CallableReference { sam: None, .. })
            || matches!(value, Expr::Lambda(lambda) if lambda.from_reference))
        && value
            .ty()
            .class_id()
            .is_some_and(|id| id.package.starts_with("kotlin"))
        && descriptor(&parameter.ty).is_ok_and(|d| d.starts_with("Ljava/"))
    {
        return Err(format!(
            "a callable reference given to the Java interface of {} is not lowered yet (row 15s4i16)",
            function.name
        ));
    }
    // A function value that is not a lambda or a reference (a local `val f: (Int, Int) -> Int`) given to a Java
    // functional interface is a SAM conversion of the value, which is not lowered yet: it was checkcast to the
    // interface (a `ClassCastException` at run time).
    if let Some(parameter) = function.params.get(index)
        && !matches!(value, Expr::Lambda(_))
        && crate::lambda::is_function_type(&value.ty())
        && descriptor(&parameter.ty)
            .is_ok_and(|d| d.starts_with("Ljava/") && d != OBJECT_DESCRIPTOR)
    {
        return Err(format!(
            "a function value given to the Java interface method {} is not lowered yet (row 15s4i16h)",
            function.name
        ));
    }
    let check_slots = function
        .params
        .get(index)
        .and_then(|parameter| reserve_platform_check(code, value, &parameter.ty));
    // A generic value given to an erased parameter is passed as the `Object` it is: kotlinc
    // coerces a call's value to the parameter's JVM type only (derived from kotlinc output:
    // `l.elementAt(0) to l.elementAtOrNull(1)` has no `checkcast`, `ParametersKt.toParameter`).
    // An `Any` parameter (`println(message: Any?)`) is the `Object` too: kotlinc passes the value as is
    // (derived from kotlinc output, `println(xs.maxByOrNull { it.length })`: no `checkcast String`).
    code.erased_argument = function.params.get(index).is_some_and(|parameter| {
        parameter_descriptor(parameter).as_deref() == Ok(OBJECT_DESCRIPTOR)
    });
    // A platform local given for a primitive parameter is pushed as its wrapper, so its `checkNotNull` reads the
    // slot (kotlinc: `aload; checkNotNull; aload; intValue`; derived from kotlinc output, row 15r35aq9).
    // A platform local given to an erased type parameter (`adj[node]` of `Map<Int, _>.get(key: K)`) is passed as its
    // wrapper too, with no unboxing and reboxing (derived from kotlinc output, probe `plat17g`: `aload_2` then `Map.get`).
    code.keep_platform_wrapper = matches!(value, Expr::GetLocal { .. })
        && function.params.get(index).is_some_and(|parameter| {
            (descriptor(&parameter.ty).is_ok_and(|d| !d.starts_with('L') && d != "V"))
                || match &parameter.ty {
                    Type::Flexible(lower, _) => matches!(lower.as_ref(), Type::Param { .. }),
                    other => matches!(other, Type::Param { .. }),
                }
        });
    code.inline_value_sink = function
        .params
        .get(index)
        .is_some_and(|parameter| same_value_class(&parameter.ty, &value.ty()))
        && is_inline_value(facades, value);
    code.inline_object_sink = function.params.get(index).is_some_and(|parameter| {
        parameter_descriptor(parameter).as_deref() == Ok(OBJECT_DESCRIPTOR)
    }) && is_inline_value(facades, value);
    // A generic Kotlin call's platform primitive given to an erased type parameter is passed unread too
    // (`listOf(id(Integer.valueOf(3)))`, `out.add(id(node))`: kotlinc has no check, no unbox; derived from kotlinc
    // output, probes `q1`, `q2` of row 15u39g).
    code.raw_generic_argument = (matches!(value, Expr::Call { function: callee, .. }
        if matches!(callee.origin, Origin::Java) || matches!(callee.return_type, Type::Param { .. }))
        && matches!(value.ty(), Type::Flexible(..))
        && descriptor(&value.ty()).is_ok_and(|d| !d.starts_with('L'))
        && function.params.get(index).is_some_and(|parameter| {
            // An erased `Object` parameter: a type parameter (`id(x: T)`, `add(E)` of `ArrayList<Any>`) or `Any`
            // (`r3(x: Any)`); kotlinc passes the value unread to all of them (derived from kotlinc output, probes
            // `r1`, `r4` of row 15u39g).
            parameter_descriptor(parameter).as_deref() == Ok(OBJECT_DESCRIPTOR)
        }))
    .then(|| std::ptr::from_ref(value) as usize);
    // A lambda's box of a value class over a primitive given to an `Object` parameter is passed as it is, not unboxed
    // and boxed again (derived from kotlinc output, probe `s15u40e4a`: `show(it)` is `aload_0; invokestatic show`).
    let object_parameter = function.params.get(index).is_some_and(|parameter| {
        parameter_descriptor(parameter).as_deref() == Ok(OBJECT_DESCRIPTOR)
    });
    let arg_saved_slots = code.save_slots();
    // A Java call of a value class of the module given to a parameter of that class: a non-null parameter reads it
    // unboxed, a nullable one keeps the box (row 15u40c3; derived from kotlinc output, probes `a1`, `a3`).
    // The enclosing consumer's flag is restored after the value: a nested argument's flag does not clear it.
    let outer_use = code.java_value_use;
    if java_value_class_call(value) {
        code.java_value_use = match function.params.get(index).map(|parameter| &parameter.ty) {
            Some(
                ty @ Type::Class {
                    nullable: false, ..
                },
            ) if is_module_value_class(ty) => {
                Some((std::ptr::from_ref(value) as usize, JavaValueUse::NonNull))
            }
            Some(ty @ Type::Class { nullable: true, .. }) if is_module_value_class(ty) => {
                Some((std::ptr::from_ref(value) as usize, JavaValueUse::Stored))
            }
            // A generic parameter of a function (`listOf(al.get(0))`) takes the erased `Object` as it is: no cast, no
            // check (derived from kotlinc output, probe `d4`). An inline function's parameter is not measured.
            Some(Type::Param { .. }) if !function.flags.inline => {
                Some((std::ptr::from_ref(value) as usize, JavaValueUse::Appended))
            }
            _ => None,
        };
    }
    let pushed = if object_parameter
        && matches!(value, Expr::GetLocal { .. })
        && lambda_box_local(code, value).is_some()
    {
        Ok(push_lambda_box(code, value))
    } else {
        expression(code, facades, value)
    };
    code.java_value_use = outer_use;
    // An `arrayOf(...)` argument is a fresh array: its vararg temporary is freed once the array is on the stack, so
    // the next argument's temporary takes the same slot (`interleave(arrayOf(1, 2), arrayOf(3))`: `astore_0` for
    // both). Derived from kotlinc output (probe `p1`, sweep `d15`), as for an `arrayOf` receiver (library.rs).
    if pushed.is_ok()
        && !code.in_reference
        && matches!(value, Expr::Call { function, .. }
            if function.name == "arrayOf" && matches!(function.origin, Origin::Builtin))
    {
        code.free_temporaries(arg_saved_slots);
    }
    code.raw_generic_argument = outer_raw;
    code.inline_value_sink = false;
    code.inline_object_sink = false;
    code.keep_platform_wrapper = false;
    if let Some(saved) = check_slots {
        code.free_temporaries(saved);
    }
    let mut pushed = pushed?;
    if let Some(ty) = &smart_cast_module {
        pushed = box_for(code, &pushed, ty);
    }
    // A nullable value class of the module read as its erased `Object` (an element of a `List<Sku?>` in a lambda)
    // given to a parameter of its underlying type (`codeOrEmpty(it)` with `s: Sku?`): kotlinc casts it and unboxes it
    // null-safely (`checkcast Sku; dup; ifnull; unbox-impl; goto; pop; aconst_null`, derived from kotlinc output,
    // probe `p6`, row 15u39e10i9d).
    if let Type::Class {
        id, nullable: true, ..
    } = value.ty()
        && is_module_value_class(&value.ty())
        && pushed == OBJECT_DESCRIPTOR
        && let Some(underlying) = value_class_underlying(&id)
        && underlying.starts_with('L')
        && function.params.get(index).is_some_and(|parameter| {
            descriptor(&parameter.ty).ok().as_deref() == Some(underlying.as_str())
        })
    {
        let class = id.internal_name();
        code.insn(Insn::Type(op::CHECKCAST, class.clone()));
        let null = code.new_label();
        let end = code.new_label();
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNULL, null));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class,
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        code.op(op::POP);
        code.op(op::ACONST_NULL);
        code.mark(end);
        pushed = underlying;
    }
    // A platform local given to a non-null parameter is checked as an extension receiver is. A platform `var`
    // given for a primitive is checked on its copy instead (below), so its read is not checked.
    let var_copy = matches!(value, Expr::GetLocal { id, .. } if code.var_locals.contains(id))
        && matches!(value.ty(), Type::Flexible(..))
        && function.params.get(index).is_some_and(|parameter| {
            descriptor(&parameter.ty).is_ok_and(|d| !d.starts_with('L') && d != "V")
        });
    if let Some(parameter) = function.params.get(index)
        && !var_copy
    {
        check_platform_local(code, value, &parameter.ty);
    }
    // A `Unit` call (a `void` method) passed as a value pushes the `Unit` object, as kotlinc
    // materializes it (`gen(foo(s))`).
    if pushed == "V"
        && !is_nothing(&value.ty())
        && function.params.get(index).is_some_and(|parameter| {
            matches!(parameter.ty, Type::Param { .. })
                || descriptor(&parameter.ty).is_ok_and(|d| d.starts_with('L'))
        })
    {
        code.insn(Insn::Field(
            op::GETSTATIC,
            "kotlin/Unit".to_owned(),
            "INSTANCE".to_owned(),
            "Lkotlin/Unit;".to_owned(),
        ));
        pushed = "Lkotlin/Unit;".to_owned();
    }
    // A value class passed for a type parameter (`listOf(Name("a"))`) is boxed (`box-impl`). So is one passed to
    // the `invoke` of a function value (`f(Sku("a"))` with `f: (Sku) -> String`: `invokeinterface
    // Function1.invoke(Object)` takes the boxed `Sku`; derived from kotlinc output, row 15u39e10h).
    let function_invoke = function.name == "invoke"
        && matches!(&function.owner, Owner::Class(class)
            if class.internal_name().strip_prefix("kotlin/Function").is_some_and(|n| n.parse::<u32>().is_ok()));
    // A platform parameter of a Java generic (`Map.put(K, V)`) is a flexible `K!`: its lower bound is the type parameter.
    if let Some(parameter) = function.params.get(index)
        && (matches!(parameter_bound(&parameter.ty), Type::Param { .. }) || function_invoke)
        && !unboxed_inline
        && let Type::Class {
            id,
            nullable: false,
            ..
        } = &value.ty()
        && value_class_underlying(id).as_deref() == Some(pushed.as_str())
    {
        pushed = box_for(code, &pushed, &value.ty());
    }
    // A non-null `kotlin.Result` given to an `Any` or `Any?` parameter, or to a nullable `Result?` one, is boxed by its
    // `box-impl`, as kotlinc does (`takeAny(r)` is `aload_0; box-impl; invokestatic takeAny`; `takeNullable(r)` of
    // `Result<String>?` is the same; derived from kotlinc output, rows 15u39c and 15u39c1).
    if let Some(parameter) = function.params.get(index)
        && matches!(&parameter.ty, Type::Class { id, nullable, .. }
            if id.internal_name() == "kotlin/Any" || (id.internal_name() == "kotlin/Result" && *nullable))
        && is_non_null_result(&value.ty())
    {
        pushed = box_for(code, &pushed, &value.ty());
    }
    // A local of a reified parameter of a user inline function, a value class over a primitive (`x: T` with `T := Id`),
    // is kept unboxed in the copy; given to an `Object` parameter it is boxed by its `box-impl` (`register`'s `add(x)`,
    // sweep `d33`; derived from kotlinc output, probe `p33`).
    if let Some(parameter) = function.params.get(index)
        && parameter_descriptor(parameter).as_deref() == Ok(OBJECT_DESCRIPTOR)
        && let Expr::GetLocal {
            ty: Type::Param { id, .. },
            ..
        } = value
        && !pushed.starts_with('L')
        && let Some(bound) = code
            .reified
            .iter()
            .find(|(param, bound)| param == id && is_primitive_value_class(bound))
            .map(|(_, bound)| bound.clone())
    {
        pushed = box_for(code, &pushed, &bound);
    }
    // A value class given to a parameter of another reference class (`takeAny(q)` with `Any`) is boxed by its `box-impl`
    // (derived from kotlinc output, probe grid, row 15u40f). Source functions only; library parameters are left as they are.
    if matches!(function.origin, Origin::Source { .. })
        && let Some(parameter) = function.params.get(index)
        && matches!(&parameter.ty, Type::Class { id, .. } if value_class_underlying(id).is_none())
        && let Ok(wanted) = descriptor(&parameter.ty)
        && value_boxed_as(&value.ty(), &wanted)
        && !unboxed_inline
    {
        pushed = box_checked(code, &pushed, &value.ty());
    }
    // A nullable value class over a reference given to an erased type parameter (`id<Word?>(w)` with `w: Word?`) is
    // boxed null-safely: `dup; ifnull; box-impl; goto; pop; aconst_null` (derived from kotlinc output, probe `n5`).
    if let Some(parameter) = function.params.get(index)
        && parameter_descriptor(parameter).as_deref() == Ok(OBJECT_DESCRIPTOR)
        && matches!(value.ty(), Type::Class { nullable: true, .. })
        && value_boxed_as(&value.ty(), OBJECT_DESCRIPTOR)
        && !unboxed_inline
    {
        pushed = box_checked(code, &pushed, &value.ty());
    }
    // A wrapper passed for a primitive parameter (a smart cast of `Long?` to `Long`) is unboxed.
    if let Some(parameter) = function.params.get(index)
        && let Ok(wanted) = descriptor(&parameter.ty)
        && !wanted.starts_with('L')
        && pushed.starts_with('L')
        && !matches!(&parameter.ty, Type::Class { id, .. } if value_class_underlying(id).is_some())
    {
        // A value that is its wrapper already (`Long?` smart cast to `Long`) is unboxed by the
        // wrapper's own accessor, with no cast (`Long.longValue`), as kotlinc does.
        if crate::lambda::boxed(&wanted) == pushed && matches!(value.ty(), Type::Flexible(..)) {
            // A platform `Int!` call given for a primitive parameter is checked under its text, then read
            // with `Number.intValue` (kotlinc: `dup; ldc "ai(...)"; checkNotNullExpressionValue; checkcast
            // Number; intValue`, derived from kotlinc output, fixture platop15r35aq8 `takes(ai(n))`).
            let local = matches!(value, Expr::GetLocal { .. });
            let var = matches!(value, Expr::GetLocal { id, .. } if code.var_locals.contains(id));
            if var {
                // A platform `var` is copied to a temporary, checked under no text (`checkNotNull(Object)`), and
                // read with `checkcast Number; intValue` (derived from kotlinc output, probes `var_ai` and
                // `var_ai2` of row 15r35aq16: `aload_1; astore_2; aload_2; checkNotNull; aload_2; checkcast Number`).
                let slot = code.temporary(&pushed);
                code.store(&pushed, slot);
                code.load(&pushed, slot);
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNull".to_owned(),
                    "(Ljava/lang/Object;)V".to_owned(),
                    false,
                ));
                code.load(&pushed, slot);
                pushed = crate::lambda::unbox_result(code, &wanted)?;
            } else {
                pushed = unbox_platform_operand(code, pushed, value, &wanted, !local)?;
            }
        } else if crate::lambda::boxed(&wanted) == pushed {
            let length = code.insns.len();
            unbox_wrapper(code, &wanted);
            code.insns.remove(length);
            pushed = wanted;
        } else {
            // A `Map.Entry` value given as an argument is checked under its getter first (row 15u39e10a2b2aaaaa,
            // probe `p1` `c`, `p2` `k`, `l`, `o`: `dup; ldc "<get-value>(...)"; checkNotNullExpressionValue; checkcast
            // Number; intValue` before the call), as kotlinc does. `entry_value_check` adds only that check.
            if pushed == OBJECT_DESCRIPTOR {
                entry_value_check(code, value);
            }
            pushed = crate::lambda::unbox_result(code, &wanted)?;
        }
    }
    // A value class passed as its underlying value (a boxed one is unboxed first).
    if let Some(parameter) = function.params.get(index)
        && let Type::Class {
            id,
            nullable: false,
            ..
        } = &parameter.ty
        && let Some(underlying) = value_class_underlying(id)
        && pushed == format!("L{};", id.internal_name())
        && descriptor(&parameter.ty)? == underlying
    {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            id.internal_name(),
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
        pushed = underlying;
    }
    if let Some(parameter) = function.params.get(index)
        && let Some(text) = platform_text(value)
        && (pushed.starts_with('L') || pushed.starts_with('['))
        && !is_nullable(&receiver_argument_type(code, function, &parameter.ty))
        // A Java call of a value class is checked before its cast and unboxing by its own lowering (row 15u40c3).
        && !java_value_class_call(value)
    {
        // A platform value of a Java field or call passed to a non-null parameter is checked, as kotlinc does.
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(text)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
        // A value passed for a type parameter that the receiver's argument fixes is erased to `Object` there,
        // so it needs no cast (derived from kotlinc output, sweep `s15u37i10`: `names.add(E::class.java.simpleName)`).
        let erased_argument = matches!(parameter.ty, Type::Param { .. })
            && !matches!(
                receiver_argument_type(code, function, &parameter.ty),
                Type::Param { .. }
            );
        if !erased_argument {
            reified_platform_cast(code, &pushed);
        }
    }
    if let Some(parameter) = function.params.get(index) {
        // A primitive passed for a type parameter is boxed, as the erased parameter takes an object;
        // a reference is cast to the erasure of the parameter (its first bound).
        // A primitive passed for a reference parameter (a type parameter, or a nullable `Int?`) is boxed.
        if !pushed.starts_with('L')
            && !unboxed_inline
            && (matches!(parameter.ty, Type::Param { .. })
                || descriptor(&parameter.ty)?.starts_with('L'))
        {
            // A value class is boxed by its own `box-impl`, as its type is the argument's.
            // The boxed value is cast to the erasure of a type parameter with a bound (`Comparable`), as
            // kotlinc does (derived from kotlinc output, `pick(1, 2)` of `T : Comparable<T>`).
            // A boxed value of a superclass parameter (`narrow(3)` for `Number`) is cast to it too, as a
            // subclass value is (derived from kotlinc output: `iconst_3; valueOf; checkcast Number`, probe `3b`).
            let boxed = box_for(code, &pushed, &value.ty());
            checkcast_parameter(code, value, &boxed, &parameter.ty)?;
            return Ok(false);
        }
        checkcast_parameter(code, value, &pushed, &parameter.ty)?;
    }
    Ok(false)
}

/// The arguments of a call, in order. An argument whose class is a subclass of the parameter's
/// class is cast to the parameter's class, as kotlinc does; `null` and `Any` parameters are not.
///
/// A parameter left to its default pushes a placeholder (`0` or `null`), and its bit is set in the
/// returned mask, which the call passes to the function's `$default` method.
pub fn arguments<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
) -> Result<u32, String> {
    let mut mask = 0;
    for (index, argument) in args.iter().enumerate() {
        if push_argument(code, facades, function, index, argument)? {
            mask |= 1 << index;
        }
    }
    Ok(mask)
}

/// The leftmost source line of an expression (walking through chained call/property receivers),
/// used as the start line of a multi-line vararg or argument expression.
pub(crate) fn expr_start_line(expr: &Expr<'_>) -> u32 {
    // A member extension's dispatch receiver is implicit (no source can qualify it), so the
    // expression starts at its extension receiver; derived from kotlinc output
    // (`ClientFilters$FollowRedirects.toNewLocation`).
    match expr {
        Expr::Call {
            extension: Some(r), ..
        }
        | Expr::Call {
            dispatch: Some(r), ..
        }
        | Expr::GetProperty {
            extension: Some(r), ..
        }
        | Expr::GetProperty {
            dispatch: Some(r), ..
        }
        | Expr::TypeOp { operand: r, .. } => {
            let inner = expr_start_line(r);
            if inner != 0 { inner } else { expr.line() }
        }
        Expr::Elvis { left: r, .. }
        | Expr::Equality { left: r, .. }
        | Expr::Comparison { left: r, .. } => {
            let inner = expr_start_line(r);
            if inner != 0 { inner } else { expr.line() }
        }
        _ => expr.line(),
    }
}

/// kotlinc marks the call's line again when an inline receiver's expansion ended the line and no
/// entry was written since (`xs.apply { add(1) }.flatten()`, `xs.apply { add(1) }.isEmpty()`), as
/// after the getter's inline receiver (`Expr::Call` in `getter`). Only for calls without arguments:
/// with one, kotlinc marks before the argument that is not a local load, and a boxed argument moves
/// the mark (`indexOf(1)`, `plusElement(v())`), which is not derived yet (row 15s7g4).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
pub(super) fn mark_after_inline_receiver(
    code: &mut Code<'_>,
    receiver: &Expr<'_>,
    args: &[Argument<'_>],
    call_line: u32,
) {
    if call_line != 0
        && args.is_empty()
        && matches!(receiver, Expr::Call { function, .. } if function.flags.inline)
        && code.line_reset_at == Some(code.line_count())
    {
        let mapped = code.map_line(call_line);
        code.line_mark(mapped);
    }
}

/// The invoke of a call whose last argument is an inline call with a lambda marks the call's line again, when that
/// expansion reset kotlinc's last line (`lines.add(footer(data.sumOf { it.second }))` on one line: `line 18`
/// before `invokevirtual footer`, sweep `b27`). `reset_before` is the reset state before the arguments.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
pub(super) fn mark_after_inline_arguments(
    code: &mut Code<'_>,
    facades: &Module<'_>,
    args: &[Argument<'_>],
    call_line: u32,
    reset_before: (Option<usize>, Option<usize>),
) {
    // Only the last argument: a later argument's load is written after the reset, and the invoke then has no
    // mark of its own (`invokeAll(xs.map { .. }, timeout, unit)`, fixture `dnn15s1a6`).
    let lambda_argument = matches!(
        args.iter().rev().find(|argument| !matches!(argument, Argument::Default)),
        Some(Argument::Value(value)) if has_inline_lambda_call(facades, value)
    );
    if call_line != 0
        && lambda_argument
        && (code.line_reset_at, code.source_reset_at) != reset_before
        && (code.source_reset_at == Some(code.line_count())
            || code.line_reset_at == Some(code.line_count()))
    {
        let mapped = code.map_line(call_line);
        code.line_mark(mapped);
    }
}

/// Like `arguments`, but emits each value argument's source line before evaluating it and, when
/// `restore_line` is true, restores `call_line` after arguments before the call instruction.
/// When `track_call_line` is true (`Expr::Call`, not `Expr::New`), records `call_line` in
/// `code.current_call_line` for inline lambda class bridge line numbers.
pub fn arguments_with_lines<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    call_line: u32,
    restore_line: bool,
    track_call_line: bool,
) -> Result<u32, String> {
    let saved_call_line = code.current_call_line;
    if track_call_line && call_line != 0 {
        code.current_call_line = Some(call_line);
    }
    let mut mask = 0;
    let mut moved = false;
    let jump_base = code.jump_stack.len();
    let after_inline = std::mem::take(&mut code.args_after_inline) && !function.flags.inline;
    // The previous argument is an inline call, whose expansion ends before this one (`h(xs.sumOf { it }, 2)`).
    let mut follows_inline = false;
    // The previous argument is an empty vararg, which writes no mark of its own.
    let mut follows_empty_vararg = false;
    // The label count after the call's mark before a default, which replaces the mark after the arguments.
    let mut default_marked: Option<usize> = None;
    for (index, argument) in args.iter().enumerate() {
        let after_inline_arg = std::mem::take(&mut follows_inline);
        let after_empty_vararg = std::mem::take(&mut follows_empty_vararg);
        match argument {
            Argument::Value(value) => {
                // An empty `arrayOf<E>()` argument marks no line of its own: the call that takes it is marked at the
                // invoke (`largest(arrayOf<Long>())` in a `println`: kotlinc's `line 41` is at the `invokestatic`,
                // derived from kotlinc output, sweep `d15`).
                let arg_line = if is_empty_array_of(value) {
                    0
                } else {
                    expr_start_line(value)
                };
                // A constant argument after an inline call argument: kotlinc marks the call's line at it, the
                // first instruction after the inline result is loaded (derived from kotlinc output, probe
                // `e`: `h(xs.sumOf { it }, 2)` has `line 9: 209` at the `iconst_2`).
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
                if after_inline_arg && call_line != 0 && matches!(value, Expr::Const { .. }) {
                    let mapped = code.map_line(call_line);
                    code.line_mark(mapped);
                }
                // After an inline receiver's expansion reset kotlinc's last line, the first argument
                // whose expression marks its own line writes the call's line before it: a constant
                // (`xs.apply { add(1) }.plus(2)`: `line 1: 27` at the `iconst_2`) or a local load
                // (`indexOf(n)`, `line 9: 25` at the `iload`). Derived from kotlinc output; kotlinc
                // marks through `visitConst`/`visitGetValue` (ExpressionCodegen.kt), reset by
                // LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded. Not for inline callees (their
                // arguments are not generated by `gen`), lambdas (own line) or inline call arguments.
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitConst
                let inline_reset = after_inline
                    && call_line != 0
                    && arg_line == call_line
                    && code.line_reset_at == Some(code.line_count())
                    && !matches!(value, Expr::Lambda(_))
                    && !matches!(value, Expr::Call { function, .. } if function.flags.inline);
                if inline_reset {
                    let mapped = code.map_line(call_line);
                    code.line_mark(mapped);
                }
                // An argument after an inline call argument (`this(mutableListOf<Int>().apply { .. }, z.uppercase())`)
                // writes the call's line again at its first instruction, even when the last entry has that line:
                // kotlinc's last line was reset by the expansion (derived from kotlinc output, row 15u48baaaaaaa).
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
                if after_inline_arg
                    && call_line != 0
                    && arg_line == call_line
                    && !matches!(value, Expr::Lambda(_))
                {
                    let mapped = code.map_line(call_line);
                    code.line_forced(mapped);
                }
                // A lambda marks its own line (`lambda::lambda`).
                if arg_line != 0 && !inline_reset {
                    if !matches!(value, Expr::Lambda(_)) {
                        code.line(arg_line);
                    }
                    if arg_line != call_line {
                        moved = true;
                    }
                }
                // After a `Char.code` argument reset kotlinc's last line, the call's line is marked
                // before the next argument that is not a plain local load (`foo(c.code, 1)` has
                // `line 19: 1` at the `iconst_1`). Same rule as `line_before_non_load` (15r30c).
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
                if call_line != 0
                    && code.char_code_reset_at == Some(code.line_count())
                    && !matches!(value, Expr::GetLocal { .. })
                {
                    let mapped = code.map_line(call_line);
                    code.line_mark(mapped);
                }
            }
            Argument::Default => {
                // A default (`h$default`'s placeholder) after an inline call argument: the same mark as a constant.
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
                if after_inline_arg && call_line != 0 {
                    let mapped = code.map_line(call_line);
                    code.line_mark(mapped);
                }
                if moved && call_line != 0 {
                    code.line(call_line);
                }
                // A default after an empty vararg (`join()` with `join(vararg p: Int, sep: String = ",")`): kotlinc
                // marks the call's line at the default's placeholder, not after the arguments. The call's mark
                // after the arguments is then not written again (derived from kotlinc output, probes `p1` and `p2`
                // `println(join())`, `val s = h()`: `line 4: 3` at the `aconst_null`, rmt had `4` at the `iconst_2`).
                // The call's line that the statement (or the outer call's argument) wrote at the array's start is
                // replaced by this mark: kotlinc has one entry, at the placeholder.
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
                if after_empty_vararg && call_line != 0 {
                    let mapped = code.map_line(call_line);
                    if code.last_line() == Some(mapped) {
                        code.lines.pop();
                    }
                    code.line_forced(mapped);
                    default_marked = Some(code.line_count());
                }
            }
            Argument::Vararg(elements, _) => {
                if elements
                    .iter()
                    .any(|(_, e)| expr_start_line(e) != call_line)
                {
                    moved = true;
                }
            }
        }
        // Only an inline call with a lambda argument (`xs.sumOf { it }`): `orEmpty()` after it writes no mark
        // (`URLConnectionHttpClient`, `Status(code, msg.orEmpty())` with a default, has none in kotlinc).
        follows_inline = matches!(argument, Argument::Value(Expr::Call { function, args, .. })
            if function.flags.inline && args.iter().any(|a| matches!(a, Argument::Value(Expr::Lambda(_)))));
        let defaulted = push_argument(code, facades, function, index, argument)?;
        follows_empty_vararg =
            matches!(argument, Argument::Vararg(elements, _) if elements.is_empty());
        // A value argument stays on the stack under the next ones, at its parameter's type, so a `break` or
        // `continue` in a later argument pops it (derived from kotlinc output, sweep `d12`).
        if let (Argument::Value(_), Some(parameter)) = (argument, function.params.get(index))
            && let Ok(descriptor) = descriptor(&parameter.ty)
        {
            code.jump_stack.push(descriptor);
        }
        if defaulted {
            mask |= 1 << index;
        }
    }
    code.jump_stack.truncate(jump_base);
    code.current_call_line = saved_call_line;
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFunctionAccess
    // (the call's line is marked before the call instruction; without arguments it is new only
    // after an inline expansion forgot the current line, derived from kotlinc output).
    if restore_line
        && call_line != 0
        && (!args.is_empty() || code.line_reset_at == Some(code.line_count()))
    {
        // An argument's inline expansion reset kotlinc's last line: the call's line is written again
        // (`foo(c.code)` has `line 25: 1` at the `invokestatic`).
        if code.char_code_reset_at == Some(code.line_count()) {
            let mapped = code.map_line(call_line);
            code.line_mark(mapped);
        } else {
            // The call's mark after an inline argument consumes the reset of kotlinc's last line, when the
            // argument's expansion ended on the entry that is last (`f(mutableMapOf())` on one line, the
            // `return` after it writes nothing). Derived from kotlinc output (`lines15u14a4g`); the other
            // calls keep the reset (`tryslot15s4j`, `aftinl15s7g3`, `flatline15s7g`, which break otherwise).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
            let reset_pending = code.line_reset_at == Some(code.line_count())
                && code.line_is_at_end()
                && args.iter().any(|a| matches!(a, Argument::Value(Expr::Call { function, .. }) if function.flags.inline));
            // Only empty varargs as arguments: they write no mark, so the invoke is the first mark after the
            // reset of kotlinc's last line, and it is written even though the line is the last entry's
            // (`println(1); println(sum())` has `line 6: 12` at the `invokestatic`; `val x = sum()` after
            // `println(1)` too). With other arguments the first mark is theirs (row 15u45b1, probes a to d).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
            let empty_vararg_reset = code.line_reset_at == Some(code.line_count())
                && !args.is_empty()
                && args
                    .iter()
                    .all(|a| matches!(a, Argument::Vararg(elements, _) if elements.is_empty()));
            if empty_vararg_reset {
                let mapped = code.map_line(call_line);
                code.line_mark(mapped);
            } else if default_marked == Some(code.line_count()) {
                // The mark before the default already is the call's line (see the `Argument::Default` arm).
            } else {
                code.line(call_line);
                if reset_pending {
                    code.line_reset_at = None;
                }
            }
        }
    }
    Ok(mask)
}

/// The name of a static Java field read as a platform value (`Instant.EPOCH`), if the expression is one.
/// The text that kotlinc names a platform value by in its null check: the name of a Java field, or the
/// name of a Java method with its arguments left out (`systemUTC(...)`).
/// A platform value (of a Java method or field) given to a non-null extension receiver is checked, as
/// kotlinc does, under the text of the call (`array().isEmpty()`).
pub(crate) fn check_platform_receiver(
    code: &mut Code<'_>,
    value: &Expr<'_>,
    pushed: &str,
    receiver_type: &Type,
) {
    check_platform_local(code, value, receiver_type);
    if !is_nullable(receiver_type)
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
}

/// Whether a local's value is a call on an inline call (`StringBuilder().apply { }.toString()`).
pub(super) fn chain_on_inline(value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call { function, dispatch: Some(receiver), .. }
        if !function.flags.inline
            && matches!(receiver.as_ref(), Expr::Call { function, .. } if function.flags.inline))
}

/// A platform value's not-null check (`IMPLICIT_NOTNULL`) holds the value in a temporary taken before
/// the value is computed (`irLetS`), so the slots of the value's own temporaries and inlined locals
/// come after it; the temporary itself becomes a `dup` (`TemporaryVariablesEliminationTransformer`).
/// Returns the slots to restore once the value is computed, when the value is checked.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:visitTypeOperator
pub(crate) fn reserve_platform_check(
    code: &mut Code<'_>,
    value: &Expr<'_>,
    ty: &Type,
) -> Option<u16> {
    (platform_text(value).is_some() && !is_nullable(ty)).then(|| {
        let saved = code.save_slots();
        code.temporary(OBJECT_DESCRIPTOR);
        saved
    })
}

/// kotlinc casts a checked platform value to its non-null type, a cast its redundant-cast elimination
/// drops except in a method with a reified marker, which it does not optimize.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantCheckCastElimination.kt:transform
pub(crate) fn reified_platform_cast(code: &mut Code<'_>, pushed: &str) {
    if code.reified_marker && pushed.starts_with('L') && pushed != OBJECT_DESCRIPTOR {
        code.insn(Insn::Type(
            op::CHECKCAST,
            pushed[1..pushed.len() - 1].to_owned(),
        ));
    }
}

/// A local of a platform type (a `with` receiver of `System.getProperty(..)`) given to a non-null
/// extension receiver is checked with `Intrinsics.checkNotNull` before its load, the first time
/// only: kotlinc's `RedundantNullCheckMethodTransformer` drops the later checks of the same local.
pub(crate) fn check_platform_local(code: &mut Code<'_>, value: &Expr<'_>, receiver_type: &Type) {
    let platform_parameter =
        matches!(value, Expr::GetLocal { id, .. } if code.platform_parameters.contains(id));
    // A lambda parameter a Kotlin function type declares non-null is checked on entry, so its load is
    // not a platform value even when the body's expression is typed with the Java type it came from.
    // Derived from kotlinc output, `mapsam15s4i5` (`ArrayList.removeIf { it.isEmpty() }`: entry check of
    // `it`, no `checkNotNull` before `checkcast CharSequence`).
    if matches!(value, Expr::GetLocal { id, .. } if code.entry_checked_parameters.contains(id)) {
        return;
    }
    // An inferred local of a platform type (`val p = dq.poll()`) is typed by its declaration, not by the read (row 15u40c3b).
    let platform_local = matches!(value, Expr::GetLocal { id, .. }
        if matches!(code.types.get(id), Some(Type::Flexible(..))));
    if is_nullable(receiver_type)
        || !(platform_parameter || platform_local || matches!(value.ty(), Type::Flexible(..)))
    {
        return;
    }
    check_platform_slot(code);
}

/// The type a parameter has at a member call on a receiver of one type argument: a parameter of the
/// type parameter `E` declared by the receiver's own class (`MutableList<String>.add(element: E)`) is the
/// receiver's argument (`String`, not null), as kotlinc checks a platform value passed for it.
/// Derived from kotlinc output (probe `v`, row 15u37i10a: `names.add(c.getName())` with `names: MutableList<String>`
/// is `dup; ldc "getName(...)"; checkNotNullExpressionValue; invokeinterface List.add`).
pub(super) fn receiver_argument_type(
    code: &Code<'_>,
    function: &FunctionSymbol<'_>,
    ty: &Type,
) -> Type {
    let Type::Param { id: param, .. } = ty else {
        return ty.clone();
    };
    let Some((
        function_address,
        Type::Class {
            id: receiver_id,
            args,
            ..
        },
    )) = &code.argument_receiver
    else {
        return ty.clone();
    };
    let Owner::Class(declaring) = &function.owner else {
        return ty.clone();
    };
    // The receiver's argument for `param` is the one at the declaring class's position of `param` (`MutableMap<K, V>`:
    // `V` is argument 1). Derived from kotlinc output, probe `w` of row 15u37i10aaa: `MutableMap<String, String>.put`
    // checks a platform value passed for `V` as `checkNotNullExpressionValue`.
    let Some(position) = class_type_param_position(&declaring.internal_name(), *param) else {
        return ty.clone();
    };
    // A Java member's parameter is a platform type, so kotlinc checks nothing for it (derived from kotlinc
    // output, probe `v1` of row 15u37i10ab: `LinkedList<String>.addFirst(Login::class.java.name)` has no check).
    if matches!(function.origin, Origin::Java) {
        return ty.clone();
    }
    match args.get(position) {
        Some(kt_front::types::TypeArg::Type(_, argument))
            if *function_address == std::ptr::from_ref(function) as usize
                && declaring == receiver_id
                && !is_nullable(argument) =>
        {
            argument.clone()
        }
        _ => ty.clone(),
    }
}

/// Checks the local just loaded (`aload`) with `Intrinsics.checkNotNull`, once per slot.
pub(super) fn check_platform_slot(code: &mut Code<'_>) {
    let Some(&Insn::Var(op::ALOAD, slot)) = code.insns.last() else {
        return;
    };
    if !code.checked_platform_slots.insert(slot) {
        return;
    }
    code.insns.pop();
    code.insn(Insn::Var(op::ALOAD, slot));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "checkNotNull".to_owned(),
        "(Ljava/lang/Object;)V".to_owned(),
        false,
    ));
    code.insn(Insn::Var(op::ALOAD, slot));
}

/// Checks a platform join value (an `if` or `when` whose branches include a platform value, typed `Any!`) on
/// the stack, given to a non-null sink: it is held in a temporary, checked with `Intrinsics.checkNotNull`, and
/// loaded again (`return when { c -> sb.append("a"); else -> x }` as `Any` is `astore_3; aload_3; checkNotNull;
/// aload_3; areturn`; derived from kotlinc output, probes 15u35d2ebab1 `q4`, `q5`, `d`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:IMPLICIT_NOTNULL
pub(crate) fn check_join_value(code: &mut Code<'_>) {
    let slot = code.temporary(OBJECT_DESCRIPTOR);
    code.insn(Insn::Var(op::ASTORE, i32::from(slot)));
    code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "checkNotNull".to_owned(),
        "(Ljava/lang/Object;)V".to_owned(),
        false,
    ));
    code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
}

/// Whether a value is a join of `if` or `when` branches typed as a platform type, which a non-null sink checks
/// (`check_join_value`).
pub(crate) fn is_platform_join(value: &Expr<'_>) -> bool {
    matches!(value, Expr::If { .. } | Expr::When { .. }) && matches!(value.ty(), Type::Flexible(..))
}

/// A call of a Java class's `toString()`: a non-null `String`, as it overrides `Any.toString()`, which
/// kotlinc checks where it is stored or returned (`val text = StringWriter().toString()`), though not
/// where it is passed on.
// A `toString` on a nullable receiver (`d: Duration?`, `d.toString()`) is `Any?.toString()`, which is
// `String.valueOf(Object)` with no `checkNotNullExpressionValue` (derived from kotlinc output, fixture
// nulltostring15s8e); only a non-null Java receiver's platform `toString()` gets the check.
pub(crate) fn is_java_to_string(value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call {
        function,
        dispatch: Some(receiver),
        safe: false,
        ..
    } if matches!(function.origin, Origin::Java)
        && function.name == "toString"
        && function.params.is_empty()
        && !function.flags.is_static
        && !matches!(receiver.as_ref(), Expr::Super { .. })
        && !receiver.ty().is_marked_nullable())
}

/// A built-in collection property read on a Java class that overrides its getter with a narrower
/// type (`ConcurrentHashMap.keys`, a `KeySetView`): the built-in getter (`keySet()Set`) is called,
/// and its value is cast to the override's type where it is used as one (a member call on it).
// Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/java/scopes/JavaClassUseSiteMemberScope.kt:syntheticPropertyFromOverride
pub(super) fn is_java_override_value(value: &Expr<'_>) -> bool {
    matches!(value, Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch: Some(_),
        ..
    } if matches!(symbol.origin, Origin::Builtin)
        && matches!(&symbol.owner, Owner::Class(class) if special_builtin_getter(class, &symbol.name).is_some()))
}

/// Whether a type names a type parameter, itself or as an argument (`E`, `Iterator<E>`).
pub(super) fn mentions_type_param(ty: &Type) -> bool {
    match ty {
        Type::Param { .. } => true,
        Type::Class { args, .. } => args.iter().any(|arg| match arg {
            kt_front::types::TypeArg::Type(_, inner) => mentions_type_param(inner),
            kt_front::types::TypeArg::Star => false,
        }),
        Type::Flexible(lower, upper) => mentions_type_param(lower) || mentions_type_param(upper),
        Type::Error => false,
    }
}

pub(crate) fn platform_text(value: &Expr<'_>) -> Option<String> {
    // A built-in `Map` property read on a Java class (`ConcurrentHashMap.values`) is a platform
    // value. Only those of `special_builtin_getter` are handled.
    if let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch: Some(receiver),
        extension: None,
        ..
    } = value
        && matches!(symbol.origin, Origin::Builtin)
        && matches!(&symbol.owner, Owner::Class(class) if special_builtin_getter(class, &symbol.name).is_some())
        && matches!(value.ty(), Type::Class { .. } | Type::Flexible(..))
        && receiver_class(receiver)
            .is_some_and(|class| !class.internal_name().starts_with("kotlin/"))
        && !matches!(
            descriptor(&value.ty()).as_deref(),
            Ok("I" | "Z" | "J" | "C" | "D" | "F" | "B" | "S")
        )
    {
        return Some(format!("<get-{}>(...)", symbol.name));
    }
    if is_java_to_string(value) {
        return Some("toString(...)".to_owned());
    }
    // A JDK member whose result the table enhances (`Optional.of`, `Optional.get`) is enhanced to a
    // non-platform type (predefinedEnhancementInfo.kt), but kotlinc still checks its result under
    // the call's text (derived from kotlinc output: `of(...)`, `get(...)`).
    if let Expr::Call { function, .. } = value
        && matches!(function.origin, Origin::Java)
        && let Owner::Class(class) = &function.owner
        && let Some(descriptor) = function.jvm_descriptor.as_deref()
        && kt_front::predefined::lookup(&class.internal_name(), &function.name, descriptor)
            .is_some_and(|entry| entry.ret.is_some())
        && !is_nullable(&value.ty())
    {
        return Some(format!("{}(...)", function.name));
    }
    // `getOrDefault` on a Java map class (`HashMap`) is the Java default method of the mapped `Map`
    // (`@PlatformDependent`), a platform result; on a Kotlin `Map` receiver it is the built-in
    // non-platform member. Checked under the call's text (derived from kotlinc output).
    // Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/scopes/jvm/FirJvmDelegatedMembersFilter.kt:shouldNotGenerateDelegatedMember
    if let Expr::Call {
        function,
        dispatch: Some(receiver),
        ..
    } = value
        && matches!(function.origin, Origin::Builtin)
        && function.name == "getOrDefault"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/collections/Map")
        && receiver_class(receiver)
            .is_some_and(|class| !class.internal_name().starts_with("kotlin/"))
        && !is_nullable(&value.ty())
    {
        return Some("getOrDefault(...)".to_owned());
    }
    // `ArrayList.removeAt(i)` is a built-in `MutableList` member of a Java receiver, whose result kotlinc
    // checks as a platform value under its text (derived from kotlinc output, probes v2, v8; row 15u3b1).
    if let Expr::Call {
        function,
        dispatch: Some(receiver),
        ..
    } = value
        && matches!(function.origin, Origin::Builtin)
        && function.name == "removeAt"
        && receiver_class(receiver)
            .is_some_and(|class| class.internal_name() == "java/util/ArrayList")
        && !is_nullable(&value.ty())
    {
        return Some("removeAt(...)".to_owned());
    }
    if !matches!(value.ty(), Type::Flexible(..)) {
        return None;
    }
    match value {
        Expr::Call { function, .. } => Some(format!("{}(...)", function.name)),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::JavaAccessor { getter, .. },
            ..
        } => Some(format!("{}(...)", getter.name)),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            ..
        } if symbol.visibility == kt_front::symbols::Visibility::Private
            && matches!(symbol.owner, Owner::Class(ref c) if c.relative.ends_with(".Companion") || c.relative == "Companion") =>
        {
            Some(format!(
                "{}(...)",
                crate::access::companion_field_accessor(&symbol.name)
            ))
        }
        // A Kotlin property whose type is a platform type argument of its receiver (`entry.value` of
        // a `Map.Entry` of a Java map) is read by its getter (derived from kotlinc output:
        // `<get-value>(...)`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            ..
        } if !symbol.java_field
            && !matches!(symbol.origin, Origin::Java)
            && matches!(symbol.ty, Type::Param { .. }) =>
        {
            Some(format!("<get-{}>(...)", symbol.name))
        }
        _ => platform_java_field(value).map(str::to_owned),
    }
}

pub(super) fn platform_java_field<'a>(value: &'a Expr<'_>) -> Option<&'a str> {
    match value {
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            dispatch,
            ..
        } if symbol.java_field
            && matches!(symbol.ty, Type::Flexible(..))
            && (dispatch.is_none() || symbol.is_static) =>
        {
            // A static field imported by its name (`import java.time.Duration.ZERO`) is read through
            // its class.
            Some(&symbol.name)
        }
        _ => None,
    }
}

/// The elements of a `vararg` with the elements of its spread `arrayOf(...)` calls in place of the
/// calls: `listOf(*arrayOf("x"), y)` stores `"x"` and `y` in one array, with no `SpreadBuilder`. An
/// empty `arrayOf()` adds nothing.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/VarargLowering.kt:addVararg
pub(super) fn flatten_array_of_spreads<'s, 'a>(
    elements: &'s [(bool, Expr<'a>)],
    out: &mut Vec<&'s (bool, Expr<'a>)>,
) {
    for item in elements {
        if item.0
            && let Expr::Call { function, args, .. } = &item.1
            && matches!(function.origin, Origin::Builtin)
            && matches!(
                function.name.as_str(),
                "arrayOf"
                    | "intArrayOf"
                    | "longArrayOf"
                    | "charArrayOf"
                    | "booleanArrayOf"
                    | "byteArrayOf"
                    | "shortArrayOf"
                    | "doubleArrayOf"
                    | "floatArrayOf"
            )
            && let [Argument::Vararg(inner, _)] = args.as_slice()
        {
            flatten_array_of_spreads(inner, out);
        } else {
            out.push(item);
        }
    }
}

/// The element descriptor of a `vararg` whose elements are `null` (`listOf(null, null)`, a `Nothing?`):
/// kotlinc makes the array of `java/lang/Void`, not of the `V` of `Nothing` (derived from kotlinc 2.4.21
/// output: `anewarray java/lang/Void` for `listOf(null, null)`).
pub(super) fn nothing_as_void(descriptor: String) -> String {
    if descriptor == "V" {
        "Ljava/lang/Void;".to_owned()
    } else {
        descriptor
    }
}

/// The array of a `vararg` parameter: an empty one is `anewarray` of no elements; otherwise the
/// array is kept in a temporary while each element is stored, as kotlinc does. Reference elements
/// only; spread arguments (`*array`) are not lowered yet.
/// Whether a `vararg` of this element is a primitive array (`IntArray`), whose metadata type has no type
/// arguments (kotlinc: the `Array<out Int>` of a primitive `vararg` is an `IntArray` on the JVM, derived from
/// kotlinc output, `vsum` of `vararg xs: Int`).
pub fn is_primitive_vararg(element: &Type) -> bool {
    descriptor(element).is_ok_and(|d| d.len() == 1)
}

/// The class of a `vararg`'s array in the metadata: `kotlin/IntArray` for `Int`, `kotlin/Array` otherwise
/// (kotlinc's predefined string of the primitive array, derived from kotlinc output, `vsum`).
pub fn vararg_class_name(element: &Type) -> String {
    let name = match descriptor(element).as_deref() {
        Ok("Z") => "BooleanArray",
        Ok("C") => "CharArray",
        Ok("F") => "FloatArray",
        Ok("D") => "DoubleArray",
        Ok("B") => "ByteArray",
        Ok("S") => "ShortArray",
        Ok("I") => "IntArray",
        Ok("J") => "LongArray",
        _ => return "kotlin/Array".to_owned(),
    };
    format!("kotlin/{name}")
}

pub(crate) fn vararg_array<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    elements: &[(bool, Expr<'a>)],
    inferred: Option<&Type>,
) -> Result<(), String> {
    let as_argument = std::mem::take(&mut code.vararg_argument);
    let mut flat = Vec::with_capacity(elements.len());
    flatten_array_of_spreads(elements, &mut flat);
    let elements = flat.as_slice();
    let parameter = function
        .params
        .iter()
        .find(|parameter| parameter.vararg_element.is_some())
        .ok_or_else(|| {
            format!(
                "{}: a vararg argument has no vararg parameter",
                function.name
            )
        })?;
    let element = parameter.vararg_element.as_ref().ok_or_else(|| {
        format!(
            "{}: a vararg argument has no vararg parameter",
            function.name
        )
    })?;
    // A generic element type is the type of the arguments (kotlinc's inferred type), which must agree.
    let element_descriptor = if let Some(inferred) = inferred
        && matches!(element, Type::Param { .. })
        && !matches!(inferred, Type::Param { .. } | Type::Error)
    {
        // The element type the call inferred (`CharSequence` for a `String` and a `StringBuilder`).
        if let Some(class) = value_class_element(inferred) {
            class
        } else if let Type::Class {
            id, nullable: true, ..
        } = inferred
            && is_module_value_class(inferred)
        {
            // A nullable value class of the module over a reference (`vararg items: T?` with `T` = `Name`) is
            // a `Name` element, each non-null one boxed by `box-impl`; the underlying `String` array is wrong
            // (derived from kotlinc output, probe `p4`, sweep `d24`).
            format!("L{};", id.internal_name())
        } else {
            let wanted = nothing_as_void(descriptor(inferred)?);
            if wanted.starts_with('L') || wanted.starts_with('[') {
                wanted
            } else {
                crate::lambda::boxed(&wanted)
            }
        }
    } else if matches!(element, Type::Param { .. })
        && let Some(param @ Type::Param { .. }) = inferred
        && let Some(ReifiedOperand::Bound(argument)) = reified_operand(code, facades, param)
    {
        // An `arrayOf(x)` of a reified `T` inlined with `T = String` is `anewarray String` (derived from kotlinc
        // output, fixture `arraynest15u1b1a`: the inner `arrayOf(x)` of the inlined `nest<String>`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processNewArray
        crate::lambda::boxed(&descriptor(&argument)?)
    } else if matches!(element, Type::Param { .. }) {
        match elements.first() {
            Some((_, first)) => {
                let wanted = nothing_as_void(descriptor(&first.ty())?);
                for (_, value) in elements {
                    if descriptor(&value.ty())? != wanted {
                        return Err(format!(
                            "{}: vararg arguments of different types are not lowered yet",
                            function.name
                        ));
                    }
                }
                // A generic `vararg` of primitives is an array of their wrappers (`arrayOf(n)` is `Integer[]`,
                // its `T` is a reference): the elements are boxed into it (derived from kotlinc output, row 15r35aq16).
                if let Some(class) = value_class_element(&first.ty()) {
                    class
                } else if wanted.starts_with(['L', '[']) {
                    wanted
                } else {
                    crate::lambda::boxed(&wanted)
                }
            }
            // An empty `arrayOf<E>()` takes the call's inferred type argument: `E`'s erasure, its first bound
            // (`anewarray Event` for `E : Event`). Derived from kotlinc output (`arr` of fixture `classlit15u37i10`).
            // Where the function is inlined the type argument's class is the element (`anewarray Login`).
            None => match inferred {
                Some(param @ Type::Param { .. }) => match reified_operand(code, facades, param) {
                    Some(ReifiedOperand::Bound(argument)) => {
                        crate::lambda::boxed(&descriptor(&argument)?)
                    }
                    _ => descriptor(param)?,
                },
                _ => OBJECT_DESCRIPTOR.to_owned(),
            },
        }
    } else if let Some(class) = value_class_element(element) {
        class
    } else {
        descriptor(element)?
    };
    // A primitive element is an array of its primitive type (`newarray`, then the typed store); a
    // reference or array element is an `anewarray` of its class or array descriptor.
    let array = format!("[{element_descriptor}");
    if elements.iter().any(|(spread, _)| *spread) {
        // The callee's erased vararg element: a type parameter erases to its bound (`Object` if unbounded), and
        // the copy of a spread array is cast to it only when it is not `Object[]`. Derived from kotlinc output
        // (probe `p1`: `g(*words)` of `vararg x: T` and `h(*words)` of `vararg x: Any` have no `checkcast`;
        // `k(*words)` of `CharSequence` and `m(*words)` of `T : String` do; upstream path not read).
        let erased = if matches!(element, Type::Param { .. }) {
            descriptor(element)?
        } else {
            element_descriptor.clone()
        };
        return spread_array(
            code,
            facades,
            elements,
            &element_descriptor,
            &array,
            &erased,
        );
    }
    let (create, store) = match element_descriptor.as_str() {
        "Z" => (Some(4), op::BASTORE),
        "C" => (Some(5), op::CASTORE),
        "F" => (Some(6), op::FASTORE),
        "D" => (Some(7), op::DASTORE),
        "B" => (Some(8), op::BASTORE),
        "S" => (Some(9), op::SASTORE),
        "I" => (Some(10), op::IASTORE),
        "J" => (Some(11), op::LASTORE),
        _ => (None, op::AASTORE),
    };
    let new_array = |code: &mut Code<'a>| match create {
        Some(atype) => code.insn(Insn::IntOp(op::NEWARRAY, atype)),
        None => {
            let element_name = if element_descriptor.starts_with('L') {
                element_descriptor[1..element_descriptor.len() - 1].to_owned()
            } else {
                element_descriptor.clone()
            };
            code.insn(Insn::Type(op::ANEWARRAY, element_name));
        }
    };
    if elements.is_empty() {
        // An empty array of a reified type parameter (`arrayOf<E>()` in the function itself) is kotlinc's
        // `reifiedOperationMarker` of operation 0 (`NEW_ARRAY`) between the size and the `anewarray`.
        // Derived from kotlinc output (fixture `classlit15u37i10`: `iconst_0; iconst_0; ldc "E"; reifiedOperationMarker`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processNewArray
        let marker = match inferred {
            Some(param @ Type::Param { .. }) => match reified_operand(code, facades, param) {
                Some(ReifiedOperand::Marker(name)) => Some(name),
                _ => None,
            },
            _ => None,
        };
        // The line that starts the statement is written at the call that takes the empty array, not before the
        // array (derived from kotlinc output: `val out = sortedSetOf<String>()` has its line at the `invokestatic`,
        // `arrayOf<String>()` likewise; probes `t1`, `t6`, `t7`, `t9` of target/scratch/p15u39t). The marker is
        // such a call only for its own `invokestatic`; with a marker the line is at the `astore` (fixture `classlit15u37i10`).
        if marker.is_none()
            && code.declaring_local
            && let Some(&(label, line)) = code.lines.last()
            && matches!(code.insns.last(), Some(Insn::Label(found)) if *found == label)
            && code.pinned_line != Some(code.lines.len() - 1)
        {
            code.pending_invoke_line = Some((label, line));
        }
        code.push_int(0);
        if let Some(name) = marker {
            emit_reified_marker(code, 0, &name);
        }
        new_array(code);
        return Ok(());
    }
    let vararg_line = expr_start_line(&elements[0].1);
    if vararg_line != 0 {
        code.line(vararg_line);
    }
    // Derived from kotlinc output (`val r = with(listOf("a", "bb")) { size }`, `-Xno-optimize`: `r` is slot 0, the
    // array slot 1, the receiver slot 2, the marker slot 3): the receiver's array temporary takes the inline gap.
    let slot = match code.vararg_gap.take() {
        Some(gap) => gap,
        None => code.temporary(&array),
    };
    code.push_int(i32::try_from(elements.len()).expect("too many arguments"));
    // A reference array of a reified type parameter (`arrayOf(x)` with `x: T` in the function itself) is marked before
    // its `anewarray`, as the empty one is: `iconst_1; iconst_0; ldc "T"; reifiedOperationMarker; anewarray Object`
    // (derived from kotlinc output, fixture `arraynest15u1b1a`, the inner `arrayOf(x)` of `nest`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processNewArray
    if create.is_none()
        && element_descriptor == OBJECT_DESCRIPTOR
        && let Some(param @ Type::Param { .. }) = inferred
        && let Some(ReifiedOperand::Marker(name)) = reified_operand(code, facades, param)
    {
        emit_reified_marker(code, 0, &name);
    }
    new_array(code);
    code.store(&array, slot);
    for (index, (_, value)) in elements.iter().enumerate() {
        if vararg_line != 0 {
            code.line(vararg_line);
        }
        code.load(&array, slot);
        code.push_int(i32::try_from(index).expect("too many arguments"));
        let elem_line = expr_start_line(value);
        if elem_line != 0 {
            code.line(elem_line);
        }
        // An `arrayOf(...)` element is a fresh array: its own vararg temporary is freed once it is stored, so the
        // next element's temporary takes the same slot (`arrayOf(arrayOf("a"), arrayOf("b", "c"))`: `astore_2`
        // twice). Derived from kotlinc output (probe `target/probe-15u48cabb`, fixture `arrtmp15u48cabb`), as for
        // an `arrayOf` argument (`interleave(arrayOf(1, 2), arrayOf(3))`, `free_temporaries` in `argument`).
        let element_saved = code.save_slots();
        let element_is_array = matches!(value, Expr::Call { function, .. }
            if function.name == "arrayOf" && matches!(function.origin, Origin::Builtin));
        // A lambda's box of a value class passed as an element of its own class or of an `Object` array is stored as
        // it is (derived from kotlinc output, probe `s15u40e4a`: `listOf(it, it)` is `aload_0; aastore` per element).
        // A platform primitive of a generic call given to an erased `vararg` element (`listOf(l.get(0), 2)`, or an `Any?`
        // element of `String.format("%d", l.get(0))`) is stored unread, as the `Object` it is: no check, no unbox
        // (kotlinc: `aastore` straight after `get`; derived from kotlinc output, probe `vararg15u39g1`, `pick`, `two`
        // and `a5`). Same predicate as `raw_generic_argument` in `push_argument`.
        let raw_element = (matches!(element, Type::Param { .. })
            || element_descriptor == OBJECT_DESCRIPTOR)
            && matches!(value, Expr::Call { function, .. }
                if matches!(function.origin, Origin::Java)
                    || matches!(function.return_type, Type::Param { .. }))
            && matches!(value.ty(), Type::Flexible(..))
            && descriptor(&value.ty()).is_ok_and(|d| !d.starts_with('L'));
        let outer_raw = code.raw_generic_argument;
        code.raw_generic_argument = raw_element.then(|| std::ptr::from_ref(value) as usize);
        let mut pushed = if lambda_box_local(code, value).is_some_and(|(_, descriptor)| {
            element_descriptor == OBJECT_DESCRIPTOR || descriptor == element_descriptor
        }) {
            push_lambda_box(code, value)
        } else {
            expression(code, facades, value)?
        };
        code.raw_generic_argument = outer_raw;
        // A call result of a function value that is stored as a reference (`listOf(a("1"))` with
        // `a: (String) -> Int`) stays the `Integer` that `invoke` returned: the unboxing that the
        // call's value took is removed, not undone by a second boxing.
        // Rule derived from kotlinc 2.4.21 output (`listOf(a("1"), a("22"))`), upstream path not checked.
        if element_descriptor.starts_with('L')
            && matches!(pushed.as_str(), "I" | "Z" | "C" | "J" | "D" | "F")
            && matches!(value, Expr::Call { function, .. }
                if matches!(function.return_type, Type::Param { .. })
                    || descriptor(&function.return_type).is_ok_and(|erased| erased == OBJECT_DESCRIPTOR))
            && code.insns.len() >= 2
            && matches!(
                &code.insns[code.insns.len() - 2],
                Insn::Type(op::CHECKCAST, _)
            )
            && matches!(&code.insns[code.insns.len() - 1], Insn::Method(op::INVOKEVIRTUAL, _, _, unboxed, _)
                if *unboxed == format!("(){pushed}"))
        {
            code.insns.truncate(code.insns.len() - 2);
            pushed = OBJECT_DESCRIPTOR.to_owned();
        }
        // The store of an element marks no line, so the line an inline call's expansion repeats at its
        // end is not written (`listOfNotNull(.., x.takeIf { })`).
        if matches!(value, Expr::Call { function, .. } if function.flags.inline)
            && !code.has_insn_since_last_line()
            && let [.., (_, before), (_, last)] = code.lines.as_slice()
            && before == last
        {
            code.lines.pop();
        }
        // A primitive stored in an array of references is boxed first; a value class by its `box-impl`
        // (`listOf(u, 5u)` of `UInt`s).
        let reference_value_class = pushed.starts_with('L')
            && pushed != element_descriptor
            && matches!(value.ty(), Type::Class { ref id, nullable: false, .. }
                if value_class_underlying(id).as_deref() == Some(pushed.as_str()));
        if element_descriptor.starts_with('L')
            && (!pushed.starts_with('L') || reference_value_class)
        {
            box_for(code, &pushed, &value.ty());
        }
        code.op(store);
        if element_is_array {
            code.free_temporaries(element_saved);
        }
    }
    if vararg_line != 0 {
        code.line(vararg_line);
    }
    code.load(&array, slot);
    // An array of arrays passed as a generic `vararg` (`listOf(arrayOf("x"), arrayOf("y", "z"))`) is cast to its
    // erasure, `Object[]`, before the call; an array of references (`listOf("x", "y")`) is not. `arrayOf` itself
    // is not a call with an argument, so it gets no cast. Derived from kotlinc output (probe `p2`, sweep `s15u48cabb`
    // row 15u48cabba), upstream path not checked.
    if as_argument && element_descriptor.starts_with('[') && matches!(element, Type::Param { .. }) {
        code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Object;".to_owned()));
    }
    Ok(())
}

/// The array of a `vararg` with spread arguments (`*array`). A single spread is a copy of the array
/// (`Arrays.copyOf`); other arguments go through a `SpreadBuilder`, which adds each value and each
/// spread array, and then makes the array (`toArray`). Reference elements only.
pub(super) fn spread_array<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    elements: &[&(bool, Expr<'a>)],
    element_descriptor: &str,
    array: &str,
    erased: &str,
) -> Result<(), String> {
    // A primitive element (`I`, `J`, ...) has a `kotlin/jvm/internal/<Type>SpreadBuilder` and a primitive array.
    let primitive = element_descriptor.len() == 1;
    // A single spread of an array of arrays is a copy too (`Arrays.copyOf`, as for references); only several
    // arguments through the `SpreadBuilder` still need the reference element. Derived from kotlinc output
    // (probe `target/probe-15u48cabbaaba/p1.kt`, fixture `nestedspread15u48cabbaaba`: `copyOf`, no `checkcast`
    // for `listOf` of `T`), upstream path not read.
    let single_spread = matches!(elements, [(true, _)]);
    if !primitive && !element_descriptor.starts_with('L') && !single_spread {
        return Err("a spread of an array of arrays is not lowered yet".to_owned());
    }
    if let [(true, value)] = elements {
        // An array made by `arrayOf(...)` or by an array constructor `Array(n) { }` is fresh, so it is passed as it is
        // (no copy, no temporary). Derived from kotlinc output (probes `p1`, `p3`: `setOf(*Array(2) { ... })` and
        // `f(*IntArray(2) { it })` have no `copyOf` and no spread temporary), upstream path not read.
        if matches!(value, Expr::Call { function, .. } if function.name == "arrayOf")
            || matches!(value, Expr::New { constructor, args, .. } if args.len() == 2 && is_array_constructor(constructor))
        {
            expression(code, facades, value)?;
            // An array of arrays is cast to `Object[]` as it is passed (probes `p1`, `p4`: `checkcast [Ljava/lang/Object;`
            // before `setOf`), derived from kotlinc output, upstream path not read.
            if element_descriptor.starts_with('[') {
                code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Object;".to_owned()));
            }
            return Ok(());
        }
        // The array is pushed twice, for its length, as kotlinc pushes it. A computed array is first
        // stored in a local, which is then pushed.
        // An array of arrays is pushed as `Object[]` each time (`checkcast [Ljava/lang/Object;` after the load, before
        // `arraylength` and before `copyOf`). Derived from kotlinc output (fixture `nestedspread15u48cabbaaba`: `aload_0;
        // checkcast; aload_0; checkcast; arraylength`), upstream path not read.
        let as_object_array = element_descriptor.starts_with('[');
        if matches!(value, Expr::GetLocal { .. }) {
            expression(code, facades, value)?;
            if as_object_array {
                code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Object;".to_owned()));
            }
            expression(code, facades, value)?;
            if as_object_array {
                code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Object;".to_owned()));
            }
        } else {
            // The local of the spread array is numbered before the value's own locals (derived from kotlinc
            // output: `count(*list.map { }.toTypedArray())` keeps slot 1 for the array).
            let slot = code.temporary(array);
            code.initializer_value =
                matches!(value, Expr::Call { function, .. } if function.flags.inline);
            let pushed = expression(code, facades, value);
            code.initializer_value = false;
            let pushed = pushed?;
            code.store(&pushed, slot);
            code.load(&pushed, slot);
            code.load(&pushed, slot);
        }
        code.op(op::ARRAYLENGTH);
        // A primitive array is copied by its own `copyOf` (`([II)[I`), which returns its type, so it has no `checkcast`.
        // Derived from kotlinc 2.4.21 output (`total(*a)`, `a: IntArray`), upstream path not read.
        if primitive {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "java/util/Arrays".to_owned(),
                "copyOf".to_owned(),
                format!("([{element_descriptor}I){array}"),
                false,
            ));
            return Ok(());
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "java/util/Arrays".to_owned(),
            "copyOf".to_owned(),
            "([Ljava/lang/Object;I)[Ljava/lang/Object;".to_owned(),
            false,
        ));
        if erased != OBJECT_DESCRIPTOR {
            code.insn(Insn::Type(op::CHECKCAST, format!("[{erased}")));
        }
        return Ok(());
    }
    if primitive {
        return primitive_spread_builder(code, facades, elements, element_descriptor, array);
    }
    const BUILDER: &str = "kotlin/jvm/internal/SpreadBuilder";
    let builder = format!("L{BUILDER};");
    let slot = code.temporary(&builder);
    code.insn(Insn::Type(op::NEW, BUILDER.to_owned()));
    code.op(op::DUP);
    code.push_int(i32::try_from(elements.len()).expect("too many arguments"));
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        BUILDER.to_owned(),
        "<init>".to_owned(),
        "(I)V".to_owned(),
        false,
    ));
    code.store(&builder, slot);
    for (spread, value) in elements {
        code.load(&builder, slot);
        code.object_spread = *spread;
        let pushed = expression(code, facades, value);
        code.object_spread = false;
        let pushed = pushed?;
        // A value (not a spread array) of a value class or a primitive is boxed before `add(Object)`, as the
        // reference array path boxes it (`combine(*preset, Flag(0))` of `vararg flags: Any`: `constructor-impl`,
        // then `box-impl`; derived from kotlinc output, probe `p1`, sweep `d24`).
        if !*spread {
            let reference_value_class = pushed.starts_with('L')
                && pushed != element_descriptor
                && matches!(value.ty(), Type::Class { ref id, nullable: false, .. }
                    if value_class_underlying(id).as_deref() == Some(pushed.as_str()));
            if !pushed.starts_with('L') || reference_value_class {
                box_for(code, &pushed, &value.ty());
            }
        }
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            BUILDER.to_owned(),
            if *spread { "addSpread" } else { "add" }.to_owned(),
            "(Ljava/lang/Object;)V".to_owned(),
            false,
        ));
    }
    code.load(&builder, slot);
    code.load(&builder, slot);
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        BUILDER.to_owned(),
        "size".to_owned(),
        "()I".to_owned(),
        false,
    ));
    let element_name = element_descriptor[1..element_descriptor.len() - 1].to_owned();
    code.insn(Insn::Type(op::ANEWARRAY, element_name));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        BUILDER.to_owned(),
        "toArray".to_owned(),
        "([Ljava/lang/Object;)[Ljava/lang/Object;".to_owned(),
        false,
    ));
    code.insn(Insn::Type(op::CHECKCAST, array.to_owned()));
    Ok(())
}

/// A `vararg` of a primitive with spread arguments and other values (`total(1, *a, 2)`): a
/// `kotlin/jvm/internal/<Type>SpreadBuilder` adds each value (`add`) and each spread array
/// (`addSpread`), then makes the array (`toArray`). Unlike the reference builder, it is not loaded
/// for a size and makes no `anewarray` or `checkcast`. Derived from kotlinc 2.4.21 output
/// (`IntSpreadBuilder`, `LongSpreadBuilder`, `CharSpreadBuilder`); upstream path not read.
pub(super) fn primitive_spread_builder<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    elements: &[&(bool, Expr<'a>)],
    element_descriptor: &str,
    array: &str,
) -> Result<(), String> {
    let name = match element_descriptor {
        "I" => "Int",
        "J" => "Long",
        "C" => "Char",
        "Z" => "Boolean",
        "B" => "Byte",
        "S" => "Short",
        "D" => "Double",
        _ => "Float",
    };
    let builder = format!("kotlin/jvm/internal/{name}SpreadBuilder");
    let descriptor = format!("L{builder};");
    let slot = code.temporary(&descriptor);
    code.insn(Insn::Type(op::NEW, builder.clone()));
    code.op(op::DUP);
    code.push_int(i32::try_from(elements.len()).expect("too many arguments"));
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        builder.clone(),
        "<init>".to_owned(),
        "(I)V".to_owned(),
        false,
    ));
    code.store(&descriptor, slot);
    for (spread, value) in elements {
        code.load(&descriptor, slot);
        expression(code, facades, value)?;
        let (method, wanted) = if *spread {
            ("addSpread", OBJECT_DESCRIPTOR.to_owned())
        } else {
            ("add", element_descriptor.to_owned())
        };
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            builder.clone(),
            method.to_owned(),
            format!("({wanted})V"),
            false,
        ));
    }
    code.load(&descriptor, slot);
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        builder,
        "toArray".to_owned(),
        format!("(){array}"),
        false,
    ));
    Ok(())
}

/// Whether a call starts with an empty `vararg` array. Such a call's code begins with the array,
/// which emits no line of its own, so kotlinc sets the call's line at the call instead.
pub(super) fn starts_with_empty_vararg<'a>(args: &[Argument<'a>]) -> bool {
    matches!(args.first(), Some(Argument::Vararg(elements, _)) if elements.is_empty())
}

/// A `T::class` value (a `KClass` through `Reflection.getOrCreateKotlinClass`, not `T::class.java`).
/// It marks no line at its start: its line is marked after the value, at the instruction that
/// takes it (the `return`'s `areturn`, the local's store), as kotlinc has it.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitClassReference
pub(crate) fn is_unbound_class(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::ClassLiteral { bound: None, .. })
}

/// An empty `arrayOf<E>()` of a type parameter: its line is marked at the store, after the array's reified
/// marker (kotlinc's line of `val a = arrayOf<E>()` is its `astore`; fixture `classlit15u37i10`). Derived from
/// kotlinc output.
pub(super) fn is_empty_type_parameter_array(expr: &Expr<'_>) -> bool {
    matches!(
        expr,
        Expr::Call { function, args, .. }
            if function.name == "arrayOf"
                && matches!(args.as_slice(), [Argument::Vararg(elements, element)]
                    if elements.is_empty() && matches!(element.as_ref(), Some(Type::Param { .. })))
    )
}

/// A `return` of a `T::class` value: its line is left to the `return` (see `is_unbound_class`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitReturn
pub(super) fn is_unbound_class_return(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Return { value: Some(value), .. } if is_unbound_class(value))
}

/// Whether an expression is an empty builtin `arrayOf<E>()`.
pub(super) fn is_empty_array_of(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, args, .. }
        if function.name == "arrayOf"
            && matches!(function.origin, Origin::Builtin)
            && matches!(args.as_slice(), [Argument::Vararg(elements, _)] if elements.is_empty()))
}

/// Whether an expression is a call that starts with an empty `vararg` argument.
pub(crate) fn is_empty_vararg_call<'a>(expr: &Expr<'a>) -> bool {
    matches!(expr, Expr::Call { args, .. } if starts_with_empty_vararg(args))
}

impl PlatformCheck {
    pub(crate) fn begin(code: &mut Code<'_>) -> Self {
        PlatformCheck {
            slot: code.temporary(OBJECT_DESCRIPTOR),
            outer: code.type_op_line.take(),
            inner: None,
        }
    }

    /// Called once the value is computed: restores the enclosing type operator's line.
    pub(crate) fn end(mut self, code: &mut Code<'_>) -> Self {
        self.inner = std::mem::replace(&mut code.type_op_line, self.outer);
        self
    }

    /// Writes the check of the value on the stack; returns whether the temporary was kept.
    pub(crate) fn emit(&self, code: &mut Code<'_>, text: String) -> bool {
        let kept = self.inner.filter(|line| code.last_line() != Some(*line));
        if let Some(line) = kept {
            code.insn(Insn::Var(op::ASTORE, i32::from(self.slot)));
            code.raw_line(line);
            code.insn(Insn::Var(op::ALOAD, i32::from(self.slot)));
        } else {
            code.op(op::DUP);
        }
        code.insn(Insn::Ldc(Constant::String(text)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
        if kept.is_some() {
            code.insn(Insn::Var(op::ALOAD, i32::from(self.slot)));
        }
        kept.is_some()
    }
}

/// The value of a parameter's default: a primitive default of a reference parameter (`Int? = 0`) is
/// boxed, as kotlinc boxes it.
pub fn default_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    default: &Expr<'a>,
    parameter_descriptor: &str,
    non_null: bool,
) -> Result<String, String> {
    let pushed = expression(code, facades, default)?;
    // The store of a default value marks no line: the line an expansion wrote after it is kotlinc's
    // next mark, which the `$default` method's call writes (derived from kotlinc output: `f$default`
    // has its line at the call after `listOf()`'s store, a constructor's none).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
    if std::mem::take(&mut code.line_after_expansion)
        && let Some(last) = code.last_line()
    {
        code.drop_line_at_end(last);
        code.line_reset_at = Some(code.line_count());
    }
    // A platform value (of a Java method or field) given to a non-null parameter is checked, as kotlinc
    // does, under the text of the call.
    if non_null
        && pushed.starts_with('L')
        && let Some(text) = platform_text(default)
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
    if !pushed.starts_with('L') && parameter_descriptor.starts_with('L') {
        return Ok(crate::lambda::box_value(code, &pushed));
    }
    Ok(pushed)
}

pub fn placeholder<'a>(code: &mut Code<'a>, descriptor: &str) -> Result<(), String> {
    match descriptor {
        "I" | "Z" | "C" => code.push_int(0),
        "J" => code.op(op::LCONST_0),
        "D" => code.op(op::DCONST_0),
        "F" => code.op(op::FCONST_0),
        d if d.starts_with('L') || d.starts_with('[') => code.op(op::ACONST_NULL),
        other => {
            return Err(format!(
                "a default argument of type {other} is not lowered yet"
            ));
        }
    }
    Ok(())
}

/// Rejects a default argument where the call does not pass a mask (members, constructors, Java).
pub(super) fn no_defaults(mask: u32, name: &str) -> Result<(), String> {
    if mask == 0 {
        Ok(())
    } else {
        Err(format!(
            "{name}: default arguments are not lowered here yet"
        ))
    }
}

pub fn checkcast_parameter<'a>(
    code: &mut Code<'a>,
    value: &Expr<'a>,
    pushed: &str,
    parameter: &Type,
) -> Result<(), String> {
    if matches!(
        value,
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        }
    ) {
        return Ok(());
    }
    // A reified type parameter of the inlined function is its type argument's class: a value of a superclass is
    // cast to it, as a value of the argument's class would be (derived from kotlinc output, probe `m6`: the lambda
    // of `subscribe<Logout>` takes `e as Logout` after `if (e is E)`, `aload_1; checkcast Logout; astore_2`).
    let reified_argument = match parameter {
        Type::Param { id, .. } => code
            .reified
            .iter()
            .find(|(param, _)| param == id)
            .map(|(_, argument)| argument.clone())
            .filter(|argument| matches!(descriptor(argument), Ok(d) if d.starts_with('L'))),
        _ => None,
    };
    let parameter = reified_argument.as_ref().unwrap_or(parameter);
    let target = descriptor(parameter)?;
    let Some(internal) = target
        .strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
    else {
        return checkcast_array_parameter(code, value, pushed, &target);
    };
    // The cast of an inline expansion's erased value, which is the last instruction.
    let erased_cast = code.erased_value_cast.take().is_some_and(|at| {
        code.insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
            == Some(at)
    });
    if internal == "java/lang/Object" {
        if is_function_invoke(value) || erased_cast {
            code.drop_checkcast();
        }
        return Ok(());
    }
    if target == pushed || !pushed.starts_with('L') {
        return Ok(());
    }
    // A nullable value class of the module given as an erased `Object` (the `it` of `List<Sku?>.map { }`) is cast to
    // its class and unboxed null-safely, as a parameter of its underlying type (`checkcast Sku; dup; ifnull;
    // unbox-impl; goto; pop; aconst_null`; derived from kotlinc output, probe `p7`, row 15u39e10i9d).
    // A value class boxed by its `box-impl` is passed as the class, not cast to the supertype parameter
    // (`pick(a, b)` of `Comparable<Version>` is `iload_0; box-impl; iload_1; invokestatic pick`, derived from kotlinc
    // output, fixture `comparable15u40d`; a class value of a superclass is still cast: `take(Impl())` of `Iface`).
    if let Type::Class { id, .. } = value.ty()
        && is_any_value_class(&value.ty())
        && pushed == format!("L{};", id.internal_name())
    {
        return Ok(());
    }
    // A function value's `invoke` already emitted a `checkcast` from `Object` to its return class
    // (`Response`); when immediately cast again to a supertype parameter (`HttpMessage`), replace
    // that cast rather than stacking two `checkcast`s. So is the cast of an erased expansion value
    // (`apply { }` of a class `this` returned as a supertype).
    if is_function_invoke(value) || erased_cast {
        code.drop_checkcast();
    }
    code.insn(Insn::Type(op::CHECKCAST, internal.to_owned()));
    Ok(())
}
