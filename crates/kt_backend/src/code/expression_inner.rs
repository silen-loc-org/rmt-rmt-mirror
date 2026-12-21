use super::*;

/// The exception handlers whose range has an instruction in it (kotlinc's class writer drops the others).
pub(super) fn drop_empty_handlers(
    insns: &[Insn],
    handlers: Vec<TryCatchNode>,
) -> Vec<TryCatchNode> {
    let mut position: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            position.insert(*label, index);
        }
    }
    handlers
        .into_iter()
        .filter(
            |handler| match (position.get(&handler.start), position.get(&handler.end)) {
                (Some(&start), Some(&end)) => {
                    start >= end
                        || insns[start..end]
                            .iter()
                            .any(|insn| !matches!(insn, Insn::Label(_)))
                }
                _ => true,
            },
        )
        .collect()
}

/// A local variable's table entries: its range split around the `finally` copies in it (`gaps`, by its slot
/// and start label), as kotlinc writes one entry per range between the copies.
pub(super) fn split_local(
    node: LocalVariableNode,
    gaps: &HashMap<(i32, usize), Vec<(usize, usize)>>,
) -> Vec<LocalVariableNode> {
    let Some(parts) = gaps.get(&(node.index, node.start)) else {
        return vec![node];
    };
    let mut out = Vec::new();
    let mut start = node.start;
    for &(gap_start, gap_end) in parts {
        out.push(LocalVariableNode {
            start,
            end: gap_start,
            ..node.clone()
        });
        start = gap_end;
    }
    out.push(LocalVariableNode { start, ..node });
    out
}

pub(super) fn width(descriptor: &str) -> u16 {
    match descriptor {
        "V" => 0,
        "J" | "D" => 2,
        _ => 1,
    }
}

pub(super) fn is_primitive_int(descriptor: &str) -> bool {
    matches!(descriptor, "I" | "Z" | "C" | "B" | "S")
}

pub fn load_opcode(descriptor: &str) -> i32 {
    match descriptor {
        "J" => op::LLOAD,
        "F" => op::FLOAD,
        "D" => op::DLOAD,
        d if is_primitive_int(d) => op::ILOAD,
        _ => op::ALOAD,
    }
}

pub(crate) fn store_opcode(descriptor: &str) -> i32 {
    match descriptor {
        "J" => op::LSTORE,
        "F" => op::FSTORE,
        "D" => op::DSTORE,
        d if is_primitive_int(d) => op::ISTORE,
        _ => op::ASTORE,
    }
}

/// Whether the type admits `null`.
/// Whether a type is nullable as the source writes it (a type parameter's `?`), which the metadata
/// records.
pub fn is_marked_nullable(ty: &Type) -> bool {
    match ty {
        Type::Class { nullable, .. } | Type::Param { nullable, .. } => *nullable,
        _ => true,
    }
}

pub fn is_nullable(ty: &Type) -> bool {
    match ty {
        Type::Class { nullable, .. } => *nullable,
        // A type parameter is nullable unless its first bound is not (an absent bound is `Any?`).
        Type::Param { id, nullable, .. } => *nullable || type_parameter_nullable(*id),
        _ => true,
    }
}

/// Whether a type parameter's values may be null: every bound may be (an absent bound is `Any?`;
/// `where T : CharSequence?, T : Comparable<T>` is not nullable).
pub(super) fn type_parameter_nullable(id: TypeParamId) -> bool {
    let bounds = TYPE_PARAM_BOUNDS.with(|table| {
        table
            .borrow()
            .get(id.0 as usize)
            .cloned()
            .unwrap_or_default()
    });
    bounds.iter().all(|bound| match bound {
        Type::Class { nullable, .. } => *nullable,
        Type::Param { id, nullable, .. } => *nullable || type_parameter_nullable(*id),
        _ => true,
    })
}

/// Sets the singleton classes of the module: an `object` is its own `INSTANCE`, and a companion is
/// its outer class's field (`Companion`). Each class maps to the owner and the field of its singleton.
pub fn set_object_classes(classes: HashMap<String, (String, String)>) {
    OBJECT_CLASSES.with(|table| *table.borrow_mut() = classes);
}

/// The owner and the static field that hold a singleton class's instance, if it is one.
pub fn object_singleton(internal: &str) -> Option<(String, String)> {
    OBJECT_CLASSES.with(|table| table.borrow().get(internal).cloned())
}

/// Whether a class is an `object` (its own singleton), as opposed to a companion (a field of its outer class).
pub fn is_object_class(internal: &str) -> bool {
    object_singleton(internal)
        .is_some_and(|(owner, field)| owner == internal && field == "INSTANCE")
}

/// Sets the value classes of the module: each with the descriptor of its underlying value.
pub fn set_value_classes(classes: HashMap<String, String>) {
    VALUE_CLASSES.with(|table| *table.borrow_mut() = classes);
}

/// Sets the module's value classes whose underlying value is declared non-null.
pub fn set_non_null_underlying_classes(classes: HashSet<String>) {
    NON_NULL_UNDERLYING.with(|table| *table.borrow_mut() = classes);
}

/// Whether a link's declared type (before its `?.`) is a non-null value class of the module over a non-null
/// reference: its getter returns the reference, which kotlinc does not test for `null`, so a link after it tests
/// only its own receiver (`it?.email?.let { }`: `getEmail; astore`, no `dup; ifnull`; derived from kotlinc output,
/// row 15u39e10i9b2a).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt
pub(super) fn declared_non_null_value_link(link: &Expr<'_>) -> bool {
    let declared = match link {
        Expr::Call { function, .. } => &function.return_type,
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            ..
        } => &symbol.ty,
        _ => return false,
    };
    matches!(declared, Type::Class { id, nullable: false, .. }
        if NON_NULL_UNDERLYING.with(|table| table.borrow().contains(&id.internal_name())))
}

/// Sets the number of type parameters of each class of the module.
pub fn set_class_type_params(counts: HashMap<String, u32>) {
    CLASS_TYPE_PARAMS.with(|table| *table.borrow_mut() = counts);
}

/// Sets the own type parameter ids of each class the check loaded, by internal name, in declaration order (from
/// `ModuleCheck::class_type_params`).
pub fn set_class_type_param_ids(ids: HashMap<String, Vec<kt_front::types::TypeParamId>>) {
    CLASS_TYPE_PARAM_IDS.with(|table| *table.borrow_mut() = ids);
}

/// The position of a type parameter among the own type parameters of a class, `None` if the class does not
/// declare it (a member's own type parameter, or an outer class's).
pub(super) fn class_type_param_position(
    class: &str,
    param: kt_front::types::TypeParamId,
) -> Option<usize> {
    CLASS_TYPE_PARAM_IDS.with(|table| {
        table
            .borrow()
            .get(class)
            .and_then(|ids| ids.iter().position(|id| *id == param))
    })
}

/// Sets the metadata id base of the class being lowered and returns a guard that restores the previous one, so a
/// class emitted inside another keeps the outer's base.
pub fn enter_metadata_type_param_base(base: i32) -> MetadataTypeParamBase {
    MetadataTypeParamBase(METADATA_TYPE_PARAM_BASE.with(|cell| cell.replace(base)))
}

/// The metadata id base of the class being lowered (see `enter_metadata_type_param_base`).
pub fn metadata_type_param_base() -> i32 {
    METADATA_TYPE_PARAM_BASE.with(std::cell::Cell::get)
}

/// The type parameters of the classes that enclose a class (`BiDiMapping` for `BiDiMapping$Companion`): they
/// come before a member's own type parameters in the metadata's numbering.
pub fn enclosing_type_parameter_count(internal: &str) -> u32 {
    CLASS_TYPE_PARAMS.with(|table| {
        let table = table.borrow();
        let mut count = 0;
        let mut name = internal;
        while let Some((outer, _)) = name.rsplit_once('$') {
            count += table.get(outer).copied().unwrap_or(0);
            name = outer;
        }
        count
    })
}

/// Sets the mangled module suffix used for `internal` member function names.
pub fn set_module_suffix(suffix: String) {
    MODULE_SUFFIX.with(|cell| *cell.borrow_mut() = suffix);
}

/// The module suffix set by `set_module_suffix` (`main` when none is set).
pub fn current_module_suffix() -> String {
    MODULE_SUFFIX.with(|cell| cell.borrow().clone())
}

/// Sets the part class of each multifile file, by file index, and the internal names of the parts.
pub fn set_multifile_parts(
    parts: std::collections::HashMap<usize, String>,
    classes: std::collections::HashSet<String>,
) {
    MULTIFILE_PARTS.with(|cell| *cell.borrow_mut() = parts);
    MULTIFILE_PART_CLASSES.with(|cell| *cell.borrow_mut() = classes);
}

/// The JVM name of a lambda's method in `owner`: a multifile part's lambda methods are private, so
/// they take the part's simple name as suffix (`apply3$lambda$0$Util__MainKt`).
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/MethodSignatureMapper.kt:mangleMemberNameIfRequired
// (`isInvisibleInMultifilePart`: a private member of a part, lambda bodies included).
pub fn lambda_method_name(owner: &str, name: &str) -> String {
    let part = MULTIFILE_PART_CLASSES.with(|classes| classes.borrow().contains(owner));
    match owner.rsplit('/').next() {
        Some(simple) if part => format!("{name}${simple}"),
        _ => name.to_owned(),
    }
}

/// The JVM name of a built-in member whose name on the JVM differs from its Kotlin name: `removeAt(index)` of
/// a `List` is `remove(int)` (on a Java list, too), `CharSequence.get(index)` is `charAt`, and `Number.toInt()`
/// is `intValue()` (`toByte`, `toShort`, `toLong`, `toFloat` and `toDouble` alike).
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/SpecialGenericSignatures.kt:SIGNATURE_TO_JVM_REPRESENTATION_NAME
// (`NAME_AND_SIGNATURE_TO_JVM_REPRESENTATION_NAME_MAP`: `REMOVE_AT_NAME_AND_SIGNATURE` to `remove`, `CharSequence.get(I)C`
// to `charAt`, the `Number` conversions to their `xValue`)
pub(super) fn renamed_builtin_method(function: &FunctionSymbol<'_>) -> Option<&'static str> {
    if function.name == "removeAt" && matches!(function.origin, Origin::Builtin | Origin::Java) {
        return Some("remove");
    }
    let Owner::Class(owner) = &function.owner else {
        return None;
    };
    if !matches!(function.origin, Origin::Builtin) {
        return None;
    }
    match (owner.internal_name().as_str(), function.name.as_str()) {
        ("kotlin/CharSequence", "get") => Some("charAt"),
        ("kotlin/Number", "toByte") => Some("byteValue"),
        ("kotlin/Number", "toShort") => Some("shortValue"),
        ("kotlin/Number", "toInt") => Some("intValue"),
        ("kotlin/Number", "toLong") => Some("longValue"),
        ("kotlin/Number", "toFloat") => Some("floatValue"),
        ("kotlin/Number", "toDouble") => Some("doubleValue"),
        (
            "kotlin/concurrent/atomics/AtomicInt"
            | "kotlin/concurrent/atomics/AtomicLong"
            | "kotlin/concurrent/atomics/AtomicBoolean"
            | "kotlin/concurrent/atomics/AtomicReference"
            | "kotlin/concurrent/atomics/AtomicIntArray"
            | "kotlin/concurrent/atomics/AtomicLongArray"
            | "kotlin/concurrent/atomics/AtomicArray",
            _,
        ) => atomic_jvm_name(function.name.as_str()),
        _ => None,
    }
}

/// The JDK name of a member of a mapped atomic class (`AtomicInt.load()` is `AtomicInteger.get()`).
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/SpecialGenericSignatures.kt:NAME_AND_SIGNATURE_TO_JVM_REPRESENTATION_NAME_MAP
pub(super) fn atomic_jvm_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "load" | "loadAt" => "get",
        "store" | "storeAt" => "set",
        "exchange" | "exchangeAt" => "getAndSet",
        "compareAndSetAt" => "compareAndSet",
        "compareAndExchangeAt" => "compareAndExchange",
        "fetchAndAdd" | "fetchAndAddAt" => "getAndAdd",
        "addAndFetch" | "addAndFetchAt" => "addAndGet",
        _ => return None,
    })
}

/// The JVM name of a function: its name, with the mangling suffix when a parameter is a value class
/// (`show-75PUH38`, see `mangle`) or when it is an `internal` member of a source class (`foo$mod`).
pub fn method_name(function: &FunctionSymbol<'_>) -> String {
    // A function of a library may have its JVM name in its metadata, which is final (a mangled
    // name carries its suffix already).
    if let Some(name) = &function.jvm_name {
        return name.clone();
    }
    // `String.get(index)` is `charAt` on the JVM (kotlin.String is mapped to java.lang.String).
    if function.name == "get"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/String")
    {
        return "charAt".to_owned();
    }
    if let Some(renamed) = renamed_builtin_method(function) {
        return renamed.to_owned();
    }
    // A source member's return type is mangled too, but not a top-level function's (the file class's): kotlinc
    // `hasMangledReturnType` (derived from upstream `InlineClassAbi.kt`, commit 9180ce6a: `isFileClass`).
    let mangled_return = match (&function.owner, function.origin) {
        (Owner::Class(_), Origin::Source { .. }) => function.return_type.clone(),
        _ => Type::unit(),
    };
    let mut name = match crate::mangle::member_suffix(
        function
            .receiver
            .iter()
            .chain(function.params.iter().map(|parameter| &parameter.ty)),
        &mangled_return,
    ) {
        // A member whose name is already mangled (an interface's abstract getter `getSku-<hash>`, named by
        // `mangle::getter_name`) keeps its suffix: it is not mangled twice (kotlinc writes `getSku-<hash>()` on
        // the interface and the class alike; derived from kotlinc output, probe `c01`, row 15u39e10a2a).
        Some(suffix) if function.name.ends_with(&format!("-{suffix}")) => function.name.clone(),
        Some(suffix) => format!("{}-{suffix}", function.name),
        // A member of a value class that takes no value class is the static `-impl` of its class (derived
        // from kotlinc output: `Flags.has-impl(II)Z`, `Cents.isNegative-impl(J)Z`).
        None if matches!(&function.owner, Owner::Class(class) if is_value_class_name(&class.internal_name())) =>
        {
            format!("{}-impl", function.name)
        }
        None => function.name.clone(),
    };
    // A private top-level function of a multifile part is named `name$Part` (`hidden$Util__MainKt`).
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/MethodSignatureMapper.kt:mangleMemberNameIfRequired
    // (`isInvisibleInMultifilePart`: a private top-level function of a part, with the part's simple name as suffix).
    if let Origin::Source { file } = function.origin
        && !matches!(function.owner, Owner::Class(_))
        && function.visibility == kt_front::symbols::Visibility::Private
        && let Some(part) = MULTIFILE_PARTS.with(|parts| parts.borrow().get(&file).cloned())
    {
        name = format!("{name}${part}");
    }
    // A `@PublishedApi internal` function is public in the class file, so its name is not mangled
    // (derived from kotlinc output, fixture `publishedapi15u37i9`: `bump()`).
    if matches!(function.origin, Origin::Source { .. })
        && matches!(function.owner, Owner::Class(_))
        && function.visibility == kt_front::symbols::Visibility::Internal
        && !function_published_api(function)
    {
        MODULE_SUFFIX.with(|suffix| {
            name = format!("{name}${}", suffix.borrow());
        });
    }
    name
}

/// The underlying descriptor of a value class of the module, if the class is one.
/// Whether the internal name is a value class of the module: its companion's accessors come from the
/// value class's own lowering.
pub fn is_value_class_name(internal: &str) -> bool {
    VALUE_CLASSES.with(|table| table.borrow().contains_key(internal))
}

pub fn value_class_underlying(id: &ClassId) -> Option<String> {
    VALUE_CLASSES
        .with(|table| table.borrow().get(&id.internal_name()).cloned())
        .or_else(|| {
            kt_front::symbols::library_value_class(&id.internal_name())
                .and_then(|ty| descriptor(&ty).ok())
        })
}

/// Whether the underlying value of a value class is declared non-null (`val raw: String`). `kotlin.Result` wraps
/// `Any?`, which is nullable, so it is not one.
pub fn value_class_underlying_non_null(id: &ClassId) -> bool {
    let internal = id.internal_name();
    if VALUE_CLASSES.with(|table| table.borrow().contains_key(&internal)) {
        NON_NULL_UNDERLYING.with(|table| table.borrow().contains(&internal))
    } else {
        kt_front::symbols::library_value_class(&internal).is_some_and(|ty| {
            matches!(
                ty,
                Type::Class {
                    nullable: false,
                    ..
                }
            )
        })
    }
}

/// The underlying descriptor of a value class of the module, given its internal name.
pub fn module_value_class_underlying(internal: &str) -> Option<String> {
    VALUE_CLASSES.with(|table| table.borrow().get(internal).cloned())
}

/// The descriptor of a non-null value class of the module over a primitive, as a lambda's method takes or returns it: the
/// class itself (`LQty;`), not its underlying `I` (derived from kotlinc output, probe `gp_qty`).
pub fn primitive_value_class_box(ty: &Type) -> Option<String> {
    match ty {
        Type::Class {
            id,
            nullable: false,
            ..
        } if is_primitive_value_class(ty) => Some(format!("L{};", id.internal_name())),
        _ => None,
    }
}

/// Whether a type (nullable or not) is a value class of the module.
/// The local a property is read from, when the property's receiver is a plain local (`it.key` gives `it`).
pub(super) fn receiver_entry(expr: &Expr<'_>) -> Option<LocalId> {
    match expr {
        Expr::GetProperty {
            dispatch: Some(receiver),
            ..
        } => match receiver.as_ref() {
            Expr::GetLocal { id, .. } => Some(*id),
            _ => None,
        },
        _ => None,
    }
}

pub fn is_module_value_class(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, .. } if VALUE_CLASSES.with(|table| table.borrow().contains_key(&id.internal_name())))
}

/// A Java call whose result is a value class of the module (`ArrayList<Id>.get(0)`, a platform `Id!`): its erased
/// `Object` is read by the consumer that set `java_value_use` (row 15u40c3).
pub fn java_value_class_call(expr: &Expr<'_>) -> bool {
    if !matches!(expr, Expr::Call { function, .. } if matches!(function.origin, Origin::Java)) {
        return false;
    }
    let ty = match expr.ty() {
        Type::Flexible(lower, _) => *lower,
        ty => ty,
    };
    is_module_value_class(&ty)
}

/// The receiver of a member of a value class (`mail.get(0).domain`, `getDomain-impl`). A Java generic call of a value
/// class of the module is read by the member as a non-null value: checked, cast and unboxed (`java_value_use`, row
/// 15u40c3d; derived from kotlinc output, probe `d1`: `get; ldc "get(...)"; checkNotNullExpressionValue; checkcast Email;
/// unbox-impl; getDomain-impl`).
pub(super) fn expression_value_receiver<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
) -> Result<String, String> {
    let outer_use = code.java_value_use;
    if java_value_class_call(receiver) {
        code.java_value_use = Some((std::ptr::from_ref(receiver) as usize, JavaValueUse::NonNull));
    }
    let pushed = expression(code, facades, receiver);
    code.java_value_use = outer_use;
    pushed
}

/// Whether a Java generic call is returned as a non-null value class of the module whose underlying descriptor is
/// `wanted` (the return of `fun first(al: ArrayList<Id>): Id = al.get(0)`), so its consumer is the return
/// (`JavaValueUse::NonNull`, row 15u40c3d).
pub(crate) fn java_value_return_use(value: &Expr<'_>, wanted: &str) -> bool {
    java_value_class_call(value)
        && matches!(
            match value.ty() {
                Type::Flexible(lower, _) => *lower,
                ty => ty,
            },
            Type::Class { id, nullable: false, .. }
                if value_class_underlying(&id).as_deref() == Some(wanted)
        )
}

/// The underlying descriptor of a non-null value class of the module given directly to a type parameter of an
/// inlined user function (`twice(Sku("a")) { .. }` with `inline fun <T> twice(t: T, ..)`). kotlinc inlines the
/// body with the type argument substituted, so the value stays its underlying value in the body's locals and
/// is boxed only where it is passed as an `Object` (derived from kotlinc output, probe `e10p1`).
pub fn inline_unboxed_underlying(parameter: &ValueParam, value: &Expr<'_>) -> Option<String> {
    match (&parameter.ty, value.ty()) {
        (
            Type::Param { .. },
            ty @ Type::Class {
                nullable: false, ..
            },
        ) if parameter.vararg_element.is_none() && is_module_value_class(&ty) => {
            // A primitive underlying (`Int`, `Long`, `Double`) stays primitive in the body's locals (`twice(q) { .. }`:
            // `iload; istore`; derived from kotlinc output, probes `a3`, `a5`). An array underlying is not lowered.
            // A body that returns the parameter boxes it at the argument store (`id(q)`), see `expand_with`.
            match &ty {
                Type::Class { id, .. } => {
                    value_class_underlying(id).filter(|d| d.starts_with('L') || d.len() == 1)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether a type is a non-null value class of the module: its values are the underlying value.
pub fn is_value_class_type(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, nullable: false, .. } if value_class_underlying(id).is_some())
}

/// A value class over a primitive (`UInt`, `Duration`), whose values are the primitive. `Result` is a value
/// class over an `Object`, which is a reference like any other, so it is not one.
pub fn is_primitive_value_class(ty: &Type) -> bool {
    is_value_class_type(ty) && descriptor(ty).is_ok_and(|d| !d.starts_with(['L', '[']))
}

/// A value class type, nullable or not: a nullable one is boxed, as its `Object` value.
pub fn is_any_value_class(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, .. } if value_class_underlying(id).is_some())
}

/// A value class over an array (`Row3(val v: IntArray)`), which a local of another type boxes as a primitive one does.
pub fn is_array_value_class(ty: &Type) -> bool {
    is_value_class_type(ty) && descriptor(ty).is_ok_and(|d| d.starts_with('['))
}

/// Whether `declared` is the class of the value class `ty`, nullable or not (`val n: W? = W("cd")`).
pub fn same_value_class(declared: &Type, ty: &Type) -> bool {
    matches!((declared, ty), (Type::Class { id: a, .. }, Type::Class { id: b, .. }) if a == b)
}

/// Sets the upper bounds of the type parameters of the module, by id, for their erasure. The erasure is the
/// first class bound (`is_class`), which the JVM signature writes first, else the first bound: `<T : Named, T :
/// Base>` is erased to `Base`, so the table keeps the class bound first (derived from kotlinc output: probe
/// `r15u43n`, `fun <T> f(x: T) where T : Named, T : Base` is `<T extends Base & Named>` with `(LBase;)`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/state/KotlinTypeMapper.kt:writeFormalTypeParameter
pub fn set_type_param_bounds(
    params: &[kt_front::symbols::TypeParamData],
    is_class: impl Fn(&Type) -> bool,
) {
    TYPE_PARAM_BOUNDS.with(|table| {
        *table.borrow_mut() = params
            .iter()
            .map(|param| {
                let mut bounds = param.bounds.clone();
                if let Some(class) = bounds.iter().position(&is_class) {
                    let first = bounds.remove(class);
                    bounds.insert(0, first);
                }
                bounds
            })
            .collect();
    });
    TYPE_PARAM_REIFIED.with(|table| {
        *table.borrow_mut() = params.iter().map(|param| param.reified).collect();
    });
}

/// Whether a type parameter of the module is `reified`.
pub fn type_param_reified(id: TypeParamId) -> bool {
    TYPE_PARAM_REIFIED.with(|table| table.borrow().get(id.0 as usize).copied().unwrap_or(false))
}

/// Whether a value is a call of a user inline function (`inline_value_sink`).
pub fn is_inline_value(facades: &Module<'_>, value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call { function, .. } if facades.inline(function).is_some())
}

/// The erasure of a type parameter: the descriptor of its first bound that is not `Any`.
pub(super) fn type_parameter_descriptor(id: TypeParamId) -> Result<String, String> {
    let bound = TYPE_PARAM_BOUNDS.with(|table| {
        table
            .borrow()
            .get(id.0 as usize)
            .and_then(|bounds| bounds.first().cloned())
    });
    match bound {
        Some(bound) if !matches!(&bound, Type::Class { id, .. } if id.internal_name() == "kotlin/Any") => {
            descriptor(&bound)
        }
        _ => Ok(OBJECT_DESCRIPTOR.to_owned()),
    }
}

/// The JVM descriptor of a value type, as far as the back end lowers types so far.
pub fn descriptor(ty: &Type) -> Result<String, String> {
    match ty {
        // A type parameter is erased to its first bound (`Object` unless declared otherwise).
        Type::Param { id, .. } => type_parameter_descriptor(*id),
        Type::Flexible(lower, _) => descriptor(lower),
        Type::Class { id, args, .. } if id.internal_name() == "kotlin/Array" => Ok(format!(
            "[{}",
            match args.first() {
                // An `in` projection erases to `Object`, as an unknown element type does.
                Some(TypeArg::Type(Variance::In, _)) => OBJECT_DESCRIPTOR.to_owned(),
                // An `Array<Unit>` holds the `Unit` object, not a `void` (derived from kotlinc output,
                // `Array(3) { println(it) }` is `anewarray kotlin/Unit`).
                Some(TypeArg::Type(_, Type::Class { id, .. }))
                    if id.internal_name() == "kotlin/Unit" =>
                {
                    "Lkotlin/Unit;".to_owned()
                }
                // An `Array<Result>` holds the `kotlin/Result` boxes (`arrayOf(r, f)`: `[Lkotlin/Result;`; derived from
                // kotlinc output, row 15u39c5b).
                Some(TypeArg::Type(_, element)) if is_non_null_result(element) => {
                    "Lkotlin/Result;".to_owned()
                }
                // An `Array<Tag>` of a value class of the module holds the boxes `LTag;`, not the underlying
                // value (derived from kotlinc output, row 15u39e10i2: `fun names(tags: Array<Tag>)` is `([LTag;)`).
                Some(TypeArg::Type(_, element @ Type::Class { id, .. }))
                    if is_module_value_class(element) =>
                {
                    format!("L{};", id.internal_name())
                }
                // An `Array<Int>` holds the wrappers: `Array<T>` is a reference array, so `Integer[]` (derived
                // from kotlinc output, `arrayOf(n)` of an `Int` is `Integer[]`).
                Some(TypeArg::Type(_, element)) => {
                    let element = descriptor(element)?;
                    if element.starts_with(['L', '[']) {
                        element
                    } else {
                        crate::lambda::boxed(&element)
                    }
                }
                _ => OBJECT_DESCRIPTOR.to_owned(),
            }
        )),
        Type::Class {
            id,
            nullable: false,
            ..
        } if value_class_underlying(id).is_some() => {
            Ok(value_class_underlying(id).unwrap_or_default())
        }
        // A nullable value class of the module over a reference (`W?` over `String`) is the underlying value,
        // nullable: its `null` is the underlying's `null` (derived from kotlinc output, fixture vctemplate15u5c2:
        // `ldc "cd"; constructor-impl; astore_1` for `val n: W? = W("cd")`, `Ljava/lang/String;` slot).
        Type::Class {
            id, nullable: true, ..
        } if VALUE_CLASSES.with(|table| table.borrow().contains_key(&id.internal_name()))
            && value_class_underlying(id).is_some_and(|d| d.starts_with('L')) =>
        {
            Ok(value_class_underlying(id).unwrap_or_default())
        }
        // A nullable value class of the module over a primitive (`EventId?` over `Long`) is its box, `LEventId;`: a
        // `null` is a `null` reference (derived from kotlinc output, probe `p11`: `e?.id` is `box-impl`, `pick` returns `LEventId;`).
        Type::Class {
            id, nullable: true, ..
        } if VALUE_CLASSES.with(|table| table.borrow().contains_key(&id.internal_name())) => {
            Ok(format!("L{};", id.internal_name()))
        }
        // A function type of reflection (`KFunction1<CT, String>`) is `KFunction` in the class file, as kotlinc writes it.
        Type::Class { id, .. } if is_reflect_function(id) => {
            Ok("Lkotlin/reflect/KFunction;".to_owned())
        }
        Type::Class { id, nullable, .. } => Ok(match id.internal_name().as_str() {
            "kotlin/ByteArray" => "[B".to_owned(),
            "kotlin/ShortArray" => "[S".to_owned(),
            "kotlin/IntArray" => "[I".to_owned(),
            "kotlin/LongArray" => "[J".to_owned(),
            "kotlin/CharArray" => "[C".to_owned(),
            "kotlin/BooleanArray" => "[Z".to_owned(),
            "kotlin/FloatArray" => "[F".to_owned(),
            "kotlin/DoubleArray" => "[D".to_owned(),
            // The companion of `String` is the `StringCompanionObject` of the runtime, as kotlinc writes it.
            "kotlin/String$Companion" => "Lkotlin/jvm/internal/StringCompanionObject;".to_owned(),
            "kotlin/Int" if *nullable => "Ljava/lang/Integer;".to_owned(),
            "kotlin/Boolean" if *nullable => "Ljava/lang/Boolean;".to_owned(),
            "kotlin/Char" if *nullable => "Ljava/lang/Character;".to_owned(),
            "kotlin/Long" if *nullable => "Ljava/lang/Long;".to_owned(),
            "kotlin/Double" if *nullable => "Ljava/lang/Double;".to_owned(),
            "kotlin/Float" if *nullable => "Ljava/lang/Float;".to_owned(),
            "kotlin/Short" if *nullable => "Ljava/lang/Short;".to_owned(),
            "kotlin/Byte" if *nullable => "Ljava/lang/Byte;".to_owned(),
            "kotlin/Short" => "S".to_owned(),
            "kotlin/Byte" => "B".to_owned(),
            // A nullable `Unit` is the `Unit` object, not a `void`.
            "kotlin/Unit" if *nullable => "Lkotlin/Unit;".to_owned(),
            // A nullable `Nothing` is `java.lang.Void`: its only value is `null` (derived from kotlinc output, fixture
            // `nothingnull15u40h`: `fun f(c: Boolean): Nothing? = if (c) null else null` returns `Ljava/lang/Void;`).
            "kotlin/Nothing" if *nullable => "Ljava/lang/Void;".to_owned(),
            "kotlin/Unit" | "kotlin/Nothing" => "V".to_owned(),
            "kotlin/Int" => "I".to_owned(),
            "kotlin/Boolean" => "Z".to_owned(),
            "kotlin/Char" => "C".to_owned(),
            "kotlin/Long" => "J".to_owned(),
            "kotlin/Double" => "D".to_owned(),
            "kotlin/Float" => "F".to_owned(),
            "kotlin/String" => "Ljava/lang/String;".to_owned(),
            "kotlin/Any" => "Ljava/lang/Object;".to_owned(),
            other => format!("L{};", jvm_name(other)),
        }),
        other => Err(format!("unsupported type {other:?}")),
    }
}

/// The metadata name of a class type: the JVM internal name of the Kotlin class, such as
/// `kotlin/String`.
pub fn metadata_class(ty: &Type) -> Result<String, String> {
    match ty {
        Type::Flexible(lower, _) => metadata_class(lower),
        Type::Class { id, .. } => Ok(id.internal_name()),
        // An unbounded type parameter has the bound `Any?`.
        Type::Param { .. } => Ok("kotlin/Any".to_owned()),
        other => Err(format!("unsupported type {other:?}")),
    }
}

/// The JVM descriptor of a parameter: a `vararg` is an array of its element type.
pub fn parameter_descriptor(parameter: &ValueParam) -> Result<String, String> {
    match &parameter.vararg_element {
        Some(element) => Ok(format!("[{}", descriptor(element)?)),
        None => descriptor(&parameter.ty),
    }
}

/// The name, the descriptor and whether it is checked for `null` on entry (a non-null reference) of
/// each parameter of a function, in order.
pub fn parameter_list(
    function: &FunctionSymbol<'_>,
) -> Result<Vec<(String, String, bool)>, String> {
    function
        .params
        .iter()
        .map(|parameter| {
            let descriptor = parameter_descriptor(parameter)?;
            let checked = !is_nullable(&parameter.ty)
                && (descriptor.starts_with('L') || descriptor.starts_with('['));
            Ok((parameter.name.clone(), descriptor, checked))
        })
        .collect()
}

/// The descriptor of a function's parameters and return type, from its signature.
pub fn function_descriptor<'a>(function: &FunctionSymbol<'a>) -> Result<String, String> {
    let mut text = String::from("(");
    if let Some(receiver) = &function.receiver {
        text.push_str(&descriptor(receiver)?);
    }
    for parameter in &function.params {
        text.push_str(&parameter_descriptor(parameter)?);
    }
    text.push(')');
    text.push_str(&return_descriptor(&function.return_type)?);
    Ok(text)
}

/// The parameter part of a function's descriptor (`(I)`, with a receiver first), for the boxed-member lookup.
pub(super) fn function_parameters_descriptor(
    function: &FunctionSymbol<'_>,
) -> Result<Option<String>, String> {
    let descriptor = function_descriptor(function)?;
    Ok(descriptor
        .rfind(')')
        .map(|close| descriptor[..=close].to_owned()))
}

/// The descriptor of a function's result. A function that returns `Nothing` returns `java.lang.Void`,
/// as kotlinc declares it.
pub(crate) fn return_descriptor(ty: &Type) -> Result<String, String> {
    if is_nothing(ty) {
        return Ok("Ljava/lang/Void;".to_owned());
    }
    // A function whose result is a platform type of a Java wrapper (`fun a() = Integer.valueOf(3)`, `Int!`)
    // returns the wrapper: kotlinc declares `Ljava/lang/Integer;`.
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/MethodSignatureMapper.kt:mapReturnType
    if let Type::Flexible(lower, _) = ty
        && let Type::Class {
            id,
            nullable: false,
            ..
        } = lower.as_ref()
        && matches!(
            id.internal_name().as_str(),
            "kotlin/Int"
                | "kotlin/Long"
                | "kotlin/Boolean"
                | "kotlin/Double"
                | "kotlin/Float"
                | "kotlin/Char"
                | "kotlin/Short"
                | "kotlin/Byte"
        )
    {
        return descriptor(&lower.as_ref().clone().with_nullable(true));
    }
    descriptor(ty)
}

/// Lowers an expression. Returns the descriptor of the value it leaves on the stack, or `V`.
/// A call of a generic function returns the erased type: a non-null `kotlin.Result` it returns is the boxed `Result` it
/// was given (its stack value is an `Object`), which is unboxed here as kotlinc does where the value is needed
/// (`val q = ident(r)` is `checkcast kotlin/Result; unbox-impl()`, derived from kotlinc output, fixture result15u39c5).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitCall
pub fn expression<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<String, String> {
    // The generic call that returns a non-null `Result` (`first()`, `listOf(r)[0]`, `ident(r)`): the element or
    // argument it came from is stored boxed (`box-impl`, row 15u39c5b), so its value is read back as
    // `checkcast kotlin/Result; unbox-impl()` (derived from kotlinc output, row 15u39c5).
    // A property whose declared type is a type parameter (`Box<Result<String>>.v`, `Pair.first`) is read the same way.
    // A `Result.fold` with a function value as `onSuccess` joins a boxed value, which is unboxed after the join
    // (`thenTry`; see `library::fold_of_function_value`).
    let fold_join = matches!(expr, Expr::Call { function, args, .. }
        if crate::library::fold_of_function_value(function, args));
    let generic_result = (matches!(expr, Expr::Call { function, .. }
        if !function.flags.inline
            && matches!(function.return_type, kt_front::types::Type::Param { .. }))
        || matches!(expr, Expr::GetProperty { property: kt_front::fir::PropertyTarget::Property(symbol), .. }
            if matches!(symbol.ty, kt_front::types::Type::Param { .. }))
        || fold_join)
        && is_non_null_result(&expr.ty());
    // A property read given to an erased parameter (`Pair(p.first, ..)`'s `Object`) stays the `Object` (see the value class
    // read below); the flag is taken here, before the property's receiver is lowered.
    let erased_property =
        matches!(expr, Expr::GetProperty { .. }) && std::mem::take(&mut code.erased_argument);
    let pushed = expression_lowered(code, facades, expr)?;
    // A discarded statement (`ms.removeAt(0)`) keeps the boxed `Result` it returns: kotlinc pops the `Object`
    // without `checkcast; unbox-impl` (derived from kotlinc output, probe p24, row 15u39c5d).
    let discarded = code.discarded_java_call == std::ptr::from_ref(expr) as usize;
    // A nullable `kotlin.Result` returned by a generic call (`xs.firstOrNull()` over `List<Result<T>>`) is the element's
    // box, which the erased `Object` already is: kotlinc casts it (`checkcast kotlin/Result`) and does not box it again
    // (derived from kotlinc output, `fun <T> firstOk(xs: List<Result<T>>): Result<T>? = xs.firstOrNull()`; row 15u39c8a3).
    let nullable_generic_result = matches!(expr, Expr::Call { function, .. }
        if !function.flags.inline
            && matches!(function.return_type, kt_front::types::Type::Param { .. }))
        && matches!(expr.ty(), kt_front::types::Type::Class { id, nullable: true, .. } if id.internal_name() == "kotlin/Result");
    if nullable_generic_result && !discarded && pushed == OBJECT_DESCRIPTOR {
        code.insn(Insn::Type(op::CHECKCAST, "kotlin/Result".to_owned()));
        return Ok("Lkotlin/Result;".to_owned());
    }
    if generic_result && !discarded && pushed == OBJECT_DESCRIPTOR {
        // The join's line is written once, at its `checkcast`: a `fold`'s join is marked twice at the same place by the
        // expansion's end and by the join, and kotlinc writes no entry twice at one pc (derived from kotlinc output,
        // probe `p2`, fixture `15u39e12b`).
        if fold_join && code.same_pc_line_repeat() {
            code.lines.pop();
        }
        code.insn(Insn::Type(op::CHECKCAST, "kotlin/Result".to_owned()));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "kotlin/Result".to_owned(),
            "unbox-impl".to_owned(),
            "()Ljava/lang/Object;".to_owned(),
            false,
        ));
    }
    // A value class of the module read from a property declared as a type parameter (`p.first` of a `Pair<Sku, Qty>`,
    // `val a: Sku = p.first`) is the erased `Object`, which is the boxed class: `checkcast Sku; unbox-impl`, as kotlinc
    // reads it (derived from kotlinc output, probe p2, row 15u39e10a2b; the same as an erased generic call, row 15u39e10h).
    if let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        ..
    } = expr
        && matches!(symbol.ty, Type::Param { .. })
        && pushed == OBJECT_DESCRIPTOR
        && !erased_property
        && code.println_call != std::ptr::from_ref(expr) as usize
        && is_module_value_class(&expr.ty())
        && let Type::Class { id, .. } = expr.ty()
        && let Some(underlying) = value_class_underlying(&id)
    {
        // The key of a `Map.Entry` is a platform value (`K!`, the Java getter's result), so it is null-checked under the
        // getter's name before its cast: `dup; ldc "<get-key>(...)"; checkNotNullExpressionValue; checkcast UserId;
        // unbox-impl`. Derived from kotlinc output, probe `target/probe-15u39e10a2b2aaa/q/c6` (fixture `entrykey15u39e10a2b2aaa`).
        if symbol.name == "key"
            && matches!(receiver_entry(expr), Some(id) if code.platform_entry_locals.contains(&id))
        {
            code.op(op::DUP);
            code.insn(Insn::Ldc(Constant::String("<get-key>(...)".to_owned())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullExpressionValue".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
        code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            id.internal_name(),
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
        return Ok(underlying);
    }
    Ok(pushed)
}

/// Whether an inline call that returns a nullable `kotlin.Result` is lowered: `takeIf` of a non-null `Result`
/// (`r.takeIf { it.isSuccess }`) and `firstOrNull` of a `List<Result<T>>`. kotlinc boxes the receiver with
/// `Result.box-impl`, unboxes it into the lambda's `it`, and returns the box (derived from kotlinc output,
/// `tests/fixtures/nullres15u39c8a`; `// Kotlin:` rule of the boxed receiver: `library.rs`, the inline parameter store).
/// An erased generic call's array stored in a local (`val r = rows[0]` of a `List<IntArray>`) is cast to the
/// array's own type before the store (derived from kotlinc output: `checkcast [I; astore`, probe `V`, row 15u42c1a).
/// A reference array keeps its exact type (`checkcast [Ljava/lang/String;; astore`, probe `W`).
pub(super) fn cast_erased_array_call(
    code: &mut Code<'_>,
    value: &Expr<'_>,
    pushed: String,
) -> Result<String, String> {
    if pushed == OBJECT_DESCRIPTOR
        && let Expr::Call { function, .. } = value
        && matches!(function.return_type, Type::Param { .. })
        && let Ok(wanted) = descriptor(&value.ty())
        && wanted.starts_with('[')
    {
        code.insn(Insn::Type(op::CHECKCAST, wanted.clone()));
        return Ok(wanted);
    }
    Ok(pushed)
}

/// A nested array (`[[`) result of an inline call whose declared return type mentions a type parameter
/// (`nest<String>(2, "a")` of `fun <reified T> nest(..): Array<Array<T>>`) is cast to the substituted array
/// before the store: kotlinc's erased result is `[[Object`, and `StackValue.coerce` casts it to `[[String`.
/// Derived from kotlinc output (fixture `nest15u1b1aa`: `aload 5; checkcast [[String; astore_0`). The
/// redundant-cast pass keeps `[[` casts, so the cast stays. A flat `Array<T>` result is cast too, and the
/// pass removes that cast because its operand is already `[String` (probe `v1`, `mk2`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/StackValue.java:coerce
pub(super) fn cast_nested_inline_result(
    code: &mut Code<'_>,
    value: &Expr<'_>,
    pushed: String,
) -> String {
    if let Expr::Call { function, .. } = value
        && function.flags.inline
        && pushed.starts_with("[[")
        && pushed != "[[Ljava/lang/Object;"
        && function.declaration.is_some()
        && mentions_type_parameter(&function.return_type)
    {
        code.insn(Insn::Type(op::CHECKCAST, pushed.clone()));
    }
    pushed
}

pub(super) fn nullable_result_call_lowered(name: &str, receiver: Option<&Expr<'_>>) -> bool {
    let Some(receiver) = receiver else {
        return false;
    };
    match name {
        "takeIf" => is_non_null_result(&receiver.ty()),
        "firstOrNull" => matches!(
            receiver.ty(),
            Type::Class { id, args, .. }
                if id.internal_name() == "kotlin/collections/List"
                    && matches!(args.first(), Some(TypeArg::Type(_, element)) if is_non_null_result(element))
        ),
        _ => false,
    }
}

pub(super) fn expression_lowered<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<String, String> {
    // A nullable `kotlin.Result` that a call returns (`r.takeIf { .. }`) is boxed by kotlinc; rmt passes the unboxed
    // `Object`, which prints other bytes at run time. Refused until the nullable box is lowered (row 15u39c8).
    // `takeIf` of a non-null `Result` and `firstOrNull` of a `List<Result>` are lowered (row 15u39c8a); other
    // inline calls that return a nullable `Result` are not boxed yet (row 15u39c8).
    if let Expr::Call {
        function,
        extension,
        ..
    } = expr
        && function.flags.inline
        && matches!(expr.ty(), kt_front::types::Type::Class { id, nullable: true, .. } if id.internal_name() == "kotlin/Result")
        && !nullable_result_call_lowered(&function.name, extension.as_deref())
    {
        return Err(format!(
            "line {}: a nullable `kotlin.Result` returned by a call is not boxed yet (row 15u39c8a)",
            expr.line()
        ));
    }
    // A `kotlin.Result` returned by an inline generic call whose lambda returns a `Result` into a container
    // (`listOf(1).map { r }`): kotlinc boxes it where the container takes it, which is not lowered yet (row 15u39c6).
    // `map` is lowered: its lambda's `Result` is boxed where `Collection.add` takes it (row 15u39c6, `library.rs`).
    if let Expr::Call { function, args, .. } = expr
        && function.flags.inline
        && function.name != "map"
        && matches!(&function.return_type, kt_front::types::Type::Class { id, .. } if id.internal_name() != "kotlin/Result")
        && mentions_type_param(&function.return_type)
        && args.iter().any(|argument| {
            matches!(argument, Argument::Value(Expr::Lambda(lambda))
                if is_non_null_result(&lambda.return_type))
        })
    {
        return Err(format!(
            "line {}: a lambda of {} that returns a `kotlin.Result` into a generic container is not boxed yet (row 15u39c6)",
            expr.line(),
            function.name
        ));
    }
    // The array of a `vararg` is a temporary that is dead once the call has it, so kotlinc's next
    // local reuses its slot (`println(f(setOf(1, 2)))` stores the result in the array's slot).
    // A call through its `$default` (an omitted argument, `split("/")`) keeps the array's slot when it is
    // nested in another call's receiver or argument (`split("/").last().let { }`: the `let`'s `it`
    // takes the slot after it, `ServerFilters.ContentDispositionAttachment.filename`); as the value of
    // an inline call's parameter itself (`s.split(",").map { }`) it frees it.
    let direct_inline_value = std::mem::take(&mut code.direct_inline_value);
    if std::mem::take(&mut code.keep_vararg_array) {
        return expression_value(code, facades, expr);
    }
    // A constructor's `vararg` array is a temporary of the call too (`Report(Failure(..))`).
    if let Expr::New { args, .. } = expr
        && args
            .iter()
            .any(|argument| matches!(argument, Argument::Vararg(..)))
        && (direct_inline_value
            || code.call_nesting == 0
            || !args
                .iter()
                .any(|argument| matches!(argument, Argument::Default)))
    {
        let saved = code.save_slots();
        let pushed = expression_value(code, facades, expr)?;
        code.free_temporaries(saved);
        return Ok(pushed);
    }
    // A link of a safe-call chain that keeps its temporaries keeps its receiver's temporary after
    // the call: the next link's temporary takes the next slot (derived from kotlinc output:
    // `getOrNull(1)?.split(",")\n?.filter { }`, `safechain15s4`).
    let kept_link = matches!(expr, Expr::Call { safe: true, .. })
        && code.chain_null.is_some()
        && code.chain_temps;
    if let Expr::Call { function, args, .. } = expr
        && !function.flags.inline
        && !kept_link
        && args
            .iter()
            .any(|argument| matches!(argument, Argument::Vararg(..)))
        && (direct_inline_value
            || code.call_nesting == 0
            || !args
                .iter()
                .any(|argument| matches!(argument, Argument::Default)))
    {
        let saved = code.save_slots();
        let pushed = expression_value(code, facades, expr)?;
        code.free_temporaries(saved);
        return Ok(pushed);
    }
    expression_value(code, facades, expr)
}

/// The atomic shapes that are not lowered yet, with their row: a value-returning inline `fetchAndUpdate` or
/// `updateAndFetch` whose transform is a function value rather than a lambda literal (row 15u3c1a: kotlinc's
/// copy adds no line entry where rmt does). The `AtomicIntArray`, `AtomicLongArray` and `AtomicArray` factories with
/// an init lambda (row 15u3c2) are not refused: they are `inline` in the stdlib's `AtomicArraysKt`, and their bodies
/// are copied from its class file like any library inline function, as kotlinc does (probes `p1`..`p3`).
pub(super) fn unsupported_atomic_call(
    function: &FunctionSymbol<'_>,
    args: &[Argument<'_>],
) -> Option<&'static str> {
    let Owner::Package { package, .. } = &function.owner else {
        return None;
    };
    if package != "kotlin.concurrent.atomics" {
        return None;
    }
    match (function.name.as_str(), &function.receiver) {
        (
            "fetchAndUpdate" | "updateAndFetch" | "fetchAndUpdateAt" | "updateAndFetchAt",
            Some(Type::Class { .. }),
        ) if matches!(
            args.last(),
            Some(Argument::Value(transform)) if !matches!(transform, Expr::Lambda(_))
        ) =>
        {
            Some("15u3c1a")
        }
        _ => None,
    }
}

pub(super) fn expression_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<String, String> {
    // A primitive `also` as the receiver of a call is lowered for the calls whose bytes are identical with kotlinc
    // (`toLong`, `toInt`, `toDouble`, `toFloat`, `toShort`, `toByte`, `plus`, `minus`, `times`; probes `m1`..`m10`),
    // for `toString` (its `String.valueOf` gets a line entry of its own, see the primitive `toString` below; row 15u36o2c),
    // and for `run` (row 15u36o3: it runs correctly, its bytes differ, row 15u36o3a), and for `let`, which
    // `library.rs:expand_call` lowers in a `val` initializer or a statement for `Int` and `Char` and refuses elsewhere
    // (row 15u36o2c1). Any other call is refused here, row 15u36o2c.
    if let Expr::Call { dispatch, extension, function: outer, .. } = expr
        && !matches!(
            outer.name.as_str(),
            "run" | "let" | "toString" | "toLong" | "toInt" | "toDouble" | "toFloat" | "toShort" | "toByte" | "plus" | "minus" | "times"
        )
        && [dispatch.as_deref(), extension.as_deref()]
            .into_iter()
            .flatten()
            .any(|receiver| matches!(receiver, Expr::Call { function, .. } if function.name == "also" && function.flags.inline)
                && descriptor(&receiver.ty()).is_ok_and(|d| !d.starts_with(['L', '['])))
    {
        return Err("a primitive receiver of `also` that is the receiver of a call is not lowered yet (row 15u36o2c)".to_owned());
    }
    // A primitive `also` as the right operand of an arithmetic operator (`1L + 5.also { }`) is not identical:
    // kotlinc stores the `Unit` of the empty lambda and reads the receiver's copy in another order (row 15u36o2d).
    if let Expr::Call {
        function,
        dispatch: Some(dispatch),
        args,
        ..
    } = expr
        && matches!(function.name.as_str(), "plus" | "minus" | "times")
        && descriptor(&dispatch.ty()).is_ok_and(|d| d == "I" || d == "J" || d == "D")
        && args.iter().any(|argument| {
            matches!(argument, Argument::Value(Expr::Call { function, .. })
            if function.name == "also" && function.flags.inline)
        })
    {
        return Err(
            "a primitive `also` as the operand of an operator is not lowered yet (row 15u36o2d)"
                .to_owned(),
        );
    }
    // The erased flag of a call's value is taken before its receiver and arguments are lowered, so a call of
    // the receiver does not take it: `println(runCatching { 5 }.getOrNull())` passes `getOrNull`'s erased value
    // (derived from kotlinc output, fixture `printlnwide15u22c`).
    let erased_here =
        std::mem::take(&mut code.erased_argument) && matches!(expr, Expr::Call { .. });
    if let Expr::Call { function, args, .. } = expr
        && let Some(row) = unsupported_atomic_call(function, args)
    {
        return Err(format!(
            "`{}` of an atomic is not lowered yet (roadmap row {row})",
            function.name
        ));
    }
    // `toString()` of a value class of the module is its `toString-impl(underlying)`, as kotlinc calls it on the
    // underlying value (derived from kotlinc output, fixture vctemplate15u5c2: `aload_0; toString-impl`).
    if let Expr::Call {
        dispatch: Some(receiver),
        function,
        args,
        ..
    } = expr
        && let Type::Class {
            id,
            nullable: false,
            ..
        } = receiver.ty()
        && is_module_value_class(&receiver.ty())
        && function.name == "toString"
        && args.is_empty()
    {
        let class = id.internal_name();
        let underlying = value_class_underlying(&id).unwrap_or_default();
        let pushed = expression(code, facades, receiver)?;
        if pushed != underlying {
            return Err(format!(
                "toString() of {class} read as a {pushed} is not lowered yet (row 15u5c2a)"
            ));
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            class,
            "toString-impl".to_owned(),
            format!("({underlying})Ljava/lang/String;"),
            false,
        ));
        return Ok("Ljava/lang/String;".to_owned());
    }
    // `hashCode()` and `equals(other)` of a value class of the module are its static `hashCode-impl` and
    // `equals-impl` over the underlying value (the class's own members, which `Any` declares; derived from
    // kotlinc output, fixture `value15u39earr`: `aload_1; invokestatic Row3.hashCode-impl([I)I`).
    if let Expr::Call {
        dispatch: Some(receiver),
        function,
        args,
        ..
    } = expr
        && let Type::Class {
            id,
            nullable: false,
            ..
        } = receiver.ty()
        && is_module_value_class(&receiver.ty())
        && matches!(function.name.as_str(), "hashCode" | "equals")
        && matches!(function.origin, Origin::Builtin)
        && args.len() == usize::from(function.name == "equals")
    {
        let class = id.internal_name();
        let underlying = value_class_underlying(&id).unwrap_or_default();
        let pushed = expression(code, facades, receiver)?;
        if pushed != underlying {
            return Err(format!(
                "{}() of {class} read as a {pushed} is not lowered yet (row 15u39e5)",
                function.name
            ));
        }
        if function.name == "hashCode" {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                class,
                "hashCode-impl".to_owned(),
                format!("({underlying})I"),
                false,
            ));
            return Ok("I".to_owned());
        }
        let Some(Argument::Value(argument)) = args.first() else {
            return Err(format!(
                "equals of {class} with a default argument is not lowered yet (row 15u39e5)"
            ));
        };
        let argument_pushed = expression(code, facades, argument)?;
        // A value of the same class over a primitive is its underlying value on the stack: `equals-impl0` of the two
        // (kotlinc output, probe `r44f2`: `s1.equals(Score(7))` is `iload_0; bipush 7; constructor-impl;
        // Score.equals-impl0(II)Z`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/lower/InlineClassLowering.kt (derived)
        if argument_pushed == underlying
            && !underlying.starts_with('L')
            && let Type::Class {
                id: argument_id,
                nullable: false,
                ..
            } = argument.ty()
            && argument_id == id
        {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                class,
                "equals-impl0".to_owned(),
                format!("({underlying}{underlying})Z"),
                false,
            ));
            return Ok("Z".to_owned());
        }
        // A primitive argument is boxed for the `Any` parameter (`s1.equals(7)` is `bipush 7; Integer.valueOf;
        // Score.equals-impl(ILjava/lang/Object;)Z`, derived from kotlinc output, probe `r44f2`).
        let argument_pushed = if argument_pushed.starts_with('L') {
            argument_pushed
        } else {
            box_for(code, &argument_pushed, &argument.ty())
        };
        if !argument_pushed.starts_with('L') {
            return Err(format!(
                "equals of {class} with a {argument_pushed} argument is not lowered yet (row 15u39e5)"
            ));
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            class,
            "equals-impl".to_owned(),
            format!("({underlying}Ljava/lang/Object;)Z"),
            false,
        ));
        return Ok("Z".to_owned());
    }
    // `toString()` of an unsigned value is `Integer.toUnsignedString` (`Long.toUnsignedString`), an intrinsic
    // of kotlinc, not the class's `toString-impl`. Derived from kotlinc output, fixture uprint15u13f1:
    // `u.toString()` of a `UInt` local is `iload_0; invokestatic Integer.toUnsignedString(I)`.
    // The receiver's type decides: a `toString()` of `UInt` resolves to `Any.toString` in some calls.
    if let Expr::Call {
        dispatch: Some(receiver),
        function,
        args,
        ..
    } = expr
        && let Type::Class {
            id,
            nullable: false,
            ..
        } = receiver.ty()
        && matches!(id.internal_name().as_str(), "kotlin/UInt" | "kotlin/ULong")
        && function.name == "toString"
        && args.is_empty()
    {
        let class = id.internal_name();
        let (wrapper, primitive) = if class == "kotlin/UInt" {
            ("java/lang/Integer", "I")
        } else {
            ("java/lang/Long", "J")
        };
        let pushed = expression(code, facades, receiver)?;
        if pushed != primitive {
            return Err(format!(
                "toString() of a {class} read as a {pushed} is not lowered yet (row 15u13f1)"
            ));
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            wrapper.to_owned(),
            "toUnsignedString".to_owned(),
            format!("({primitive})Ljava/lang/String;"),
            false,
        ));
        return Ok("Ljava/lang/String;".to_owned());
    }
    // A safe call of a member of a value class (`s?.isHeavy()` of a `Sku?`) tests the receiver for `null` first, as
    // any safe call does: the access expands the call on the receiver found not null (derived from kotlinc output,
    // probe `p9`: `dup; ifnull; invokestatic isHeavy-impl; Boolean.valueOf; goto; pop; aconst_null`).
    if let Expr::Call { safe: true, .. } = expr {
        return safe_call_with(code, facades, expr, None);
    }
    if let Expr::Call {
        dispatch: Some(receiver),
        function,
        args,
        line,
        ..
    } = expr
        && is_value_class_type(&receiver.ty())
        && matches!((&function.owner, receiver.ty()), (Owner::Class(class), Type::Class { id, .. }) if class == &id)
    {
        // A `getOrNull` of a `Result` over a nullable value class of the module over a reference (`Email?`) gives the
        // erased value: the expansion casts it to the class and unboxes it null-safely, as kotlinc does
        // (`checkcast Email; dup; ifnull; unbox-impl; goto; pop; aconst_null`), so that the safe read and a `val`
        // initialised from it see the underlying value. Derived from kotlinc output, probes `p1` to `p8` of row
        // 15u39e10i9b. The class is taken by `library::expand` (`nullable_value_result`).
        let nullable_value_result = match expr.ty() {
            Type::Class {
                id, nullable: true, ..
            } if function.name == "getOrNull"
                && is_module_value_class(&expr.ty())
                && value_class_underlying(&id)
                    .is_some_and(|underlying| underlying.starts_with('L')) =>
            {
                Some(id.internal_name())
            }
            _ => None,
        };
        // An inline member of a library value class (`Result.getOrNull()`) is expanded from the
        // class's static `-impl` method, which takes the underlying value as its first parameter.
        if function.flags.inline
            && function.flags.body_class.is_none()
            && let (Owner::Class(class), Expr::Call { line, .. }) = (&function.owner, expr)
            && facades.inline(function).is_none()
        {
            let mut flags = function.flags.clone();
            flags.body_class = Some(class.internal_name());
            let member = FunctionSymbol {
                name: function.name.clone(),
                owner: function.owner.clone(),
                type_params: function.type_params.clone(),
                receiver: Some(receiver.ty()),
                params: function.params.clone(),
                return_type: function.return_type.clone(),
                visibility: function.visibility,
                modality: function.modality,
                flags,
                jvm_name: Some(format!("{}-impl", function.name)),
                jvm_descriptor: None,
                origin: function.origin,
                declaration: function.declaration,
                contract: Rc::clone(&function.contract),
            };
            let receiver_descriptor = self::descriptor(&receiver.ty())?;
            let mut parameters = String::new();
            for parameter in &function.params {
                parameters.push_str(&parameter_descriptor(parameter)?);
            }
            let returned = return_descriptor(&function.return_type)?;
            let impl_descriptor = format!("({receiver_descriptor}{parameters}){returned}");
            if facades
                .library_method(
                    &class.internal_name(),
                    &format!("{}-impl", function.name),
                    &impl_descriptor,
                )
                .is_ok()
            {
                code.call_result = descriptor(&expr.ty()).ok();
                code.erased_result = erased_here;
                code.nullable_value_result = nullable_value_result;
                return crate::library::expand(
                    code,
                    facades,
                    &member,
                    &[],
                    Some(receiver),
                    args,
                    *line,
                );
            }
        }
        return call_value_member(code, facades, receiver, function, args, *line);
    }
    // An inline member of a library class (`MatchResult.Destructured.component1()`, `@InlineOnly`) is
    // expanded from the class's own method, whose `this` (slot 0) takes the receiver, as an
    // extension's first parameter does.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/InlineCodegen.kt:inlineCall
    if let Expr::Call {
        dispatch: Some(receiver),
        extension: None,
        function,
        type_args,
        args,
        safe: false,
        line,
        ..
    } = expr
        && function.flags.inline
        && function.flags.body_class.is_none()
        && !function.flags.is_static
        && function.receiver.is_none()
        && let Owner::Class(class) = &function.owner
        && facades.inline(function).is_none()
        && !is_value_class_type(&receiver.ty())
        && let Ok(member_descriptor) = function_descriptor(function)
        && facades
            .library_method(&class.internal_name(), &function.name, &member_descriptor)
            .is_ok()
    {
        let mut flags = function.flags.clone();
        flags.body_class = Some(class.internal_name());
        let member = FunctionSymbol {
            name: function.name.clone(),
            owner: function.owner.clone(),
            type_params: function.type_params.clone(),
            receiver: Some(receiver.ty()),
            params: function.params.clone(),
            return_type: function.return_type.clone(),
            visibility: function.visibility,
            modality: function.modality,
            flags,
            jvm_name: function.jvm_name.clone(),
            jvm_descriptor: Some(member_descriptor),
            origin: function.origin,
            declaration: function.declaration,
            contract: Rc::clone(&function.contract),
        };
        code.call_result = descriptor(&expr.ty()).ok();
        code.erased_result = erased_here;
        return crate::library::expand(
            code,
            facades,
            &member,
            type_args,
            Some(receiver),
            args,
            *line,
        );
    }
    // A top-level library extension over a primitive value class (`(-1).toUInt().toString(2)`: `UStringsKt.toString-V7xB4Y4`,
    // the mangled name of the metadata, called with the unboxed receiver; derived from kotlinc output, probe `r`).
    // Other member calls on a value class are not lowered yet.
    let library_extension = |dispatch: &Option<Box<Expr<'a>>>,
                             extension: &Option<Box<Expr<'a>>>,
                             function: &FunctionSymbol<'a>| {
        dispatch.is_none()
            && matches!(
                function.owner,
                Owner::Package {
                    facade: Some(_),
                    ..
                }
            )
            && function.jvm_name.is_some()
            && extension
                .as_ref()
                .is_some_and(|receiver| is_primitive_value_class(&receiver.ty()))
    };
    // A top-level extension of the module over a value class (`Cents.bump(k)`) is a static method of its
    // facade that takes the unboxed receiver first (derived from kotlinc output, probe p2: `bump-BavFYYY(JI)J`).
    let source_extension = |_dispatch: &Option<Box<Expr<'a>>>, function: &FunctionSymbol<'a>| {
        matches!(function.origin, Origin::Source { .. })
            && matches!(function.owner, Owner::Package { .. })
            && function.receiver.is_some()
    };
    // A library extension whose receiver is an erased type parameter (`a.to(b)`, `TuplesKt.to`) takes a value class
    // receiver boxed by its `box-impl` (`call_static_extension`), as kotlinc does (derived from kotlinc output, probe
    // q1 of row 15u40f2a).
    let erased_library_extension =
        |dispatch: &Option<Box<Expr<'a>>>, function: &FunctionSymbol<'a>| {
            dispatch.is_none()
                && matches!(
                    function.owner,
                    Owner::Package {
                        facade: Some(_),
                        ..
                    }
                )
                && matches!(function.receiver, Some(Type::Param { .. }))
        };
    if let Expr::Call {
        dispatch,
        extension,
        function,
        ..
    } = expr
        && !function.flags.inline
        && !library_extension(dispatch, extension, function)
        && !source_extension(dispatch, function)
        && !erased_library_extension(dispatch, function)
        && [dispatch, extension]
            .into_iter()
            .flatten()
            .any(|receiver| is_value_class_type(&receiver.ty()))
    {
        return Err(format!(
            "{}: a member call on a value class is not lowered yet (row 15u39e12)",
            function.name
        ));
    }
    let boxed_store = std::mem::take(&mut code.boxed_store);
    code.call_result = match expr {
        Expr::Call { .. } if code.object_branch == std::ptr::from_ref(expr) as usize => {
            Some(OBJECT_DESCRIPTOR.to_owned())
        }
        Expr::Call { .. } => descriptor(&expr.ty()).ok(),
        _ => None,
    };
    code.erased_result = erased_here;
    // An inline `first { }` / `last { }` of a nullable value class element returns the erased element: it is cast to the
    // class and unboxed null-safely, as kotlinc does (`checkcast Email; dup; ifnull; unbox-impl; goto; pop; aconst_null`;
    // derived from kotlinc output, probe p11 of row 15u39e10i). The expansion takes the class (`nullable_value_result`).
    if let Expr::Call { function, .. } = expr
        && function.flags.inline
        && matches!(function.name.as_str(), "first" | "last")
        && let Type::Class {
            id, nullable: true, ..
        } = expr.ty()
        && is_module_value_class(&expr.ty())
        && value_class_underlying(&id).is_some_and(|underlying| underlying.starts_with('L'))
    {
        code.nullable_value_result = Some(id.internal_name());
    }
    code.erased_println_result = code.println_call == std::ptr::from_ref(expr) as usize;
    let erased_result = code.erased_result;
    code.call_discarded =
        std::mem::take(&mut code.statement_call) && matches!(expr, Expr::Call { .. });
    let discarded_call = code.call_discarded;
    let saved_anchor = code.lambda_anchor;
    // The call's offset is its name's (`.joinToString(` of a chain), not its receiver's.
    if let Expr::Call { line, .. } = expr
        && *line != 0
    {
        code.lambda_anchor = Some(*line);
    }
    // The underlying property of a value class read on a Java generic call (`al.get(1).v`) reads its receiver as a
    // non-null value: checked, cast and unboxed (row 15u40c3; derived from kotlinc output, probe `a2`). A computed
    // member (`.domain`) is not lowered from it yet: it stays refused.
    let outer_use = code.java_value_use;
    if let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch: Some(receiver),
        safe: false,
        ..
    } = expr
        && symbol.constructor_parameter.is_some()
        && java_value_class_call(receiver)
    {
        code.java_value_use = Some((
            std::ptr::from_ref(receiver.as_ref()) as usize,
            JavaValueUse::NonNull,
        ));
    }
    let pushed = expression_inner(code, facades, expr);
    code.java_value_use = outer_use;
    code.lambda_anchor = saved_anchor;
    let mut pushed = pushed.map_err(|error| {
        if error.contains("(line ") {
            error
        } else {
            format!("{error} (line {})", expr.line())
        }
    })?;
    // A Java generic call whose result is a value class of the module (`ArrayList<Id>.get(0)`, `Id(val v: Long)`,
    // a platform `Id!`) is read from its erased `Object` by its consumer (`java_value_use`, row 15u40c3): a
    // discarded call or a `println` argument keeps the `Object`; a null test tests it as it is; a stored local
    // is cast to its box; a non-null use is checked, cast and unboxed (derived from kotlinc output, probes
    // `a1`-`a7`, `b1`, `b2`). Any other consumer is refused, as it was before (a ClassCastException or a VerifyError).
    if let Expr::Call { function, .. } = expr
        && matches!(function.origin, Origin::Java)
        && pushed == OBJECT_DESCRIPTOR
        && {
            let ty = match expr.ty() {
                Type::Flexible(lower, _) => *lower,
                ty => ty,
            };
            is_module_value_class(&ty)
        }
    {
        let address = std::ptr::from_ref(expr) as usize;
        if discarded_call || code.println_call == address {
            return Ok(OBJECT_DESCRIPTOR.to_owned());
        }
        let kind = code
            .java_value_use
            .filter(|(use_address, _)| *use_address == address)
            .map(|(_, kind)| kind);
        let Some(kind) = kind else {
            return Err(format!(
                "{}: a value class of the module read from a Java generic call is not lowered yet (row 15u40c3) (line {})",
                function.name,
                expr.line()
            ));
        };
        let ty = match expr.ty() {
            Type::Flexible(lower, _) => *lower,
            ty => ty,
        };
        let Type::Class { id, .. } = &ty else {
            // Not reached from user input: a value class is a class type, as the checker builds it.
            unreachable!("a value class is a class type");
        };
        let class = id.internal_name();
        match kind {
            JavaValueUse::NullTest | JavaValueUse::Appended => {
                return Ok(OBJECT_DESCRIPTOR.to_owned());
            }
            JavaValueUse::Stored => {
                // A nullable value class over a reference is stored unboxed, null-safely (`checkcast; dup; ifnull;
                // unbox-impl`), and boxed again at the store (derived from kotlinc output of `val e: Email? =
                // mail.get(0)`, row 15u40c3c): not lowered yet, so it stays refused.
                if value_class_underlying(id)
                    .is_some_and(|underlying| underlying.starts_with(['L', '[']))
                {
                    return Err(format!(
                        "{}: a value class of the module read from a Java generic call is not lowered yet (row 15u40c3) (line {})",
                        function.name,
                        expr.line()
                    ));
                }
                code.insn(Insn::Type(op::CHECKCAST, class.clone()));
                return Ok(format!("L{class};"));
            }
            JavaValueUse::NullableStored => {
                let underlying = value_class_underlying(id).unwrap_or_default();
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
                return Ok(underlying);
            }
            JavaValueUse::NonNull | JavaValueUse::Unchecked => {
                if kind == JavaValueUse::NonNull
                    && let Some(text) = platform_text(expr)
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
                let underlying = value_class_underlying(id).unwrap_or_default();
                code.insn(Insn::Type(op::CHECKCAST, class.clone()));
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    class,
                    "unbox-impl".to_owned(),
                    format!("(){underlying}"),
                    false,
                ));
                return Ok(underlying);
            }
        }
    }
    // An elvis of a primitive type whose wrapper was pushed (a boxed right side) is unboxed.
    if let Expr::Elvis { ty, .. } = expr
        && !boxed_platform_elvis(expr)
        && let Ok(wanted) = descriptor(ty)
        && !wanted.starts_with('L')
        && pushed.starts_with('L')
        && crate::lambda::boxed(&wanted) == pushed
    {
        pushed = unbox_wrapper(code, &wanted);
    }
    // A `value!!` of a primitive whose wrapper was pushed (`p?.second!!` of a `Pair<String, Int>`) is
    // unboxed after its `checkNotNull`, with the wrapper's accessor and no cast (derived from kotlinc
    // output, `pairsafe15s1k`: `dup; checkNotNull; intValue`).
    if let Expr::NotNull { .. } = expr
        && let Ok(wanted) = descriptor(&expr.ty())
        && !wanted.starts_with('L')
        && pushed == crate::lambda::boxed(&wanted)
        && pushed.starts_with('L')
    {
        let length = code.insns.len();
        unbox_wrapper(code, &wanted);
        code.insns.remove(length);
        pushed = wanted;
    }
    // A Java call whose class file returns the wrapper of a primitive (`Integer.valueOf` is `Int!`) is read as
    // the primitive, with the wrapper's accessor (`intValue`), as kotlinc reads it.
    // `Integer.valueOf` of a primitive is known non-null, so its unboxing is dropped with its boxing (kotlinc
    // writes `iconst_3; ireturn`); any other platform result is checked under the call's text, as `a()` is.
    if let Expr::Call { function, .. } = expr
        && matches!(function.origin, Origin::Java)
        && let Ok(wanted) = descriptor(&expr.ty())
        && !wanted.starts_with('L')
        && pushed.starts_with('L')
        && crate::lambda::boxed(&wanted) == pushed
        && !(boxed_store
            && matches!(expr.ty(), Type::Flexible(..))
            && (function.name != "valueOf" || code.boxed_elvis_right))
        && code.keep_generic_wrapper != Some(std::ptr::from_ref(expr) as usize)
        && code.raw_generic_argument != Some(std::ptr::from_ref(expr) as usize)
        // A template part that is a platform wrapper is appended as the `Integer` it is, with no check
        // (kotlinc: `invokestatic Integer.getInteger; append(Object)`; derived from kotlinc output, lead probe
        // `pt/g.kt` of row 15h242a).
        && !(code.template_part == std::ptr::from_ref(expr) as usize && template::platform_wrapper_part(expr))
    {
        if function.name == "valueOf" {
            pushed = unbox_wrapper(code, &wanted);
        } else {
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
            pushed = crate::lambda::unbox_result(code, &wanted)?;
        }
    }
    // A local of a platform type of a primitive wrapper (`AtomicReference<Boolean>.get()`) is
    // stored as the wrapper, checked to it, and unboxed at each use (`booleanValue`), as kotlinc has it.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    if let Expr::GetLocal { id, .. } = expr
        && !std::mem::take(&mut code.keep_platform_wrapper)
        && matches!(code.types.get(id), Some(Type::Flexible(..)))
        && let Ok(wanted) = descriptor(&expr.ty())
        && !wanted.starts_with('L')
        && pushed == crate::lambda::boxed(&wanted)
        && pushed.starts_with('L')
    {
        let length = code.insns.len();
        unbox_wrapper(code, &wanted);
        // The local already holds the wrapper: no cast.
        code.insns.remove(length);
        pushed = wanted;
    }
    if let Expr::Call { function, .. } = expr
        && (matches!(function.return_type, Type::Param { .. })
            || descriptor(&function.return_type).is_ok_and(|erased| erased == OBJECT_DESCRIPTOR))
        && pushed == OBJECT_DESCRIPTOR
        && (boxed_store || code.keep_generic_wrapper == Some(std::ptr::from_ref(expr) as usize))
        && matches!(function.origin, Origin::Java)
        && let Ok(wanted) = descriptor(&expr.ty())
        && !wanted.starts_with('L')
        && crate::lambda::boxed(&wanted) != wanted
    {
        let boxed = crate::lambda::boxed(&wanted);
        code.insn(Insn::Type(
            op::CHECKCAST,
            boxed[1..boxed.len() - 1].to_owned(),
        ));
        return Ok(boxed);
    }
    // A generic call whose declared result is an array of a type parameter (`Array<T?>`, erased to `Object[]`) is cast
    // to the call's array type (`fill(3) { it * it }` is `checkcast [Ljava/lang/Integer;`; derived from kotlinc
    // output, fixture cast15u35m).
    if let Expr::Call { function, .. } = expr
        && !function.flags.inline
        && pushed.starts_with('[')
        && code.erased_array_receiver != std::ptr::from_ref(expr) as usize
        && let Ok(wanted) = descriptor(&expr.ty())
        && wanted.starts_with('[')
        && wanted != pushed
        && descriptor(&function.return_type).is_ok_and(|erased| erased == pushed)
    {
        code.insn(Insn::Type(op::CHECKCAST, wanted.clone()));
        return Ok(wanted);
    }
    // A type parameter's result is read from its erasure: `Object`, or the first bound (`Comparable`
    // of `T : Comparable<T>`). A primitive expected from it is unboxed through `Number` as well.
    if let Expr::Call { function, .. } = expr
        && (matches!(function.return_type, Type::Param { .. })
            || descriptor(&function.return_type).is_ok_and(|erased| erased == OBJECT_DESCRIPTOR))
        && (pushed == OBJECT_DESCRIPTOR
            || (matches!(function.return_type, Type::Param { .. })
                && pushed.starts_with('L')
                && descriptor(&expr.ty()).is_ok_and(|wanted| {
                    matches!(wanted.as_str(), "I" | "Z" | "C" | "J" | "D" | "F")
                })))
    {
        // A generic call kept as the wrapper of an `==` (`platform_equality`) is cast to it and not unboxed: the
        // `==` tests the wrapper for `null` (derived from kotlinc output, probe e2: `it.next() == 2` is
        // `checkcast Integer; iconst_2; istore; dup; ifnonnull`).
        if code.keep_generic_wrapper == Some(std::ptr::from_ref(expr) as usize)
            && matches!(expr.ty(), Type::Flexible(..))
            && let Ok(prim) = descriptor(&expr.ty())
            && matches!(prim.as_str(), "I" | "J")
        {
            let boxed = crate::lambda::boxed(&prim);
            if pushed == OBJECT_DESCRIPTOR {
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    boxed[1..boxed.len() - 1].to_owned(),
                ));
            }
            return Ok(boxed);
        }
        // A value class result of an erased generic call is not a `Number`: `println` takes the `Object` as it
        // is (kotlinc: `first(); getstatic; swap; println(Object)`, derived from kotlinc output, fixture
        // uprint15u13f1 `println(listOf(5u).first())`); any other use reads it as `checkcast UInt; unbox-impl`.
        // A value class of the module over a reference (`Sku(val code: String)`) is read the same way: the erased
        // `Object` is the boxed `Sku` (`xs[1].code`: `checkcast Sku; unbox-impl`, derived from kotlinc output, row
        // 15u39e10h); before, it was cast to `String` and `.code` printed `Sku(code=b)`. A platform `Id!` of a
        // Java call (`ArrayList<Id>.get`) is its lower bound.
        let value_ty = match expr.ty() {
            Type::Flexible(lower, _) => *lower,
            ty => ty,
        };
        let reference_value_class = is_value_class_type(&value_ty)
            && is_module_value_class(&value_ty)
            && !is_primitive_value_class(&value_ty);
        // An erased generic call whose bound is `Comparable` (`maxOf(Version(3), Version(5))`) is `Comparable` where
        // it is read: as `println`'s argument it is passed as it is (kotlinc: `maxOf; println(Object)`, no cast; row
        // 15u40c4a). Any other use is refused: kotlinc's cast to the value class is not lowered yet (row 15u40c4b).
        let erased_comparable = pushed.starts_with('L')
            && pushed != OBJECT_DESCRIPTOR
            && matches!(expr, Expr::Call { function, .. } if matches!(function.return_type, Type::Param { .. }));
        // A nullable value class over a primitive (`Pct?`) read from an erased `Object` stays its box: it is cast only,
        // and the reader unboxes it where it is not null (`checkcast Pct; dup; ifnull; unbox-impl` in a safe read,
        // `pm[k]?.value`; derived from kotlinc output, probe q1 of row 15u40f2a).
        if pushed == OBJECT_DESCRIPTOR
            && code.println_call != std::ptr::from_ref(expr) as usize
            && code.template_part != std::ptr::from_ref(expr) as usize
            && matches!(expr, Expr::Call { .. })
            && let Type::Class {
                id, nullable: true, ..
            } = &value_ty
            && is_module_value_class(&value_ty)
            && value_class_underlying(id).is_some_and(|u| !u.starts_with(['L', '[']))
        {
            code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
            return Ok(format!("L{};", id.internal_name()));
        }
        // A nullable value class of the module over a reference (`val single = onlyOne(listOf(b))`, `T?` with `T` =
        // `Sku`) read from an erased `Object`: cast to its class, then unboxed null-safely to its underlying
        // (`checkcast Sku; dup; ifnull; unbox-impl; goto; pop; aconst_null`), as kotlinc does; `println` takes the box
        // as it is (derived from kotlinc output, probe `a8`, sweep `d01`).
        if pushed == OBJECT_DESCRIPTOR
            && code.println_call != std::ptr::from_ref(expr) as usize
            && code.template_part != std::ptr::from_ref(expr) as usize
            && matches!(expr, Expr::Call { .. })
            && let Type::Class {
                id, nullable: true, ..
            } = &value_ty
            && is_module_value_class(&value_ty)
            && let Some(underlying) = value_class_underlying(id).filter(|u| u.starts_with('L'))
        {
            let null = code.new_label();
            let end = code.new_label();
            code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNULL, null));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                id.internal_name(),
                "unbox-impl".to_owned(),
                format!("(){underlying}"),
                false,
            ));
            code.insn(Insn::Jump(op::GOTO, end));
            code.mark(null);
            code.op(op::POP);
            code.op(op::ACONST_NULL);
            code.mark(end);
            return Ok(underlying);
        }
        if (is_primitive_value_class(&value_ty) || reference_value_class)
            && erased_comparable
            && code.println_call != std::ptr::from_ref(expr) as usize
        {
            return Err(format!(
                "line {}: a value class result of a generic call read as its bound is not lowered yet (row 15u40c4b)",
                expr.line()
            ));
        }
        if (is_primitive_value_class(&value_ty) || reference_value_class)
            && (pushed == OBJECT_DESCRIPTOR
                || (erased_comparable && code.println_call == std::ptr::from_ref(expr) as usize))
        {
            if code.println_call == std::ptr::from_ref(expr) as usize {
                return Ok(pushed);
            }
            let ty = value_ty;
            let Type::Class { id, .. } = &ty else {
                // Not reached from user input: a value class's type is a class type, as the checker builds it.
                unreachable!("a value class is a class type");
            };
            let underlying = value_class_underlying(id).unwrap_or_default();
            code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                id.internal_name(),
                "unbox-impl".to_owned(),
                format!("(){underlying}"),
                false,
            ));
            return Ok(underlying);
        }
        let wanted = descriptor(&expr.ty())?;
        if matches!(wanted.as_str(), "I" | "Z" | "C" | "J" | "D" | "F") {
            // A `FunctionN.invoke` given to an erased parameter keeps the `Object` it returns: no unboxing and no
            // reboxing (`list.addLast(op.apply(a, b))`; see the erased flag in `lambda::invoke`'s caller above).
            if erased_result
                && matches!(expr, Expr::Call { function, .. } if function.name == "invoke"
                    && matches!(&function.owner, Owner::Class(class) if class.package == "kotlin" && class.relative.starts_with("Function")))
            {
                return Ok(OBJECT_DESCRIPTOR.to_owned());
            }
            // A platform `Int!` result of a Java call stored in a local keeps its wrapper: kotlinc stores it
            // as it is (`invokestatic getInteger; astore_0`), with no check and no unboxing, and the local is
            // unboxed where it is read (derived from kotlinc output, probe `nul` of row 15r35aq15a).
            if boxed_store
                && matches!(expr, Expr::Call { function, .. } if matches!(function.origin, Origin::Java) && function.name != "valueOf")
                && matches!(expr.ty(), Type::Flexible(..))
            {
                return Ok(crate::lambda::boxed(&wanted));
            }
            // The result of a Java generic member that is a statement is popped as the `Object` it is: kotlinc
            // neither checks nor unboxes it (`map.put(k, 1)`, `map.merge(..) { }` on `Int` values; derived from
            // kotlinc output, `mapint15s4i9`).
            if code.discarded_java_call == std::ptr::from_ref(expr) as usize
                && let Expr::Call { function, .. } = expr
                && matches!(function.origin, Origin::Java)
            {
                return Ok(OBJECT_DESCRIPTOR.to_owned());
            }
            // A platform primitive of a Java generic call given to an erased type parameter is passed as the `Object`
            // it is, with no check and no unboxing (`raw_generic_argument`; kotlinc: `m.firstKey() to m.lastKey()`).
            if code.raw_generic_argument == Some(std::ptr::from_ref(expr) as usize) {
                return Ok(OBJECT_DESCRIPTOR.to_owned());
            }
            // A platform primitive of a Java call that is a string template part is appended as its `Object`, with no
            // check and no unboxing (`template::platform_wrapper_part`; row 15h242a).
            if code.template_part == std::ptr::from_ref(expr) as usize
                && template::platform_wrapper_part(expr)
            {
                return Ok(OBJECT_DESCRIPTOR.to_owned());
            }
            // The line written after an inline call's expansion stays at the unboxing's cast
            // (derived from kotlinc output: `?.let(check) == true`).
            let inline = function.flags.inline && function.flags.body_class.is_some();
            if inline {
                code.line_after_expansion = false;
            }
            // A platform result of a Java generic member (`Function<String, Int>.apply`) is checked under the
            // call's text before it is unboxed (kotlinc: `dup; checkNotNullExpressionValue("apply(...)")`).
            // A template part is read without the check (kotlinc: `checkcast Number; intValue; String.valueOf(I)`,
            // derived from kotlinc output, probe `platprint15s4i12`).
            if let Expr::Call { function, .. } = expr
                && code.template_part != std::ptr::from_ref(expr) as usize
                && code.keep_generic_wrapper != Some(std::ptr::from_ref(expr) as usize)
                && (matches!(function.origin, Origin::Java)
                    // A generic Kotlin call whose platform result is returned as a primitive is checked under
                    // its text too (`fun idcall(n: Int): Int = id(ai(n))`: `dup; ldc "id(...)";
                    // checkNotNullExpressionValue; checkcast Number; intValue`; derived from kotlinc output,
                    // probe `idp`, row 15s4i17a).
                    || (matches!(function.return_type, Type::Param { .. })
                        && matches!(expr.ty(), Type::Flexible(..))
                        && code.template_part != std::ptr::from_ref(expr) as usize)
                    || (code.println_call == std::ptr::from_ref(expr) as usize
                        && ((matches!(function.return_type, Type::Param { .. })
                            && matches!(expr.ty(), Type::Flexible(..)))
                            || (function.name == "getOrDefault"
                                && platform_text(expr).is_some()
                                && !is_stdlib_abstract_map_call(facades, expr))))
                    // `removeAt` of a Java list, directly or through a source subclass: a platform value of its
                    // erased result, checked under its text (row 15u42a6b6; `erased_number_read_checked`).
                    || (!is_nullable(&expr.ty()) && is_java_list_remove_at(facades, expr)))
                && matches!(
                    function.return_type,
                    Type::Flexible(..) | Type::Param { .. }
                )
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
                // A generic Kotlin call stored in an `Object` local is checked and kept as its `Object`
                // (`object_store_call`): no unboxing, no rebox.
                if code.object_store_call == Some(std::ptr::from_ref(expr) as usize) {
                    return Ok(OBJECT_DESCRIPTOR.to_owned());
                }
            }
            let unboxed = crate::lambda::unbox_result(code, &wanted);
            // That line is kotlinc's mark after the expansion: a constant compared next marks
            // nothing new.
            if inline {
                code.line_reset_at = None;
            }
            if let Some(line) = code.unbox_line.take() {
                code.line_again(line);
            }
            return unboxed;
        }
        // An inlined library call with a lambda leaves the value of the lambda, which has the call's
        // type. Otherwise the library's own erased value is cast to the call's type.
        if function.flags.inline
            && function.flags.body_class.is_some()
            && is_reference(&wanted)
            && wanted != OBJECT_DESCRIPTOR
            && !erased_result
        {
            let Expr::Call { args, .. } = expr else {
                // Not reached from user input: the `if let` above matched a call.
                unreachable!("matched as a call above");
            };
            let has_lambda = args.iter().any(|argument| {
                matches!(
                    argument,
                    Argument::Value(Expr::Lambda(_) | Expr::CallableReference { .. })
                )
            });
            let erased_value = std::mem::take(&mut code.expansion_erased_value);
            if has_lambda && !erased_value {
                return Ok(wanted);
            }
            // An array is cast by its descriptor, a class by its name.
            let internal = if wanted.starts_with('[') {
                wanted.clone()
            } else {
                wanted[1..wanted.len() - 1].to_owned()
            };
            code.erased_value_cast = erased_value.then_some(code.insns.len());
            code.insn(Insn::Type(op::CHECKCAST, internal));
            return Ok(wanted);
        }
    }
    Ok(pushed)
}

pub(super) fn expression_inner<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<String, String> {
    // A tail call of a `tailrec` function is a jump to the head (`tailrec.rs`).
    if let Some(plan) = crate::tailrec::planned(code, expr) {
        return crate::tailrec::tail_call(code, facades, expr, plan);
    }
    // A constant numeric operation or conversion is one value: kotlinc folds `2.5 + 2` to `ldc2_w 4.5`,
    // `2.5f * 2` to `ldc 5.0f` and `2.5.toInt()` to `iconst_2` (`folded_number`).
    // A constant `String` member is one value too: `"ab"[1]` is `bipush 98`, `"x".plus("y").length` is `iconst_2`
    // (`folded_string_member`; the `Char` and `Boolean` results keep their descriptor).
    // `(-1).toUInt()` is the `Int` constant of the unsigned value: the `UInt` constructor is const-evaluable, so
    // kotlinc writes `iconst_m1` and boxes it (`box-impl`), with no `constructor-impl` call (`sweep y31`).
    if let Some(value) = folded_unsigned_conversion(expr, facades) {
        code.push_int(value);
        return Ok("I".to_owned());
    }
    // `Double.equals(Double)` of two constants is folded to a `Boolean` (`(-0.0).equals(0.0)` is `iconst_0`, `NaN`
    // equals `NaN`). Derived from kotlinc output: fixture `dbleq15u38k`.
    // Kotlin: compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/transformer/IrConstTransformer.kt:runConstOptimizations
    if let Expr::Call {
        function,
        dispatch: Some(receiver),
        extension: None,
        args,
        safe: false,
        ..
    } = expr
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/Double")
        && function.name == "equals"
        && let [Argument::Value(other)] = args.as_slice()
        && let Some(value) = double_equals_fold(receiver, other, facades)
    {
        code.push_int(i32::from(value));
        return Ok("Z".to_owned());
    }
    if let Expr::Call { .. } | Expr::GetProperty { .. } = expr
        && let Some(value) = folded_string_call(expr, facades)
    {
        return Ok(match &value {
            Constant::Int(n) => {
                code.push_int(*n);
                match descriptor(&expr.ty())?.as_str() {
                    "C" => "C",
                    "Z" => "Z",
                    _ => "I",
                }
            }
            _ => {
                push_constant(code, &value, "Ljava/lang/String;");
                "Ljava/lang/String;"
            }
        }
        .to_owned());
    }
    if let Expr::Call { .. }
    | Expr::GetProperty {
        extension: Some(_), ..
    } = expr
        && let Some(value) = folded_call(expr, facades)
    {
        return Ok(match &value {
            Constant::Int(n) => {
                code.push_int(*n);
                match descriptor(&expr.ty())?.as_str() {
                    "B" => "B",
                    "S" => "S",
                    // A folded `Char` operator (`'a' + 1`) is its code, typed as `Char` for `println(C)`.
                    "C" => "C",
                    _ => "I",
                }
            }
            Constant::Long(_) => {
                push_constant(code, &value, "J");
                "J"
            }
            Constant::Float(_) => {
                push_constant(code, &value, "F");
                "F"
            }
            _ => {
                push_constant(code, &value, "D");
                "D"
            }
        }
        .to_owned());
    }
    match expr {
        // `x in lo..hi` on `Int`s is a value that kotlinc materializes.
        Expr::Call {
            function,
            dispatch: Some(range),
            args,
            in_operator,
            ..
        } if int_range_contains(&function.name, range, args, *in_operator).is_some()
            || indices_contains(&function.name, range, args, *in_operator).is_some() =>
        {
            condition_value(code, facades, expr)
        }
        Expr::Const { value, line, .. } => {
            // A constant marks its line (`visitConst`): after an inline call, whose expansion resets
            // kotlinc's last line, it writes the line again (`pick(p) { .. } + 1`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitConst
            if *line != 0 && code.source_reset_at == Some(code.line_count()) {
                let mapped = code.map_line(*line);
                code.line_mark(mapped);
            }
            constant(code, value)
        }
        Expr::GetLocal { id, .. }
            if code.backing_field.as_ref().is_some_and(|f| f.local == *id) =>
        {
            let field = code.backing_field.clone().expect("checked by the guard");
            backing_field_load(code, &field)
        }
        // A value class over a primitive that a lambda parameter holds is read as its box in a string template part
        // (`StringBuilder.append(Object)`, not unboxed; derived from kotlinc output, probe `s15u40e4`: `"v=$it"`).
        Expr::GetLocal { .. }
            if (code.template_part == std::ptr::from_ref(expr) as usize
                || code.println_call == std::ptr::from_ref(expr) as usize)
                && lambda_box_local(code, expr).is_some() =>
        {
            Ok(push_lambda_box(code, expr))
        }
        Expr::GetLocal { id, .. } => load_local(code, *id),
        Expr::Call {
            function,
            dispatch: None,
            extension: None,
            type_args,
            args,
            ty,
            ..
        } if function.name == "enumValueOf"
            && matches!(&function.owner, Owner::Package { package, facade: None } if package == "kotlin") =>
        {
            enum_value_of(code, facades, type_args, args, ty)
        }
        Expr::Call {
            function,
            dispatch: None,
            extension: None,
            type_args,
            args,
            ..
        } if function.name == "enumValues"
            && matches!(&function.owner, Owner::Package { package, facade: None } if package == "kotlin") =>
        {
            enum_values(code, type_args, args)
        }
        // `array.isArrayOf<T>()` (stdlib reified, a JVM intrinsic): the receiver is tested with `instanceof` of
        // `T[]`, with the receiver read in place, as kotlinc does, so a not-null receiver's test folds
        // (`iconst_1` for `ys.isArrayOf<Int>()` on `arrayOf(1, 2, 3)`). Derived from kotlinc output (sweep
        // `s15u24b`: `instanceof [Ljava/lang/Integer;`, `instanceof [Ljava/lang/String;`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IsArrayOf.kt:toCallable
        Expr::Call {
            function,
            dispatch: None,
            extension: Some(receiver),
            type_args,
            args,
            ..
        } if args.is_empty() && is_array_of_intrinsic(function) =>
        {
            is_array_of(code, facades, receiver, type_args)
        }
        Expr::Call {
            function,
            dispatch: None,
            extension: Some(receiver),
            type_args,
            args,
            line,
            safe: false,
            ..
        // An extension with a function parameter (a lambda, with its own `return`) is still a call: its
        // expansion does not lower the lambda's locals yet. A safe call (`p?.pick(..)`) tests its
        // receiver first (`safe_call_with`), then comes back here with the receiver on the stack.
        } if function.flags.inline
            && facades.inline(function).is_some() =>
        {
            crate::inline::expand_extension(
                code, facades, function, receiver, type_args, args, *line,
            )
        }
        Expr::Call {
            function,
            dispatch,
            extension: None,
            type_args,
            args,
            safe: false,
            line,
            ..
        } => {
            if dispatch.is_none()
                && function.name == "arrayOfNulls"
                && matches!(function.origin, Origin::Builtin)
                && let [Argument::Value(size)] = args.as_slice()
            {
                code.line(*line);
                return array_of_nulls(code, facades, size, &expr.ty());
            }
            // `emptyArray<T>()` is an array of size 0 of the reified element type (`iconst_0; anewarray`,
            // derived from kotlinc output: `anewarray String` for `emptyArray<String>()`).
            if dispatch.is_none()
                && function.name == "emptyArray"
                && matches!(function.origin, Origin::Builtin)
                && args.is_empty()
                && !has_type_parameter(&expr.ty())
            {
                code.line(*line);
                let array = descriptor(&expr.ty())?;
                let element = array
                    .strip_prefix('[')
                    .ok_or_else(|| format!("emptyArray of {array} is not lowered yet (row 15u24d)"))?
                    .to_owned();
                code.push_int(0);
                new_array(code, &element);
                return Ok(array);
            }
            // `print` of a kotlin.io overload is `System.out.print(message)`, the same inline shape as `println`
            // (`libraries/stdlib/jvm/src/kotlin/io/Console.kt:print`, every overload `@InlineOnly`, 9180ce6a), so it is
            // lowered as `println` is, with `print` as the method (derived from kotlinc output: `print("a")` is
            // `ldc; getstatic; swap; print(Object)`, `print(s.uppercase())` keeps its temporary). A value class is
            // boxed in a temporary as `println` does (`print(u)` of a `UInt` local, fixture uprint15u13f1).
            let print_call = dispatch.is_none()
                && function.name == "print"
                && matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.io")
                && matches!(args.as_slice(), [Argument::Value(_)]);
            if dispatch.is_none() && (is_println(function) || print_call) {
                // `println` is an inline function: kotlinc forgets its last line after it.
                let method = if print_call { "print" } else { "println" };
                let pushed = println(code, facades, args, *line, method);
                code.line_reset_at = Some(code.line_count());
                return pushed;
            }
            if dispatch.is_none() && function.flags.inline && function.flags.body_class.is_some() {
                return crate::library::expand(
                    code, facades, function, type_args, None, args, *line,
                );
            }
            // `array[i]` and `array[i] = v` on an array are its typed load and store.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:arrayMethods
            // (`ArrayGet`, `ArraySet`).
            if let Some(receiver) = dispatch
                && matches!(function.name.as_str(), "get" | "set")
                && let Some(pushed) = array_access(code, facades, receiver, &function.name, args)?
            {
                return Ok(pushed);
            }
            // An arithmetic operator on operands of different numeric kinds (`s + 1L`, `i + d`), see `mixed_arithmetic`.
            if let (Some(receiver), Owner::Class(class), [Argument::Value(argument)], Expr::Call { extension: None, .. }) =
                (dispatch, &function.owner, args.as_slice(), expr)
                && matches!(
                    class.internal_name().as_str(),
                    "kotlin/Int" | "kotlin/Short" | "kotlin/Byte" | "kotlin/Long" | "kotlin/Float" | "kotlin/Double"
                )
                && let Some(pushed) = mixed_arithmetic(code, facades, receiver, &function.name, argument, expr.line())?
            {
                return Ok(pushed);
            }
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && class.internal_name() == "kotlin/Long"
                && let Some(opcode) = long_operator(&function.name)
            {
                return long_operation(code, facades, receiver, args, opcode, expr.line());
            }
            // A `Double` operator on two primitive doubles is its JVM instruction.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/BinaryOp.kt
            if let (Some(receiver), Owner::Class(class), [Argument::Value(argument)]) =
                (dispatch, &function.owner, args.as_slice())
                && class.internal_name() == "kotlin/Double"
                && let Some(opcode) = double_operator(&function.name)
                && descriptor(&receiver.ty()).is_ok_and(|d| d == "D")
                && descriptor(&argument.ty()).is_ok_and(|d| d == "D")
            {
                // An erased generic member as either operand (`p.first * p.second` of a `Pair<Double, Double>`) is
                // unboxed through `Number` before the instruction, as kotlinc has it (row 15r35aq7c).
                let left_pushed = expression(code, facades, receiver)?;
                unbox_operator_left(code, receiver, left_pushed, "D")?;
                // The line is written again before the right operand after an inline left operand, as in `long_operation`.
                if expr.line() != 0 && expands_inline(receiver) {
                    let mapped = code.map_line(expr.line());
                    code.line_mark(mapped);
                }
                // The left operand is on the stack under the argument: an inline call in the argument spills it
                // (`a + xs.maxOf { it.toDouble() }`, fixture `spillop15u41a5`, as `long_operation`).
                code.operands.push("D".to_owned());
                let argument_pushed = expression(code, facades, argument);
                code.operands.pop();
                unbox_erased_part(code, argument, argument_pushed?, "D")?;
                if expr.line() != 0 && expands_inline(argument) {
                    let mapped = code.map_line(expr.line());
                    code.line_mark(mapped);
                }
                code.op(opcode);
                return Ok("D".to_owned());
            }
            // A `Float` operator on two primitive floats is its JVM instruction (`fload_0; fconst_2; fmul`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/BinaryOp.kt
            if let (Some(receiver), Owner::Class(class), [Argument::Value(argument)]) =
                (dispatch, &function.owner, args.as_slice())
                && class.internal_name() == "kotlin/Float"
                && let Some(opcode) = float_operator(&function.name)
                && descriptor(&receiver.ty()).is_ok_and(|d| d == "F")
                && descriptor(&argument.ty()).is_ok_and(|d| d == "F")
            {
                expression(code, facades, receiver)?;
                expression(code, facades, argument)?;
                code.op(opcode);
                return Ok("F".to_owned());
            }
            // A `Short`, `Byte` or `Char` operator with an `Int` operand is its int instruction; the result of
            // `Char.plus(Int)` is narrowed with `i2c` (derived from kotlinc output, fixture println15r44d).
            // Kotlin: libraries/stdlib/src/kotlin/Char.kt:plus (intrinsic, declared at line 24; `i2c` derived from kotlinc output)
            if let (Some(receiver), Owner::Class(class), [Argument::Value(argument)]) =
                (dispatch, &function.owner, args.as_slice())
                && let Some((opcode, result, narrow)) =
                    small_operator(&class.internal_name(), &function.name, receiver, argument)
            {
                expression(code, facades, receiver)?;
                expression(code, facades, argument)?;
                code.op(opcode);
                if let Some(narrow) = narrow {
                    code.op(narrow);
                }
                return Ok(result.to_owned());
            }
            // `it.toString()` of a `Nothing` receiver (a lambda over `Nothing`, `Check<Nothing>.map { it.toString() }`) is
            // `String.valueOf(Object)` of the receiver, not a call on `kotlin/Nothing`, which does not load (NoClassDefFoundError,
            // derived from kotlinc output, probe `t1`: `aload_1; invokestatic String.valueOf`).
            if let (Some(receiver), "toString", []) = (dispatch, function.name.as_str(), args.as_slice())
                && matches!(receiver.ty(), Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Nothing")
            {
                let pushed = expression(code, facades, receiver)?;
                if !pushed.starts_with('L') {
                    return Err("a `toString` of a `Nothing` value that is not a reference is not lowered yet (row 15u41c)".to_owned());
                }
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "java/lang/String".to_owned(),
                    "valueOf".to_owned(),
                    "(Ljava/lang/Object;)Ljava/lang/String;".to_owned(),
                    false,
                ));
                return Ok("Ljava/lang/String;".to_owned());
            }
            // `ai(n).toString()` of a platform `Int!` is `String.valueOf(Object)` of its wrapper: kotlinc does not
            // unbox it, so a `null` is `"null"` (derived from kotlinc output, fixture platop15r35aq8).
            if let (Some(receiver), "toString", []) = (dispatch, function.name.as_str(), args.as_slice())
                && platform_wrapper_primitive(receiver).is_some()
            {
                let pushed = platform_wrapper_operand(code, facades, receiver)?;
                if !pushed.starts_with('L') {
                    box_for(code, &pushed, &receiver.ty());
                }
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "java/lang/String".to_owned(),
                    "valueOf".to_owned(),
                    "(Ljava/lang/Object;)Ljava/lang/String;".to_owned(),
                    false,
                ));
                return Ok("Ljava/lang/String;".to_owned());
            }
            // `ai(n).hashCode()` of a platform `Int!` is `Object.hashCode` of its wrapper, as kotlinc has it.
            if let (Some(receiver), "hashCode", []) = (dispatch, function.name.as_str(), args.as_slice())
                && platform_wrapper_primitive(receiver).is_some()
            {
                let pushed = platform_wrapper_operand(code, facades, receiver)?;
                if !pushed.starts_with('L') {
                    box_for(code, &pushed, &receiver.ty());
                }
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    "java/lang/Object".to_owned(),
                    "hashCode".to_owned(),
                    "()I".to_owned(),
                    false,
                ));
                return Ok("I".to_owned());
            }
            // A `toString` of a primitive is `String.valueOf` of it, as kotlinc has it (`n.toString()` of an `Int`).
            if let (Some(receiver), Owner::Class(class), "toString", []) =
                (dispatch, &function.owner, function.name.as_str(), args.as_slice())
                && matches!(
                    class.internal_name().as_str(),
                    "kotlin/Int" | "kotlin/Long" | "kotlin/Double" | "kotlin/Float" | "kotlin/Char" | "kotlin/Boolean" | "kotlin/Short" | "kotlin/Byte"
                )
                // `Short` and `Byte` are `String.valueOf(I)`, as kotlinc has it (derived from kotlinc output, probe rem `r2`).
                && let Ok(primitive) = descriptor(&receiver.ty()).map(|d| match d.as_str() {
                    "S" | "B" => "I".to_owned(),
                    _ => d,
                })
                && matches!(primitive.as_str(), "I" | "J" | "D" | "F" | "C" | "Z")
            {
                let pushed = expression(code, facades, receiver)?;
                // A boxed receiver of its own wrapper (a safe call's temporary of `Int?`, or a local smart cast to `Int`)
                // is unboxed with its accessor, as kotlinc has it: `aload; dup; ifnull; intValue; String.valueOf(I)`
                // (derived from kotlinc output, probe `safeprim15u41e5a`; without it the verifier sees an `Integer`).
                let pushed = unbox_wrapper_receiver(code, pushed, &receiver.ty(), &primitive);
                // An erased generic read of a primitive type (`it.value` of a `Step<Int>`) is unboxed through `Number`
                // before `String.valueOf(I)`, as kotlinc has it (derived from kotlinc output, probe `st`: `checkcast
                // Number; intValue; String.valueOf(I)`). Without it the verifier sees an `Object` (sweep `d05`).
                unbox_erased_part(code, receiver, pushed, &primitive)?;
                // kotlinc writes the `String.valueOf` call on its own line after an inlined `also` receiver (row 15u36o2c).
                if matches!(receiver.as_ref(), Expr::Call { function: f, .. } if f.name == "also" && f.flags.inline) {
                    code.line_again(expr.line());
                }
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "java/lang/String".to_owned(),
                    "valueOf".to_owned(),
                    format!("({primitive})Ljava/lang/String;"),
                    false,
                ));
                return Ok("Ljava/lang/String;".to_owned());
            }
            // `hashCode()` of a primitive is its wrapper's static `hashCode` (`Long.hashCode(J)`).
            if let (Some(receiver), "hashCode", []) =
                (dispatch, function.name.as_str(), args.as_slice())
                && let Ok(primitive) = descriptor(&receiver.ty())
                && let Some(wrapper) = match primitive.as_str() {
                    "I" => Some("java/lang/Integer"),
                    "J" => Some("java/lang/Long"),
                    "D" => Some("java/lang/Double"),
                    "F" => Some("java/lang/Float"),
                    "C" => Some("java/lang/Character"),
                    "Z" => Some("java/lang/Boolean"),
                    "S" => Some("java/lang/Short"),
                    "B" => Some("java/lang/Byte"),
                    _ => None,
                }
            {
                let pushed = expression(code, facades, receiver)?;
                // The `value` of a Java map's entry is a platform `Int!`: kotlinc checks it under `<get-value>(...)`, casts
                // it to its wrapper and calls `Object.hashCode()` virtually (derived from kotlinc output, fixture
                // `javahashentry15u39e10a2b2aaaaaaa`: `checkNotNullExpressionValue; checkcast Integer; invokevirtual
                // Object.hashCode`). Not a `Number` read: that is the `Kotlin` map's erased `Int`.
                let entry = receiver.as_ref();
                if pushed == OBJECT_DESCRIPTOR
                    && matches!(entry, Expr::GetProperty { property: kt_front::fir::PropertyTarget::Property(symbol), .. } if symbol.name == "value" && matches!(symbol.ty, Type::Param { .. }))
                    && matches!(receiver_entry(entry), Some(id) if code.platform_loop_entries.contains(&id))
                {
                    code.insn(Insn::Type(op::CHECKCAST, wrapper.to_owned()));
                    code.insn(Insn::Method(
                        op::INVOKEVIRTUAL,
                        "java/lang/Object".to_owned(),
                        "hashCode".to_owned(),
                        "()I".to_owned(),
                        false,
                    ));
                    return Ok("I".to_owned());
                }
                // An erased generic read of a primitive type (`it.value` of a `Map.Entry<_, Int>`) is unboxed before
                // `Integer.hashCode(I)`, as kotlinc has it (derived from kotlinc output, probe `hashcodeentry15u39e10a2b2aaaaaa`:
                // `checkcast Number; intValue; Integer.hashCode(I)`). Without it the verifier sees an `Object`.
                unbox_erased_part(code, receiver, pushed, &primitive)?;
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    wrapper.to_owned(),
                    "hashCode".to_owned(),
                    format!("({primitive})I"),
                    false,
                ));
                return Ok("I".to_owned());
            }
            // `Int.compareTo(Int)` / `Long.compareTo(Long)` is `Intrinsics.compare`.
            if let (Some(receiver), Owner::Class(class), "compareTo", [Argument::Value(other)]) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && matches!(class.internal_name().as_str(), "kotlin/Int" | "kotlin/Long")
                && descriptor(&receiver.ty()).ok() == descriptor(&other.ty()).ok()
                && let Ok(prim) = descriptor(&receiver.ty())
                && matches!(prim.as_str(), "I" | "J")
            {
                let pushed = platform_receiver(code, facades, receiver, &prim)?;
                unbox_platform_operand(code, pushed, receiver, &prim, false)?;
                let pushed = expression(code, facades, other)?;
                unbox_platform_operand(code, pushed, other, &prim, true)?;
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "compare".to_owned(),
                    format!("({prim}{prim})I"),
                    false,
                ));
                return Ok("I".to_owned());
            }
            // `compareTo` of `Short`, `Byte`, `Char` and `Int` as `int`s, of `Long` with an `Int`, of `Float`s and
            // `Double`s: `Intrinsics.compare`, `Float.compare` or `Double.compare`, each operand converted to the
            // compared kind first (`Double.compareTo(Double)` is `Double.compare(DD)I`, derived from kotlinc output).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/CompareTo.kt (derived
            // from kotlinc output, probes mix2 `a9`, `b8`, `b9`, `c1`, `c2`, `f3`, mix4 `h8`)
            if let (Some(receiver), Owner::Class(class), "compareTo", [Argument::Value(other)], Expr::Call { extension: None, .. }) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
                expr,
            ) && matches!(
                class.internal_name().as_str(),
                "kotlin/Int" | "kotlin/Long" | "kotlin/Short" | "kotlin/Byte" | "kotlin/Char" | "kotlin/Float" | "kotlin/Double" | "kotlin/Boolean"
            ) && let (Ok(left), Ok(right)) = (descriptor(&receiver.ty()), descriptor(&other.ty()))
                && let Some(kind) = compare_kind(&left, &right)
            {
                let pushed = boxed_numeric_operand(code, facades, receiver, kind, false)?;
                // A `Boolean` wrapper (a smart-cast `Boolean?` of a safe call, an erased `List<Boolean?>` element) is
                // read with `booleanValue` before the compare (derived from kotlinc output, probe `bc`: `c` and `d`).
                let pushed = if kind == "Z" && pushed == crate::lambda::boxed("Z") {
                    unbox_wrapper(code, "Z")
                } else {
                    pushed
                };
                if !numeric_pushed(&pushed) && pushed != "Z" {
                    return Err("a `compareTo` on a boxed operand is not lowered yet (row 15r44f2)".to_owned());
                }
                convert_to_kind(code, &pushed, kind);
                code.operands.push(kind.to_owned());
                let pushed = boxed_numeric_operand(code, facades, other, kind, true);
                code.operands.pop();
                let pushed = pushed?;
                let pushed = if kind == "Z" && pushed == crate::lambda::boxed("Z") {
                    unbox_wrapper(code, "Z")
                } else {
                    pushed
                };
                if !numeric_pushed(&pushed) && pushed != "Z" {
                    return Err("a `compareTo` on a boxed operand is not lowered yet (row 15r44f2)".to_owned());
                }
                convert_to_kind(code, &pushed, kind);
                let (owner, desc) = match kind {
                    "I" => ("kotlin/jvm/internal/Intrinsics", "(II)I"),
                    "J" => ("kotlin/jvm/internal/Intrinsics", "(JJ)I"),
                    "F" => ("java/lang/Float", "(FF)I"),
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/CompareTo.kt
                    // (derived from kotlinc output, probe `bc`: `a(x, y)` is `iload_0; iload_1; Boolean.compare(ZZ)I`)
                    "Z" => ("java/lang/Boolean", "(ZZ)I"),
                    _ => ("java/lang/Double", "(DD)I"),
                };
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    owner.to_owned(),
                    "compare".to_owned(),
                    desc.to_owned(),
                    false,
                ));
                return Ok("I".to_owned());
            }
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && class.internal_name() == "kotlin/Int"
                && let Some(opcode) = int_operator(&function.name)
            {
                // An operation on constants, `const val`s among them, is folded (`K + PK`).
                if let Some(value) = constant_int_in(expr, Some(facades)) {
                    code.push_int(value);
                    return Ok("I".to_owned());
                }
                return int_operation(code, facades, receiver, args, opcode, expr.line());
            }
            // `+x` of an `Int` is `x` itself: no instruction (derived from kotlinc output, `refunary15u14a9b`:
            // `Int::unaryPlus` is `iload_1` in its `invoke`, and `f(x) = +x` is `iload_0; ireturn`). Row 15u14a9b.
            if let (Some(receiver), Owner::Class(class), "unaryPlus", []) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && class.internal_name() == "kotlin/Int"
            {
                let mut pushed = expression(code, facades, receiver)?;
                if pushed == crate::lambda::boxed("I") {
                    unbox_wrapper(code, "I");
                    pushed = "I".to_owned();
                }
                if pushed != "I" {
                    return Err("`unaryPlus` of a boxed `Int` is not lowered yet (row 15u14a9b)".to_owned());
                }
                return Ok("I".to_owned());
            }
            // `-x` of an `Int` is `ineg`.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:unaryFunForPrimitives
            if let (Some(receiver), Owner::Class(class), "unaryMinus", []) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && class.internal_name() == "kotlin/Int"
            {
                // A platform `Int!` call (`a()` of `fun a() = Integer.valueOf(3)`) is read with its wrapper's
                // accessor, `intValue`, with no null check, as kotlinc has it (derived from kotlinc output,
                // row 15r35aq7: `invokestatic a; intValue; ineg`).
                let mut pushed = platform_receiver(code, facades, receiver, "I")?;
                if pushed == crate::lambda::boxed("I") {
                    unbox_wrapper(code, "I");
                    pushed = "I".to_owned();
                }
                if pushed != "I" {
                    return Err("`unaryMinus` of a boxed `Int` is not lowered yet (row 15r35aq7)".to_owned());
                }
                code.op(op::INEG);
                return Ok("I".to_owned());
            }
            // `-x` of a platform `Long!` is its `longValue` then `lneg`, as kotlinc has it (derived from kotlinc
            // output, fixture platop15r35aq8's `-al(..)` probe).
            if let (Some(receiver), Owner::Class(class), "unaryMinus", []) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && class.internal_name() == "kotlin/Long"
                && platform_wrapper_primitive(receiver) == Some("J")
            {
                let pushed = platform_receiver(code, facades, receiver, "J")?;
                if unbox_platform_operand(code, pushed, receiver, "J", false)? != "J" {
                    return Err("a `unaryMinus` of a platform `Long!` is not lowered yet".to_owned());
                }
                code.op(op::LNEG);
                return Ok("J".to_owned());
            }
            // `-2.5` is one constant: kotlinc folds a negated `Double` or `Float` literal (`ldc2_w -2.5`), with
            // no `dneg` or `fneg` after the literal (derived from kotlinc output, probe `abs(-2.5)`).
            if let (Some(Expr::Const { value: kt_front::fir::Constant::Double(number), .. }), Owner::Class(class), "unaryMinus", []) = (
                dispatch.as_deref(),
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && class.internal_name() == "kotlin/Double"
            {
                push_constant(code, &Constant::Double(-number), "D");
                return Ok("D".to_owned());
            }
            if let (Some(Expr::Const { value: kt_front::fir::Constant::Float(number), .. }), Owner::Class(class), "unaryMinus", []) = (
                dispatch.as_deref(),
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && class.internal_name() == "kotlin/Float"
            {
                push_constant(code, &Constant::Float(-number), "F");
                return Ok("F".to_owned());
            }
            // `-x` of a `Short` or `Byte` is `ineg` (an `Int`), of a `Long`, `Float` or `Double` its `lneg`, `fneg`,
            // `dneg`. Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Not.kt (derived
            // from kotlinc output, probes mix2 `b3`..`b5`, mix3 `e5`, `e6`)
            if let (Some(receiver), Owner::Class(class), "unaryMinus", []) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && matches!(
                class.internal_name().as_str(),
                "kotlin/Short" | "kotlin/Byte" | "kotlin/Long" | "kotlin/Float" | "kotlin/Double"
            ) && let Ok(desc) = descriptor(&receiver.ty())
                && let Some((negate, result)) = match desc.as_str() {
                    "S" | "B" => Some((op::INEG, "I")),
                    "J" => Some((op::LNEG, "J")),
                    "F" => Some((op::FNEG, "F")),
                    "D" => Some((op::DNEG, "D")),
                    _ => None,
                }
            {
                let pushed = boxed_numeric_operand(code, facades, receiver, result, false)?;
                if !numeric_pushed(&pushed) {
                    return Err("`unaryMinus` of a boxed operand is not lowered yet (row 15r44f2)".to_owned());
                }
                convert_to_kind(code, &pushed, result);
                code.op(negate);
                return Ok(result.to_owned());
            }
            // `x.inv()` of an `Int` is `iconst_m1; ixor`, of a `Long` is `ldc2_w -1; lxor`
            // (kotlinc output, probe bits: `Int.inv` and `Long.inv`).
            if let (Some(receiver), Owner::Class(class), "inv", []) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && matches!(
                (class.internal_name().as_str(), descriptor(&receiver.ty()).as_deref()),
                ("kotlin/Int", Ok("I")) | ("kotlin/Long", Ok("J"))
            ) {
                let long = class.internal_name() == "kotlin/Long";
                expression(code, facades, receiver)?;
                if long {
                    push_constant(code, &kt_asm::symbols::Constant::Long(-1), "J");
                    code.op(op::LXOR);
                    return Ok("J".to_owned());
                }
                code.push_int(-1);
                code.op(op::IXOR);
                return Ok("I".to_owned());
            }
            // `x.inc()` and `x.dec()` of a primitive: `+1` or `-1` in its kind, narrowed for `Short`, `Byte` and
            // `Char` (kotlinc output, probes mix3 `e1`..`e4`, `e7`, `e8`, mix4 `h2`..`h5`: `iconst_1; iadd; i2s`,
            // `lconst_1; ladd`, `fconst_1; fadd`, `ldc -1.0f; fadd`, `dconst_1; dadd`, `ldc2_w -1.0; dadd`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:unaryFunForPrimitives
            if let (Some(receiver), Owner::Class(class), "inc" | "dec", []) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && matches!(
                class.internal_name().as_str(),
                "kotlin/Int" | "kotlin/Short" | "kotlin/Byte" | "kotlin/Char" | "kotlin/Long" | "kotlin/Float" | "kotlin/Double"
            ) && let Ok(desc) = descriptor(&receiver.ty())
                && numeric_pushed(&desc)
            {
                let delta: i64 = if function.name == "inc" { 1 } else { -1 };
                let pushed = boxed_numeric_operand(code, facades, receiver, &desc, false)?;
                if !numeric_pushed(&pushed) {
                    return Err("`inc`/`dec` of a boxed operand is not lowered yet (row 15r44f2)".to_owned());
                }
                return Ok(match desc.as_str() {
                    "J" => {
                        push_constant(code, &kt_asm::symbols::Constant::Long(delta), "J");
                        code.op(op::LADD);
                        "J".to_owned()
                    }
                    "F" => {
                        push_constant(code, &kt_asm::symbols::Constant::Float(delta as f32), "F");
                        code.op(op::FADD);
                        "F".to_owned()
                    }
                    "D" => {
                        push_constant(code, &kt_asm::symbols::Constant::Double(delta as f64), "D");
                        code.op(op::DADD);
                        "D".to_owned()
                    }
                    narrow => {
                        code.push_int(delta as i32);
                        code.op(op::IADD);
                        match narrow {
                            "S" => {
                                code.op(op::I2S);
                                "S".to_owned()
                            }
                            "B" => {
                                code.op(op::I2B);
                                "B".to_owned()
                            }
                            "C" => {
                                code.op(op::I2C);
                                "C".to_owned()
                            }
                            _ => "I".to_owned(),
                        }
                    }
                });
            }
            // `a and b`, `a or b`, `a xor b` of `Boolean`s: both values, then the `int` operation.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:binaryOp
            if let (Some(receiver), Owner::Class(class), [Argument::Value(argument)]) =
                (dispatch, &function.owner, args.as_slice())
                && class.internal_name() == "kotlin/Boolean"
                && let Some(opcode) = match function.name.as_str() {
                    "and" => Some(op::IAND),
                    "or" => Some(op::IOR),
                    "xor" => Some(op::IXOR),
                    _ => None,
                }
            {
                if expression(code, facades, receiver)? != "Z"
                    || expression(code, facades, argument)? != "Z"
                {
                    return Err("a Boolean operator on another value is not lowered yet".to_owned());
                }
                code.op(opcode);
                return Ok("Z".to_owned());
            }
            if let (Some(Expr::GetLocal { id, .. }), "invoke") =
                (dispatch.as_deref(), function.name.as_str())
                && let Some((marker, lambda)) = code.params.get(id).cloned()
            {
                return crate::inline::invoke_lambda(code, facades, marker, &lambda, args, *line);
            }
            if let (Some(left), Owner::Class(class), "plus", [Argument::Value(right)]) = (
                dispatch.as_deref(),
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && class.internal_name() == "kotlin/String"
            {
                let mut parts = Vec::new();
                string_operands(left, &mut parts);
                string_operands(right, &mut parts);
                return template(code, facades, &parts, *line);
            }
            if let (Some(receiver), "invoke") = (dispatch, function.name.as_str())
                && matches!(&function.owner, Owner::Class(class) if class.package == "kotlin"
                    && class.relative.starts_with("Function"))
            {
                // `println(f(null))` of a nullable value class over a reference passes the `invoke` `Object` as it is
                // (row 15u35g2bda).
                // A `Function2` result given to an `Object` parameter (`list.addLast(op.apply(a, b))` with
                // `ArrayDeque<Int>`) is passed as the `Object` it returns: kotlinc coerces a call's value to the
                // parameter's JVM type only, so no `checkcast Number; intValue; Integer.valueOf` (derived from
                // kotlinc output, fixture `invokeobject15u35d4`; kotlinc `-Xno-optimize` shows the same bytes, so
                // this is not the boxing-elimination pass. Upstream source not checked at the pin (derived from kotlinc).
                let erased = code.erased_result
                    || code.println_call == std::ptr::from_ref(expr) as usize
                        && matches!(&expr.ty(), Type::Class { id, nullable: true, .. }
                            if is_module_value_class(&expr.ty())
                                && value_class_underlying(id).is_some_and(|u| u.starts_with('L')));
                return crate::lambda::invoke(
                    code,
                    facades,
                    receiver,
                    function,
                    args,
                    &expr.ty(),
                    *line,
                    erased,
                );
            }
            // A member is expanded on an object (its receiver is stored, as kotlinc does), and a companion's
            // or a class's member is still called; a `noinline` lambda used as a value is not lowered yet.
            let object_receiver = true;
            if object_receiver && function.flags.inline && facades.inline(function).is_some() {
                return crate::inline::expand(
                    code,
                    facades,
                    function,
                    dispatch.as_deref(),
                    type_args,
                    args,
                    *line,
                );
            }
            // A conversion of a primitive (`n.toByte()`) is its conversion instruction, as kotlinc has it.
            if let (Some(receiver), Origin::Builtin | Origin::Kotlin, Owner::Class(_)) =
                (dispatch, &function.origin, &function.owner)
                && args.is_empty()
                && let Some(target) = primitive_conversion_target(&function.name)
                && let Ok(source) = descriptor(&receiver.ty())
                && matches!(source.as_str(), "I" | "J" | "F" | "D" | "B" | "S" | "C")
            {
                // A conversion of a constant `Int` expression (including a `const val`) is folded
                // (`0x8b.toByte()`, `MAX_DECOMPRESSED_SIZE.toLong()`).
                if let Some(number) = constant_int_in(receiver, Some(facades)) {
                    match target {
                        "B" => {
                            code.push_int(i32::from(number as i8));
                            return Ok(target.to_owned());
                        }
                        "S" => {
                            code.push_int(i32::from(number as i16));
                            return Ok(target.to_owned());
                        }
                        "C" => {
                            code.push_int(i32::from(number as u16));
                            return Ok(target.to_owned());
                        }
                        "I" => {
                            code.push_int(number);
                            return Ok(target.to_owned());
                        }
                        "J" => {
                            push_constant(code, &Constant::Long(i64::from(number)), "J");
                            return Ok(target.to_owned());
                        }
                        "F" => {
                            push_constant(code, &Constant::Float(number as f32), "F");
                            return Ok(target.to_owned());
                        }
                        "D" => {
                            push_constant(code, &Constant::Double(f64::from(number)), "D");
                            return Ok(target.to_owned());
                        }
                        _ => {}
                    }
                }
                let pushed = platform_receiver(code, facades, receiver, &source)?;
                let pushed = unbox_platform_operand(code, pushed, receiver, &source, false)?;
                // An erased receiver of a primitive type (`e.value.toDouble()` of a `Map.Entry<String, Int>`) is read
                // as its primitive first: `checkcast Number; intValue; i2d`, derived from kotlinc output (probes `n1`,
                // `d1`..`d3`).
                let pushed = erased_number_read(code, receiver, &pushed, &source);
                // A receiver that is a `Char.code` read reset kotlinc's last line, so the conversion's line is
                // marked again before its instruction (`h xor ch.code.toLong()` has `line 8: 34` at the `i2l`,
                // derived from kotlinc output: probe `s2`, sweep `a19`).
                if *line != 0 && code.char_code_reset_at == Some(code.line_count()) {
                    let mapped = code.map_line(*line);
                    code.line_mark(mapped);
                }
                // An inline call receiver (`list.sumOf { it }.toLong()`) resets kotlinc's last line too, so the
                // conversion's line is marked again even when the last entry is that line (derived from kotlinc
                // output, probe `p1`: `line 9: 67` at the `i2l`).
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
                if *line != 0
                    && expands_inline(receiver)
                    && (code.source_reset_at == Some(code.line_count())
                        || code.line_reset_at == Some(code.line_count()))
                {
                    let mapped = code.map_line(*line);
                    code.line_mark(mapped);
                }
                convert_primitive(code, &pushed, target);
                return Ok(target.to_owned());
            }
            if let (None, Owner::Local(key)) = (dispatch, &function.owner) {
                return call_local(code, facades, function, *key, None, args);
            }
            if let (None, Origin::Source { file }, Owner::Package { .. }) =
                (dispatch, &function.origin, &function.owner)
            {
                return call_source_function(code, facades, function, *file, args, *line);
            }
            if let (
                None,
                Owner::Package {
                    facade: Some(facade),
                    ..
                },
            ) = (dispatch, &function.owner)
            {
                // A top-level function of a library is a static method of its facade class.
                return call_static(code, facades, function, &facade.clone(), args, *line);
            }
            // `a..b` on primitives (`Int.rangeTo(Int)`, `Long.rangeTo(Long)`, `Char.rangeTo(Char)`):
            // `new kotlin/ranges/{Int,Long,Char}Range(a, b)`.
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && function.name == "rangeTo"
                && let [Argument::Value(end)] = args.as_slice()
                && let Some((range_class, elem_desc)) = match class.internal_name().as_str() {
                    "kotlin/Int" => Some(("kotlin/ranges/IntRange", "I")),
                    "kotlin/Long" => Some(("kotlin/ranges/LongRange", "J")),
                    "kotlin/Char" => Some(("kotlin/ranges/CharRange", "C")),
                    _ => None,
                }
                && descriptor(&end.ty()).as_deref() == Ok(elem_desc)
            {
                code.insn(Insn::Type(op::NEW, range_class.to_owned()));
                code.op(op::DUP);
                expression(code, facades, receiver)?;
                expression(code, facades, end)?;
                code.insn(Insn::Method(
                    op::INVOKESPECIAL,
                    range_class.to_owned(),
                    "<init>".to_owned(),
                    format!("({elem_desc}{elem_desc})V"),
                    false,
                ));
                return Ok(format!("L{range_class};"));
            }
            // `a..<b` on primitives (`Int.rangeUntil(Int)`) is the library's `until` extension
            // (derived from kotlinc output: `RangesKt.until(II)`, `UriKt.normalizePath`).
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && function.name == "rangeUntil"
                && let [Argument::Value(end)] = args.as_slice()
                && let Some((range_class, elem_desc)) = match class.internal_name().as_str() {
                    "kotlin/Int" => Some(("kotlin/ranges/IntRange", "I")),
                    "kotlin/Long" => Some(("kotlin/ranges/LongRange", "J")),
                    "kotlin/Char" => Some(("kotlin/ranges/CharRange", "C")),
                    _ => None,
                }
                && descriptor(&end.ty()).as_deref() == Ok(elem_desc)
            {
                expression(code, facades, receiver)?;
                expression(code, facades, end)?;
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/ranges/RangesKt".to_owned(),
                    "until".to_owned(),
                    format!("({elem_desc}{elem_desc})L{range_class};"),
                    false,
                ));
                return Ok(format!("L{range_class};"));
            }
            // `Boolean.not()` (`!flag`, `predicate(x).not()`): branch to 1 or 0, as kotlinc compiles it.
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && class.internal_name() == "kotlin/Boolean"
                && function.name == "not"
                && args.is_empty()
            {
                let pushed = expression(code, facades, receiver)?;
                // A `Boolean` read from a type parameter (`!pair.second` of `Pair<String, Boolean>`) is the erased
                // `Object`: it is cast and unboxed first (`checkcast Boolean; booleanValue`), as kotlinc has it
                // (derived from kotlinc output, probe `z1`: `invokevirtual Pair.getSecond; checkcast; booleanValue; ifne`).
                if pushed == OBJECT_DESCRIPTOR
                    && matches!(receiver.ty(), Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Boolean")
                {
                    code.insn(Insn::Type(op::CHECKCAST, "java/lang/Boolean".to_owned()));
                    code.insn(Insn::Method(
                        op::INVOKEVIRTUAL,
                        "java/lang/Boolean".to_owned(),
                        "booleanValue".to_owned(),
                        "()Z".to_owned(),
                        false,
                    ));
                }
                let is_false = code.new_label();
                let end = code.new_label();
                code.insn(Insn::Jump(op::IFNE, is_false));
                code.op(op::ICONST_1);
                code.insn(Insn::Jump(op::GOTO, end));
                code.mark(is_false);
                code.op(op::ICONST_0);
                code.mark(end);
                return Ok("Z".to_owned());
            }
            // `Any?.toString()` on a nullable (not platform/flexible) receiver is `String.valueOf(Object)`;
            // a type parameter with a nullable bound (`T`, `T : CharSequence?`) is such a receiver
            // (derived from kotlinc output: `t.toString()` of `T : CharSequence?` is `String.valueOf`).
            if let Some(receiver) = dispatch
                && function.name == "toString"
                && args.is_empty()
                && (receiver.ty().is_marked_nullable()
                    || matches!(receiver.ty(), Type::Param { .. }) && is_nullable(&receiver.ty()))
            {
                expression(code, facades, receiver)?;
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "java/lang/String".to_owned(),
                    "valueOf".to_owned(),
                    "(Ljava/lang/Object;)Ljava/lang/String;".to_owned(),
                    false,
                ));
                return Ok("Ljava/lang/String;".to_owned());
            }
            // `hashCode()` on a nullable receiver resolves to the stdlib `@InlineOnly fun Any?.hashCode(): Int =
            // this?.hashCode() ?: 0`, which kotlinc inlines: `dup; ifnull L; invokevirtual Object.hashCode; goto end;
            // L: pop; iconst_0; end`. A statement's value is popped in each branch and nothing is left (derived from
            // kotlinc output, probe hashnull15u38x1b; Kotlin: stdlib `commonMain/kotlin/util/HashCode.kt` of the 2.4.21
            // sources jar). A `String?` or `Int?` receiver is `Object.hashCode` too.
            if let Some(receiver) = dispatch
                && function.name == "hashCode"
                && args.is_empty()
                && (receiver.ty().is_marked_nullable()
                    || matches!(receiver.ty(), Type::Param { .. }) && is_nullable(&receiver.ty()))
            {
                let discarded = std::mem::take(&mut code.call_discarded);
                expression(code, facades, receiver)?;
                let null = code.new_label();
                let end = code.new_label();
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNULL, null));
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    "java/lang/Object".to_owned(),
                    "hashCode".to_owned(),
                    "()I".to_owned(),
                    false,
                ));
                if discarded {
                    code.op(op::POP);
                }
                code.insn(Insn::Jump(op::GOTO, end));
                code.mark(null);
                code.op(op::POP);
                if !discarded {
                    code.op(op::ICONST_0);
                }
                code.mark(end);
                // The value's line is written again after the expansion (kotlinc's `markLineNumber` after an inline
                // expansion); a discarded statement only resets its last line, so the statement's own mark is written.
                if discarded {
                    code.line_reset_at = Some(code.line_count());
                    return Ok("V".to_owned());
                }
                code.line_again(*line);
                return Ok("I".to_owned());
            }
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && class.internal_name() == "kotlin/Any"
                && matches!(function.name.as_str(), "toString" | "hashCode" | "equals")
                && descriptor(&receiver.ty())
                    .is_ok_and(|d| d.starts_with('L') && d != "Ljava/lang/Object;")
            {
                // A member of `Any` on a class value is called on the class, as kotlinc names it.
                return call_member(
                    code,
                    facades,
                    receiver,
                    function,
                    &class.internal_name(),
                    args,
                    *line,
                );
            }
            // `equals` on a primitive receiver: kotlinc boxes the receiver and the argument (`Integer.valueOf`, the
            // argument's own boxing when it is a primitive), then calls `Object.equals` (derived from kotlinc output,
            // probes `f1`, `f1b`: `iload; Integer.valueOf; aload; invokevirtual Object.equals`).
            if let (Some(receiver), Origin::Builtin, Owner::Class(class), Expr::Call { extension: None, .. }, [Argument::Value(argument)]) =
                (dispatch, &function.origin, &function.owner, expr, args.as_slice())
                && function.name == "equals"
                && matches!(
                    class.internal_name().as_str(),
                    "kotlin/Short" | "kotlin/Byte" | "kotlin/Char" | "kotlin/Float" | "kotlin/Int" | "kotlin/Long" | "kotlin/Double" | "kotlin/Boolean"
                )
                && descriptor(&receiver.ty()).is_ok_and(|d| matches!(d.as_str(), "S" | "B" | "C" | "F" | "I" | "J" | "D" | "Z"))
            {
                let pushed = expression(code, facades, receiver)?;
                crate::lambda::box_value(code, &pushed);
                let argument_pushed = expression(code, facades, argument)?;
                crate::lambda::box_value(code, &argument_pushed);
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    "java/lang/Object".to_owned(),
                    "equals".to_owned(),
                    "(Ljava/lang/Object;)Z".to_owned(),
                    false,
                ));
                return Ok("Z".to_owned());
            }
            // A member of a primitive that no lowering above takes (`Short.shl`, `Char.times`, `Double.compareTo` of
            // a `Float`...) is not a method of its class: kotlinc inlines it, and a call to the class is a
            // `NoSuchMethodError`. It is refused, not emitted (row 15r44f).
            if let (Some(receiver), Origin::Builtin, Owner::Class(class), Expr::Call { extension: None, .. }) =
                (dispatch, &function.origin, &function.owner, expr)
                && matches!(
                    class.internal_name().as_str(),
                    "kotlin/Short" | "kotlin/Byte" | "kotlin/Char" | "kotlin/Float" | "kotlin/Int" | "kotlin/Long" | "kotlin/Double" | "kotlin/Boolean"
                )
                && descriptor(&receiver.ty()).is_ok_and(|d| matches!(d.as_str(), "S" | "B" | "C" | "F" | "I" | "J" | "D" | "Z"))
            {
                return Err(format!(
                    "`{}.{}` on a primitive is not lowered yet (row 15r44f)",
                    class.internal_name(),
                    function.name
                ));
            }
            if let (
                Some(receiver),
                Origin::Source { .. } | Origin::Java | Origin::Kotlin | Origin::Builtin,
                Owner::Class(class),
            ) = (dispatch, &function.origin, &function.owner)
            {
                // An `Any` member called on an `Any` value is no type operator, so the position of the
                // last one lowered inside the value stays (derived from kotlinc output, `curltemp15g6ec`:
                // `body.toString()` of a `body: Any` argument leaves the line of the chain's `append`).
                // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:visitTypeOperator
                let any_member_on_any = class.internal_name() == "kotlin/Any"
                    && matches!(function.name.as_str(), "toString" | "hashCode" | "equals")
                    && descriptor(&receiver.ty()).is_ok_and(|d| d == "Ljava/lang/Object;");
                let outer_type_op = code.type_op_line;
                let pushed = call_member(
                    code,
                    facades,
                    receiver,
                    function,
                    &class.internal_name(),
                    args,
                    *line,
                )?;
                if any_member_on_any {
                    code.type_op_line = outer_type_op;
                }
                return Ok(pushed);
            }
            if let (None, Origin::Java, Owner::Class(class)) =
                (dispatch, &function.origin, &function.owner)
            {
                return call_static(code, facades, function, &class.internal_name(), args, *line);
            }
            // A `@JvmStatic` member of a companion is called on the companion object, which the outer
            // class holds in its field.
            if let (None, Origin::Source { .. }, Owner::Class(class)) =
                (dispatch, &function.origin, &function.owner)
                && function.flags.jvm_static
                && facades.companion_of(&class.internal_name()).is_some()
            {
                return call_companion_static(
                    code,
                    facades,
                    function,
                    &class.internal_name(),
                    args,
                    *line,
                );
            }
            // A primitive array builtin of the stdlib (`byteArrayOf(...)`) is the array of its
            // elements, made as a `vararg` is.
            if let (
                None,
                Origin::Builtin,
                Owner::Package {
                    package,
                    facade: None,
                },
            ) = (dispatch, &function.origin, &function.owner)
                && package == "kotlin"
                && (function.name.ends_with("ArrayOf") || function.name == "arrayOf")
                && let [Argument::Vararg(elements, element)] = args.as_slice()
            {
                // The element class is the call's type argument, explicit or inferred (`arrayOf<Any>(1)` is
                // `Object[]`, `val a: Array<Any> = arrayOf(1)` too), as `vararg_array` takes it for other
                // calls. Derived from kotlinc output (`anewarray` of the type argument), upstream not fetched.
                vararg_array(code, facades, function, elements, element.as_ref())?;
                return descriptor(&expr.ty());
            }
            // A `@JvmStatic` member, or a static of a source class such as an enum's `valueOf`.
            if let (None, Origin::Source { .. }, Owner::Class(_)) =
                (dispatch, &function.origin, &function.owner)
                && (function.flags.jvm_static || function.flags.is_static)
            {
                return call_static_member(code, facades, function, args, *line);
            }
            Err(format!(
                "unsupported call of `{}` at line {} {:?} {:?} {}",
                function.name,
                expr.line(),
                function.origin,
                function.owner,
                dispatch.is_some()
            ))
        }
        Expr::Template { parts, line } => {
            let mut flat: Vec<&Expr<'a>> = Vec::new();
            for part in parts {
                string_operands(part, &mut flat);
            }
            template(code, facades, &flat, *line)
        }
        Expr::This {
            target: kt_front::fir::ThisTarget::Class(class),
            ..
        } => load_this(code, class),
        Expr::This {
            target: kt_front::fir::ThisTarget::Receiver(key),
            ty,
            ..
        } => load_receiver(code, *key, ty),
        // `Array(n) { init }` and `IntArray(n) { init }`: a loop that stores `init(i)` in each element
        // (`array_constructor`).
        Expr::New {
            constructor,
            args,
            ty,
            line,
            ..
        } if args.len() == 2 && is_array_constructor(constructor) => {
            array_constructor(code, facades, args, ty, *line)
        }
        // A primitive array's constructor makes the array of its size (`ByteArray(3)`: `newarray`).
        Expr::New {
            constructor, args, ..
        } if primitive_array_type(constructor).is_some() => {
            let (element, type_code) =
                primitive_array_type(constructor).expect("the guard matches a primitive array");
            let [Argument::Value(size)] = args.as_slice() else {
                return Err(format!("{element}: an array constructor takes its size"));
            };
            if expression(code, facades, size)? != "I" {
                return Err("an array size that is not an Int is not lowered yet".to_owned());
            }
            code.insn(Insn::IntOp(op::NEWARRAY, type_code));
            Ok(format!("[{element}"))
        }
        Expr::New {
            constructor,
            args,
            ty,
            line,
            outer,
            captured,
            ..
        } => new_instance(
            code,
            facades,
            constructor,
            args,
            ty,
            *line,
            outer.as_deref(),
            captured,
        ),
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            target,
            ..
        } => {
            let pushed = expression(code, facades, operand)?;
            let wanted = descriptor(target)?;
            if pushed == wanted {
                return Ok(wanted);
            }
            // A primitive local read through a smart cast to a reference type (`i as T` or `i as Any` twice: the
            // flow fact makes the second read a reference, but the slot is still an `int`) is boxed, then cast to
            // the type unless the wrapper is that type already, as the first read is. Derived from kotlinc output,
            // probes w9 (`iload_1; Integer.valueOf; checkcast Object` for both reads), w7 and w8 (`checkcast Number`,
            // `checkcast Comparable`, none for `Int?`), row 15u40j4a1.
            if wanted.starts_with('L')
                && matches!(pushed.as_str(), "I" | "Z" | "C" | "J" | "D" | "F" | "B" | "S")
            {
                let boxed_as = crate::lambda::box_value(code, &pushed);
                if boxed_as != wanted {
                    code.insn(Insn::Type(op::CHECKCAST, class_internal_name(target)?));
                }
                return Ok(wanted);
            }
            if !wanted.starts_with('L') {
                // A boxed value class (`Duration?`) smart cast to its non-null type is unboxed with the
                // class's `unbox-impl`, not with its underlying wrapper (derived from kotlinc output:
                // `req.maxAge?.let { age > it }` reads `Duration.unbox-impl()J`).
                // A value class read through `is` (`x is Flags` then `x.bits`) is the erased `Object`, which is cast
                // to the class first (`checkcast Flags; unbox-impl`, derived from kotlinc output, fixture `isvalue15u40b`).
                if let Type::Class { id, nullable: false, .. } = target
                    && value_class_underlying(id).as_deref() == Some(wanted.as_str())
                    && (pushed == format!("L{};", id.internal_name())
                        || pushed == OBJECT_DESCRIPTOR)
                {
                    if pushed == OBJECT_DESCRIPTOR {
                        code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
                    }
                    code.insn(Insn::Method(
                        op::INVOKEVIRTUAL,
                        id.internal_name(),
                        "unbox-impl".to_owned(),
                        format!("(){wanted}"),
                        false,
                    ));
                    return Ok(wanted);
                }
                // A boxed value that is known to be non-null is unboxed to its primitive, by its
                // wrapper's own accessor when it is that wrapper (`Long?` is `Long.longValue`).
                // A `var` `Int?` local smart cast to `Int` inside an inlined lambda is read through `Number`, not its
                // wrapper: kotlinc has the local as an erased `Object` there (`aload_0; checkcast Number; intValue`
                // for `var y: Int? = null; y = 4; run { println(y + 1) }`). Derived from kotlinc output, row 15u47ada
                // (sweep `s15u12c`). A `val` and a read outside the lambda keep the wrapper's accessor.
                if wanted == "I"
                    && code.inline_lambda_depth > 0
                    && matches!(operand.as_ref(), Expr::GetLocal { id, .. } if code.var_locals.contains(id))
                    && crate::lambda::boxed(&wanted) == pushed
                {
                    return crate::lambda::unbox_result(code, &wanted);
                }
                if crate::lambda::boxed(&wanted) == pushed {
                    let length = code.insns.len();
                    unbox_wrapper(code, &wanted);
                    // The value is that wrapper already: no cast.
                    code.insns.remove(length);
                    return Ok(wanted);
                }
                return crate::lambda::unbox_result(code, &wanted);
            }
            // A value class over a reference cast from `Any` is checked and unboxed (`a as Sku` is `checkcast Sku;
            // unbox-impl`; a nullable one keeps its `null`). Derived from kotlinc output, probe grid, row 15u40f.
            if let Type::Class { id, nullable, .. } = target
                && pushed == OBJECT_DESCRIPTOR
                && let Some(underlying) = value_class_underlying(id)
                && underlying.starts_with('L')
            {
                code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
                if *nullable {
                    let null = code.new_label();
                    let end = code.new_label();
                    code.op(op::DUP);
                    code.insn(Insn::Jump(op::IFNULL, null));
                    code.insn(Insn::Method(
                        op::INVOKEVIRTUAL,
                        id.internal_name(),
                        "unbox-impl".to_owned(),
                        format!("(){underlying}"),
                        false,
                    ));
                    code.insn(Insn::Jump(op::GOTO, end));
                    code.mark(null);
                    code.op(op::POP);
                    code.op(op::ACONST_NULL);
                    code.mark(end);
                } else {
                    code.insn(Insn::Method(
                        op::INVOKEVIRTUAL,
                        id.internal_name(),
                        "unbox-impl".to_owned(),
                        format!("(){underlying}"),
                        false,
                    ));
                }
                return Ok(underlying);
            }
            // A smart cast of a source class value to one of its supertypes (`duck is Walker && duck is Swimmer`
            // with `duck: Duck`, `Duck : Walker`) needs no `checkcast`: the value is already that type. Derived from
            // kotlinc output (probe isfold15u41i6, `e`, `k`, and e37 `E37Kt.main`: `instanceof Walker; instanceof Swimmer`).
            if let Type::Class { id, .. } = operand.ty()
                && pushed == format!("L{};", id.internal_name())
                && (id.internal_name() == class_internal_name(target)?
                    || source_has_supertype(facades, &id, &class_internal_name(target)?))
            {
                return Ok(wanted);
            }
            code.insn(Insn::Type(op::CHECKCAST, class_internal_name(target)?));
            Ok(wanted)
        }
        // `x as? T` for a type parameter is not checked: the value stays, and `null` stays `null`.
        // `r as Any` of a non-null `kotlin.Result` is boxed by kotlinc, which is not lowered yet (row 15u39c4).
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::As | kt_front::fir::TypeOperator::SafeAs,
            operand,
            target,
            ..
        } if is_non_null_result(&operand.ty()) && !is_non_null_result(target) => Err(format!(
            "line {}: a `kotlin.Result` cast to another type is not boxed yet (row 15u39c4)",
            expr.line()
        )),
        // `l as Any` of a value class is boxed by its `box-impl`, and no cast follows (derived from kotlinc output,
        // probe grid, row 15u40f).
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::As | kt_front::fir::TypeOperator::SafeAs,
            operand,
            target,
            ..
        } if is_any_value_class(&operand.ty())
            && !is_value_class_type(target)
            && !matches!(target, Type::Param { .. })
            && descriptor(target).is_ok_and(|wanted| value_boxed_as(&operand.ty(), &wanted)) =>
        {
            let pushed = expression(code, facades, operand)?;
            Ok(box_checked(code, &pushed, &operand.ty()))
        }
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::As | kt_front::fir::TypeOperator::SafeAs,
            operand,
            target,
            ..
        } if is_boxed_nullable_primitive(&operand.ty())
            && !is_value_class_type(target)
            && !matches!(target, Type::Param { .. }) =>
        {
            expression(code, facades, operand)
        }
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::As | kt_front::fir::TypeOperator::SafeAs,
            operand,
            target,
            ..
        } if is_any_value_class(&operand.ty())
            && !is_value_class_type(target)
            && !matches!(target, Type::Param { .. }) =>
        {
            Err(format!(
                "line {}: a value class cast to another type is not boxed yet (row 15u40f)",
                expr.line()
            ))
        }
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SafeAs,
            operand,
            target: target @ Type::Param { .. },
            ..
        } => {
            let pushed = expression(code, facades, operand)?;
            if !pushed.starts_with('L') {
                return Err(
                    "a safe cast to a type parameter of a primitive is not lowered yet".to_owned(),
                );
            }
            match reified_operand(code, facades, target) {
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
                // (operation 2 is `SAFE_AS`).
                Some(ReifiedOperand::Marker(name)) => {
                    emit_reified_marker(code, 2, &name);
                    code.insn(Insn::Type(op::CHECKCAST, "java/lang/Object".to_owned()));
                    return Ok(OBJECT_DESCRIPTOR.to_owned());
                }
                Some(ReifiedOperand::Bound(argument)) => {
                    reified_cast(code, facades, &argument, true, true)?;
                    // `as?` is nullable: a primitive's wrapper is the value.
                    return Ok(format!("L{};", bound_class(&argument)?));
                }
                None => {}
            }
            let end = code.new_label();
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNONNULL, end));
            code.op(op::POP);
            code.op(op::ACONST_NULL);
            code.mark(end);
            Ok(pushed)
        }
        // `i as? String`, `i as? Number`: the primitive is boxed for the test (row 15u40j4a1a; `primitive_cast.rs`).
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SafeAs,
            operand,
            target,
            ..
        } if is_primitive_to_reference_class(&operand.ty(), target) => {
            primitive_to_reference_class(code, facades, operand, target, true)
        }
        // `x as? T`: the value when it is a `T`, else `null`, as kotlinc tests it with `instanceof`.
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SafeAs,
            operand,
            target,
            ..
        } => {
            // A safe cast to a primitive type is a cast to its wrapper, which is the result (derived from
            // kotlinc output: `s as? Int` is `instanceof java/lang/Integer`, `checkcast java/lang/Integer`
            // or `aconst_null`, as fixture safecastprim15u18 shows).
            let boxed_target = crate::lambda::boxed(&descriptor(target)?);
            let class = class_internal_name(target)?;
            // A mutable collection is tested with `TypeIntrinsics.isMutableX` and cast to its erased `java/util` type
            // (derived from kotlinc output, probe `target/probe-15u42a6b3baabaaaa/p1`: `x as? MutableList<Int>` on a
            // parameter is `isMutableList; ifeq; aload; checkcast java/util/List; goto; aconst_null`). The cast is left
            // out when the operand already has the erased type (a `List` value).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/intrinsics/TypeIntrinsics.kt:instanceOf
            let kotlin_class = match target {
                Type::Class { id, .. } => Some(id.internal_name()),
                _ => None,
            };
            let mutable = kotlin_class.as_deref().and_then(mutable_cast_method);
            let mutable_check = kotlin_class.as_deref().and_then(mutable_type_check);
            // A computed operand is evaluated once, into a temporary that both pushes read.
            let mut branch_cast = false;
            let temporary = match operand.as_ref() {
                Expr::GetLocal { .. } => None,
                // A local or a stable property read smart cast to a function type (`x as F; x as? F`) is copied
                // before the smart cast's `checkcast`: kotlinc stores the `Object` and tests `isFunctionOfArity` on
                // the copy (derived from kotlinc output, probe `c3` `g2`: `aload_0; astore_3; aload_3; iconst_2;
                // isFunctionOfArity`; probes `pa`, `pb`, `pc`, `pd` of row 15u35g1aca: `getfield p; astore_3`).
                // A property read is stable by construction: the front smart casts only stable reads.
                Expr::TypeOp {
                    operator: kt_front::fir::TypeOperator::SmartCast,
                    operand: inner,
                    ..
                } if function_type_arity(target).is_some()
                    && matches!(
                        inner.as_ref(),
                        Expr::GetLocal { .. } | Expr::GetProperty { safe: false, extension: None, .. }
                    ) =>
                {
                    let pushed = expression(code, facades, inner)?;
                    let slot = code.temporary(&pushed);
                    code.store(&pushed, slot);
                    Some((slot, pushed))
                }
                // A safe property read smart cast to a function type (`o?.q as F; o?.q as? F`): the smart cast's
                // `checkcast` stays in the not-null branch of the safe access, and the temporary holds the cast value
                // (derived from kotlinc output, probe `pf` of row 15u35g1acaa: `aload_0; dup; ifnull; getQ;
                // checkcast Function2; goto; pop; aconst_null; astore_2`, then `isFunctionOfArity` on the temporary).
                Expr::TypeOp {
                    operator: kt_front::fir::TypeOperator::SmartCast,
                    operand: inner,
                    target: smart_target,
                    ty: smart_ty,
                    line: smart_line,
                } if function_type_arity(target).is_some()
                    && matches!(
                        inner.as_ref(),
                        Expr::GetProperty { safe: true, dispatch: Some(_), extension: None, .. }
                    ) =>
                {
                    let Expr::GetProperty {
                        property,
                        dispatch: Some(receiver),
                        ty: read_ty,
                        line: read_line,
                        ..
                    } = inner.as_ref()
                    else {
                        unreachable!("guarded above")
                    };
                    let pushed = safe_access(code, facades, receiver, None, None, *read_line, |stacked| {
                        Expr::TypeOp {
                            operator: kt_front::fir::TypeOperator::SmartCast,
                            operand: Box::new(Expr::GetProperty {
                                property: property.clone(),
                                dispatch: Some(Box::new(stacked)),
                                extension: None,
                                safe: false,
                                ty: read_ty.clone(),
                                line: *read_line,
                            }),
                            target: smart_target.clone(),
                            ty: smart_ty.clone(),
                            line: *smart_line,
                        }
                    })?;
                    let slot = code.temporary(&pushed);
                    code.store(&pushed, slot);
                    branch_cast = true;
                    Some((slot, pushed))
                }
                other => {
                    let pushed = expression(code, facades, other)?;
                    let slot = code.temporary(&pushed);
                    code.store(&pushed, slot);
                    Some((slot, pushed))
                }
            };
            let null = code.new_label();
            let end = code.new_label();
            push_safe_operand(code, facades, operand, &temporary)?;
            match mutable_check {
                Some(check) => code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/TypeIntrinsics".to_owned(),
                    check.to_owned(),
                    format!("({OBJECT_DESCRIPTOR})Z"),
                    false,
                )),
                // A function type is tested with its arity: `iconst_<arity>; TypeIntrinsics.isFunctionOfArity`.
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/intrinsics/TypeIntrinsics.kt:instanceOf
                None => match function_type_arity(target) {
                    Some(arity) => {
                        code.push_int(arity);
                        code.insn(Insn::Method(
                            op::INVOKESTATIC,
                            "kotlin/jvm/internal/TypeIntrinsics".to_owned(),
                            "isFunctionOfArity".to_owned(),
                            format!("({OBJECT_DESCRIPTOR}I)Z"),
                            false,
                        ));
                    }
                    _ => code.insn(Insn::Type(op::INSTANCEOF, class.clone())),
                },
            }
            code.insn(Insn::Jump(op::IFEQ, null));
            push_safe_operand(code, facades, operand, &temporary)?;
            let erased = mutable.map(|(_, erased)| format!("L{erased};"));
            // A function type operand that is declared as the same function type gets no `checkcast` (derived from kotlinc
            // output, probe `c3` `g1`: `f as? F` with `f: F` is `isFunctionOfArity; ifeq; aload_0; goto`). A smart cast
            // does not count: the declared type is read.
            let declared_function = function_type_arity(target).is_some()
                && descriptor(&unwrap_smart_cast(operand).ty()).is_ok_and(|d| d == format!("L{class};"));
            let operand_is_erased = declared_function
                || branch_cast
                || erased
                    .as_ref()
                    .is_some_and(|erased| descriptor(&operand.ty()).is_ok_and(|d| d == *erased));
            // `c as? Sku` of an `Any` over a reference value class is unboxed in the branch, its underlying value
            // being the result (`instanceof; ifeq; aload; checkcast; unbox-impl; goto; aconst_null`; derived from
            // kotlinc output, probe p1 of row 15u40f1, `localCastSafe`). Over a primitive the box is the result.
            let unboxed = match target {
                Type::Class { id, .. } if !is_any_value_class(&operand.ty()) => value_class_underlying(id)
                    .filter(|underlying| underlying.starts_with('L'))
                    .map(|underlying| (id.internal_name(), underlying)),
                _ => None,
            };
            if !operand_is_erased {
                let cast = mutable.map_or(class, |(_, erased)| erased.to_owned());
                code.insn(Insn::Type(op::CHECKCAST, cast));
            }
            if let Some((owner, underlying)) = &unboxed {
                code.insn(Insn::Method(op::INVOKEVIRTUAL, owner.clone(), "unbox-impl".to_owned(), format!("(){underlying}"), false));
            }
            code.insn(Insn::Jump(op::GOTO, end));
            code.mark(null);
            code.op(op::ACONST_NULL);
            code.mark(end);
            if let Some((_, underlying)) = unboxed {
                return Ok(underlying);
            }
            Ok(erased.unwrap_or(boxed_target))
        }
        // `x as Int` after `x is Int` (the operand is a smart cast of an `Any` value): kotlinc casts the unsmart-cast
        // value to the wrapper and unboxes it, without the smart cast's unboxing first. A local is not checked (its
        // smart cast is known), a property read is checked with `checkNotNull` (derived from kotlinc output, probe
        // asprim15u41k6, `smart`: `aload_0; checkcast Integer; intValue`; `smartProp`: `getPayload; dup; ldc;
        // checkNotNull; checkcast Integer; intValue`). An implicit smart-cast read stays `checkcast Number` (fixture
        // isprim15u9).
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::As,
            operand,
            target,
            ..
        } if matches!(operand.as_ref(), Expr::TypeOp { operator: kt_front::fir::TypeOperator::SmartCast, operand: inner, .. }
            if !matches!(inner.ty(), Type::Param { .. })
                && descriptor(&inner.ty()).is_ok_and(|d| d == OBJECT_DESCRIPTOR))
            && descriptor(target).is_ok_and(|d| matches!(d.as_str(), "I" | "J" | "D" | "F" | "S" | "B" | "C" | "Z")) =>
        {
            let Expr::TypeOp { operand: inner, .. } = operand.as_ref() else {
                unreachable!("guarded above")
            };
            let pushed = expression(code, facades, inner)?;
            let wanted = descriptor(target)?;
            let nullable = !matches!(inner.as_ref(), Expr::GetLocal { .. } | Expr::This { .. });
            primitive_cast(code, facades, inner, target, &wanted, &pushed, nullable)
        }
        // `i as Number`, `c as Any`: a primitive value is boxed, then cast, with kotlinc's null check on a local
        // (row 15u40j4a1a; the rules are in `primitive_cast.rs`).
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::As,
            operand,
            target,
            ..
        } if is_primitive_to_reference_class(&operand.ty(), target) => {
            primitive_to_reference_class(code, facades, operand, target, false)
        }
        // `x as MutableMap<..>` (any operand, even one already a `MutableMap`) is `TypeIntrinsics.asMutableMap(x)`
        // with no null check, as the mutable collections are cast (derived from kotlinc output, probe
        // `target/probe-15u42a6b3baabaaa/cast/d`, sweep `s15u42a6b3baabaaa`; the Kotlin source was not consulted).
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::As,
            operand,
            target: target @ Type::Class { id, nullable, .. },
            ..
        } if mutable_cast_method(&id.internal_name()).is_some() => {
            let Some((method, erased)) = mutable_cast_method(&id.internal_name()) else {
                unreachable!("guarded above")
            };
            expression(code, facades, operand)?;
            // A non-null cast of a nullable or platform-typed value checks it first, as the generic cast does
            // (derived from kotlinc output, sweep `c09`: `aload; ldc "null cannot be cast to non-null type
            // kotlin.collections.MutableList<kotlin.Int>"; checkNotNull; aload; asMutableList`). A local read in place
            // is loaded again after the check, any other value is duplicated.
            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:lowerCast
            // (the null check), compiler/backend/src/org/jetbrains/kotlin/codegen/intrinsics/TypeIntrinsics.kt:checkcast
            // (`asMutableList`)
            let operand_nullable = !matches!(operand.as_ref(), Expr::GetLocal { .. } | Expr::This { .. })
                || matches!(operand.ty(), Type::Flexible(..))
                || is_nullable(&operand.ty());
            if !*nullable && operand_nullable {
                let reload = match (operand.as_ref(), code.insns().last()) {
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
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/TypeIntrinsics".to_owned(),
                method.to_owned(),
                format!("({OBJECT_DESCRIPTOR})L{erased};"),
                false,
            ));
            Ok(format!("L{erased};"))
        }
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::As,
            operand,
            target,
            ..
        } => {
            // `x as T` checks a non-null `T` with `Intrinsics.checkNotNull`, then casts.
            let discarded_as = std::mem::take(&mut code.as_statement);
            let pushed = expression(code, facades, operand)?;
            let wanted = descriptor(target)?;
            // A local or parameter of a non-null type is cast without the null check (kotlinc,
            // measured: `(s as Shape.Circle)` on a `Shape` parameter); a call's value keeps it even
            // when its type is not nullable (`thisRef.of(..) as BiDiBox<..>`, fixture `enum15g9b`).
            // A constructor call's value is never null, so its cast has no check (derived from kotlinc output, probe
            // `pcast`: `new Store; dup; invokespecial; checkcast Rule` for `Store() as Rule`, and `Store() as Store` has no
            // cast at all; row 15r44a1a7a2a).
            let operand_nullable = !matches!(operand.as_ref(), Expr::GetLocal { .. } | Expr::This { .. } | Expr::New { .. })
                || matches!(operand.ty(), Type::Flexible(..))
                || is_nullable(&operand.ty());
            // A `val` of a non-null type whose initializer is a call is checked too (kotlinc, probe `h1`).
            let call_checked = !wanted.starts_with('[')
                && matches!(operand.as_ref(), Expr::GetLocal { id, .. } if code.call_vals.contains(id));
            // `a as Sku` of an `Any` is checked and unboxed by the value class's `unbox-impl` (kotlinc: `checkcast Sku;
            // unbox-impl`), a nullable one keeps its `null`; `a as Qty?` is the box (`checkcast Qty`). Derived from
            // kotlinc output, probe grid, row 15u40f. A non-null cast of a call's value (`checkNotNull` first) is not lowered.
            if let Type::Class { id, nullable, .. } = target
                && pushed == OBJECT_DESCRIPTOR
                && let Some(underlying) = value_class_underlying(id)
            {
                // A non-null cast checks the value first (`dup; ldc "null cannot be cast to non-null type ..";
                // checkNotNull`), as the generic cast does. A `val` initialized by a call is checked too, read again
                // after the check (`aload; ldc; checkNotNull; aload; checkcast`; derived from kotlinc output, probe p1 of
                // row 15u40f1: `localCast`, `argCastLocal`, `qtyCast`). A consumer of `Any` keeps the checked object
                // (`box_for` takes the `unbox-impl` away again).
                // A local that is not a parameter of the method (a lambda's or an inlined lambda's parameter, a `val`) is
                // checked too: kotlinc has no `checkNotNullParameter` for it (derived from kotlinc output, sweep `d24`
                // `flags.fold(0) { acc, f -> .. (f as Flag).bit }`: `ldc "null cannot be cast to non-null type <root>.Flag"`).
                let unchecked_local = matches!(operand.as_ref(), Expr::GetLocal { id, .. } if code.parameter_locals.contains(id));
                if !*nullable && (operand_nullable || !unchecked_local && matches!(operand.as_ref(), Expr::GetLocal { .. })) {
                    // A local read in place is loaded again after the check (`aload; ldc; checkNotNull; aload; checkcast`),
                    // any other value is duplicated (as the reference cast does).
                    let reload = match (operand.as_ref(), code.insns().last()) {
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
                code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
                if *nullable && !underlying.starts_with('L') {
                    return Ok(wanted);
                }
                if *nullable {
                    let null = code.new_label();
                    let end = code.new_label();
                    code.op(op::DUP);
                    code.insn(Insn::Jump(op::IFNULL, null));
                    code.insn(Insn::Method(op::INVOKEVIRTUAL, id.internal_name(), "unbox-impl".to_owned(), format!("(){underlying}"), false));
                    code.insn(Insn::Jump(op::GOTO, end));
                    code.mark(null);
                    code.op(op::POP);
                    code.op(op::ACONST_NULL);
                    code.mark(end);
                } else {
                    code.insn(Insn::Method(op::INVOKEVIRTUAL, id.internal_name(), "unbox-impl".to_owned(), format!("(){underlying}"), false));
                }
                return Ok(underlying);
            }
            match reified_operand(code, facades, target) {
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
                // (operation 1 is `AS`; the `checkcast Object` stays until inlining).
                Some(ReifiedOperand::Marker(name)) => {
                    // A primitive value is boxed before the marker (`dload_0; d2i; Integer.valueOf; iconst_1; ldc "T"`,
                    // derived from kotlinc output, probe `rc3`, a `when` branch `total.toInt() as T`).
                    if !pushed.starts_with('L') && !pushed.starts_with('[') {
                        crate::lambda::box_value(code, &pushed);
                    }
                    emit_reified_marker(code, 1, &name);
                    // The erasure of `T` (its first bound: `checkcast Number` for `T : Number`, `Object` otherwise).
                    code.insn(Insn::Type(op::CHECKCAST, wanted.trim_start_matches('L').trim_end_matches(';').to_owned()));
                    return Ok(wanted);
                }
                Some(ReifiedOperand::Bound(argument)) => {
                    // A primitive value cast to its own type is the value itself: kotlinc boxes it, checks and
                    // unboxes it again, and the pairs cancel (derived from kotlinc output, probe `rc2`: `d2i; istore`).
                    // Another primitive is refused (row 15u36l).
                    if !pushed.starts_with('L') && !pushed.starts_with('[') {
                        let wanted_primitive = descriptor(&argument)?;
                        if wanted_primitive == pushed {
                            return Ok(pushed);
                        }
                        // Another primitive's branch (a `when` over `T::class` that the call does not take, `conv<Long>`
                        // with `total.toInt() as T`): boxed, then cast to the wrapper of `T`, as kotlinc does
                        // (`Integer.valueOf; checkcast Long`, probe `rc3`).
                        if wanted_primitive.len() == 1 && matches!(wanted_primitive.as_str(), "I" | "J" | "D" | "F" | "S" | "B") {
                            let boxed_argument = crate::lambda::boxed(&wanted_primitive);
                            crate::lambda::box_value(code, &pushed);
                            code.insn(Insn::Type(op::CHECKCAST, boxed_argument[1..boxed_argument.len() - 1].to_owned()));
                            return Ok(boxed_argument);
                        }
                        return Err(format!(
                            "an `as` of a {pushed} value to another reified type is not lowered yet (row 15u36l)"
                        ));
                    }
                    reified_cast(code, facades, &argument, false, is_nullable(&operand.ty()))?;
                    let wanted = descriptor(&argument)?;
                    if wanted.starts_with('L') {
                        return Ok(wanted);
                    }
                    // A primitive `as Int` is the value of the wrapper, unboxed as the call's type.
                    return crate::lambda::unbox_result(code, &wanted);
                }
                None => {}
            }
            // An unchecked cast to a type parameter is only the cast to its erasure, with the null check
            // when the parameter's bound is not nullable (`invoke`'s `lensSet(..) as R` for `R : IN : Any`;
            // derived from kotlinc output: the message names the parameter and the function).
            if let Type::Param { .. } = target {
                // A generic call's value (`setLens(value, target)` of a function type) is cast to the
                // parameter's erasure only, after the null check: its own cast goes (derived from
                // kotlinc output).
                let mut pushed = pushed;
                // A primitive value cast to a type parameter is boxed first, then cast to its erasure (`raw.toInt()
                // as T` is `invokestatic Integer.valueOf; checkcast Object`; derived from kotlinc output, probe `d1`,
                // the `MapDelegate` of the delegate row 15u38aa). A primitive is not null, so no check.
                let boxed_primitive = !pushed.starts_with('L') && !pushed.starts_with('[');
                if boxed_primitive {
                    // A non-null bound (`T : Number`) gets kotlinc's `checkNotNull` on the box, then the operand is
                    // loaded and boxed again (probe `d3`, `Num.wrap`): not lowered yet (row 15u38aa3).
                    if !is_nullable(target) {
                        return Err(
                            "an `as` of a primitive value to a type parameter with a non-null bound is not lowered yet (row 15u38aa3)"
                                .to_owned(),
                        );
                    }
                    pushed = crate::lambda::box_value(code, &pushed);
                }
                let length = code.insns.len();
                if length >= 2
                    && matches!(&code.insns[length - 1], Insn::Type(op::CHECKCAST, _))
                    && matches!(&code.insns[length - 2], Insn::Method(_, _, _, called, _)
                        if called.ends_with(")Ljava/lang/Object;"))
                    && matches!(operand.as_ref(), Expr::Call { .. })
                {
                    code.insns.pop();
                    pushed = OBJECT_DESCRIPTOR.to_owned();
                }
                if !is_nullable(target) && operand_nullable && !boxed_primitive {
                    // A local is loaded again after the check, where a call's value is duplicated.
                    let reload = match (operand.as_ref(), code.insns().last()) {
                        (Expr::GetLocal { .. }, Some(Insn::Var(op::ALOAD, slot))) => Some(*slot),
                        _ => None,
                    };
                    if reload.is_none() {
                        code.op(op::DUP);
                    }
                    code.insn(Insn::Ldc(Constant::String(format!(
                        "null cannot be cast to non-null type {}.{}",
                        kotlin_name(target, code, facades)?,
                        code.function_name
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
                if pushed != wanted && wanted.starts_with('L') {
                    code.insn(Insn::Type(
                        op::CHECKCAST,
                        wanted
                            .trim_start_matches('L')
                            .trim_end_matches(';')
                            .to_owned(),
                    ));
                }
                return Ok(wanted);
            }
            // An array (`out as Array<T?>`, erased to `[Ljava/lang/Object;`) is a reference too.
            if !wanted.starts_with('L') && !wanted.starts_with('[') {
                // `x as Int` is the value of the wrapper: a null check of a nullable operand, a `checkcast` to
                // the wrapper unless the operand is one already, then `intValue` (or the other `xValue`).
                // Derived from kotlinc output, fixture primcast15u12f: `aload_0; intValue` for a smart-cast
                // `Int?` local, `aload_0; checkcast Long; longValue` for an `Int` read as `Long`, and for an
                // `Any` parameter `aload_0; checkcast Integer; intValue`; a nullable operand (`Any?`, `Int?`
                // parameter) has `ldc "null cannot be cast to non-null type kotlin.Int"; checkNotNull` first.
                // A smart-cast local read as its primitive (`x` of an `Int?` local, `a` of an `Any` after `a as Int`)
                // is cast as the boxed value it was read from, when the cast is to another primitive.
                let mut pushed = pushed;
                let mut operand_nullable = operand_nullable;
                if let Some(boxed) = unboxed_local_rollback(code, &pushed, &wanted) {
                    pushed = boxed;
                    operand_nullable = false;
                }
                return primitive_cast(code, facades, operand, target, &wanted, &pushed, operand_nullable);
            }
            if !is_nullable(target) && (operand_nullable || call_checked) {
                // A checked `val` is loaded again after the check (probe `h1`: `aload_0; ldc; checkNotNull; aload_0;
                // checkcast Iterable`); any other value is duplicated.
                // A nullable parameter or local is loaded again when the cast's value is used (derived from kotlinc
                // output, probe asprim15u41k6, `toStringCast`: `aload_0; ldc; checkNotNull; aload_0; checkcast String`).
                // A cast that is a statement keeps the `dup` (fixture jclass15r27, `other as Status;` in `equals`).
                let reload = match (operand.as_ref(), code.insns().last()) {
                    (Expr::GetLocal { .. }, Some(Insn::Var(op::ALOAD, slot))) if call_checked || !discarded_as => {
                        Some(*slot)
                    }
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
            // A cast to a function type is first checked for its arity, even of a value already of that type:
            // `iconst_<arity>; TypeIntrinsics.beforeCheckcastToFunctionOfArity; checkcast FunctionN` (an `as?` is
            // tested by `instanceOf` first and then cast plainly, `safe`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/intrinsics/TypeIntrinsics.kt:checkcast
            let function_arity = function_type_arity(target);
            if pushed != wanted || function_arity.is_some() {
                if let Some(arity) = function_arity {
                    code.push_int(arity);
                    code.insn(Insn::Method(
                        op::INVOKESTATIC,
                        "kotlin/jvm/internal/TypeIntrinsics".to_owned(),
                        "beforeCheckcastToFunctionOfArity".to_owned(),
                        format!("({OBJECT_DESCRIPTOR}I){OBJECT_DESCRIPTOR}"),
                        false,
                    ));
                }
                // An array's internal name is its descriptor (`[Ljava/lang/Object;`).
                let internal = if wanted.starts_with('[') {
                    wanted.clone()
                } else {
                    class_internal_name(target)?
                };
                code.insn(Insn::Type(op::CHECKCAST, internal));
            }
            Ok(wanted)
        }
        // An `if` of type `Unit` as a value: its branches are statements, and the value is the `Unit` object
        // pushed after the join (derived from kotlinc output, probes `a1`, `a2`, `a4`: `val w = if (c) println(1)
        // else Unit` has `goto` after the `println`, then `getstatic kotlin/Unit.INSTANCE; astore`).
        Expr::If {
            condition,
            then,
            otherwise: Some(otherwise),
            ty,
            line,
        } if is_unit_if_shape(ty, then, otherwise) => {
            // The discarded last statement of an inlined lambda writes no join line (`code.discarded_if_at`).
            let discarded = std::ptr::from_ref::<Expr<'_>>(expr) as usize == code.discarded_if_at;
            unit_if_branches(code, facades, condition, then, otherwise, *line, !discarded)?;
            code.insn(Insn::Field(
                op::GETSTATIC,
                "kotlin/Unit".to_owned(),
                "INSTANCE".to_owned(),
                "Lkotlin/Unit;".to_owned(),
            ));
            Ok("Lkotlin/Unit;".to_owned())
        }
        Expr::If {
            condition,
            then,
            otherwise: Some(otherwise),
            ty,
            ..
        } => if_value(code, facades, condition, then, otherwise, &descriptor(ty)?, ty),
        Expr::Lambda(lambda) => crate::lambda::lambda(code, facades, lambda),
        Expr::IsInitialized {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            dispatch,
            ..
        } => is_initialized(code, facades, symbol, dispatch.as_deref()),
        // An enum value is compared by reference, as kotlinc compares it (`it.method == this`).
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if !is_null_constant(left)
            && !is_null_constant(right)
            && [left, right].iter().any(|value| {
                matches!(value.ty(), Type::Class { id, .. } if facades.is_enum(&id.internal_name()))
            }) =>
        {
            expression(code, facades, left)?;
            expression(code, facades, right)?;
            let different = code.new_label();
            let end = code.new_label();
            code.insn(Insn::Jump(op::IF_ACMPNE, different));
            code.push_int(1);
            code.insn(Insn::Jump(op::GOTO, end));
            code.mark(different);
            code.push_int(0);
            code.mark(end);
            Ok("Z".to_owned())
        }
        // `==` of two lambda parameters of a value class over a primitive: `Intrinsics.areEqual` of the two boxes
        // (derived from kotlinc output, probe `s15u40e4`: `main$lambda$1(Qty, Qty)`: `aload_0; aload_1; areEqual`).
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if lambda_box_local(code, left).is_some() && lambda_box_local(code, right).is_some() => {
            push_lambda_box(code, left);
            push_lambda_box(code, right);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "areEqual".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
                false,
            ));
            Ok("Z".to_owned())
        }
        // `box == Qty(3)` with the box a lambda parameter: the right side's underlying value goes to a temporary
        // first, then the box is null-checked (`dup; ifnonnull; pop; iconst_0`) and unboxed for `equals-impl0`
        // (derived from kotlinc output, probe `s15u40e4`: `main$lambda$0(Qty)`: `iconst_3; constructor-impl; istore_1;
        // aload_0; dup; ifnonnull; pop; iconst_0; goto; unbox-impl; iload_1; equals-impl0`).
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if lambda_box_local(code, left).is_some()
            && lambda_box_local(code, right).is_none()
            && module_primitive_equality(left, right).is_some() =>
        {
            let (class, underlying) = module_primitive_equality(left, right).unwrap_or_default();
            // A local on the right is read after the null check (no temporary: `iload_1` after `ifnonnull`, derived
            // from kotlinc output, probe `s15u40e4`); any other right side is computed first into a temporary.
            let stable_right = matches!(right.as_ref(), Expr::GetLocal { .. });
            let temporary = if stable_right {
                None
            } else {
                let pushed = expression(code, facades, right)?;
                if pushed != underlying {
                    return Err(format!(
                        "line {}: a `==` of a lambda's value class box and a {pushed} is not lowered yet (row 15u40e4)",
                        right.line()
                    ));
                }
                let temporary = code.temporary(&underlying);
                code.store(&underlying, temporary);
                Some(temporary)
            };
            push_lambda_box(code, left);
            let present = code.new_label();
            let end = code.new_label();
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNONNULL, present));
            code.op(op::POP);
            code.push_int(0);
            code.insn(Insn::Jump(op::GOTO, end));
            code.mark(present);
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                class.clone(),
                "unbox-impl".to_owned(),
                format!("(){underlying}"),
                false,
            ));
            match temporary {
                Some(slot) => code.load(&underlying, slot),
                None => {
                    let pushed = expression(code, facades, right)?;
                    if pushed != underlying {
                        return Err(format!(
                            "line {}: a `==` of a lambda's value class box and a {pushed} is not lowered yet (row 15u40e4)",
                            right.line()
                        ));
                    }
                }
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                class,
                "equals-impl0".to_owned(),
                format!("({underlying}{underlying})Z"),
                false,
            ));
            code.mark(end);
            Ok("Z".to_owned())
        }
        // `Qty(3) == box` with the box a lambda parameter: `equals-impl(I, Object)` of the underlying value and the box
        // (derived from kotlinc output, probe `s15u40e4`: `iconst_3; constructor-impl; aload_0; equals-impl`).
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if lambda_box_local(code, right).is_some()
            && lambda_box_local(code, left).is_none()
            && module_primitive_equality(left, right).is_some() =>
        {
            let (class, underlying) = module_primitive_equality(left, right).unwrap_or_default();
            let pushed = expression(code, facades, left)?;
            if pushed != underlying {
                return Err(format!(
                    "line {}: a `==` of a {pushed} and a lambda's value class box is not lowered yet (row 15u40e4)",
                    left.line()
                ));
            }
            push_lambda_box(code, right);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                class,
                "equals-impl".to_owned(),
                format!("({underlying}Ljava/lang/Object;)Z"),
                false,
            ));
            Ok("Z".to_owned())
        }
        // `a == b` of two values of a value class of the module over a primitive is `equals-impl0` on their
        // underlying values (derived from kotlinc output, fixture `vcprim15u39e8`: `constructor-impl` of each side,
        // then `Meters.equals-impl0(DD)Z`). A `Double` or `Float` is compared with `Double.compare`, so `NaN == NaN`.
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if module_primitive_equality(left, right).is_some() => {
            let (class, underlying) = module_primitive_equality(left, right).unwrap_or_default();
            expression_equals_impl0(code, facades, left, right, &class, &underlying)?;
            Ok("Z".to_owned())
        }
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::NotEquals,
            left,
            right,
            ..
        } if module_primitive_equality(left, right).is_some() => Err(format!(
            "line {}: a `!=` of two values of a value class over a primitive as a value is not lowered yet (row 15u39e8b)",
            left.line()
        )),
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if platform_wrapper_primitive(left).is_some()
            && platform_wrapper_primitive(right).is_some() =>
        {
            platform_object_equality(code, facades, left, right)?;
            Ok("Z".to_owned())
        }
        // `==` and `!=` of two constant `String`s is one `Boolean`, as kotlinc folds the `String` equality
        // (`"abc" == "abc"` is `iconst_1`; derived from kotlinc output, probe `c11`).
        Expr::Equality { left, right, .. }
            if constant_strings(left, right, facades).is_some() =>
        {
            condition_value(code, facades, expr)
        }
        // `==` of two non-null `kotlin.Result` values is `Result.equals-impl0` on their unboxed `Object`s, not
        // `Intrinsics.areEqual` (derived from kotlinc output, fixture result15u39c: `aload_0; ldc; mk; equals-impl0`).
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if is_non_null_result(&left.ty()) && is_non_null_result(&right.ty()) => {
            if left.line() != right.line() {
                return Err(format!(
                    "line {}: a `==` of `kotlin.Result` values over two lines is not lowered yet (row 15u39c7)",
                    left.line()
                ));
            }
            expression(code, facades, left)?;
            expression(code, facades, right)?;
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/Result".to_owned(),
                "equals-impl0".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
                false,
            ));
            Ok("Z".to_owned())
        }
        // A `Char?`/`Int?`/`Long?` `==` or `!=` a primitive of its type is a value tested by its `if` form (row 15u43k3).
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if matches!(operator, kt_front::fir::EqualityOperator::Equals | kt_front::fir::EqualityOperator::NotEquals)
            && nullable_box_equality_primitive(left, right).is_some() =>
        {
            condition_value(code, facades, expr)
        }
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if (is_reference_operand(left) || is_boxed_value_operand(left))
            && (is_reference_operand(right) || is_boxed_value_operand(right))
            && !(is_boxed_value_operand(left) && is_boxed_value_operand(right))
            && !is_null_constant(left)
            && !is_null_constant(right) =>
        {
            // `==` of references is the value of `Intrinsics.areEqual`, as kotlinc has it. A right
            // operand on a later line (`name == other\n.trim()`) moves the line back to the start
            // of the equality before `areEqual` (derived from kotlinc output: `p5` in
            // `allnop15s8a`, `line 2: 23` after the `trim` expansion's `line 3: 13`).
            // A value class over a primitive or an array compared with a reference is boxed first
            // (`boxed == Cents(245L)`: `box-impl`, then `areEqual`; derived from kotlinc output, `value15u39e`).
            let start = expr_start_line(left);
            let pushed = expression(code, facades, left)?;
            if is_boxed_value_operand(left) {
                box_for(code, &pushed, &left.ty());
            }
            code.inline_right_after_inline = matches!(&**left, Expr::Call { function, .. } if function.flags.inline);
            let right_value = expression(code, facades, right);
            code.inline_right_after_inline = false;
            let right_pushed = right_value?;
            if is_boxed_value_operand(right) {
                box_for(code, &right_pushed, &right.ty());
            }
            if start != 0 && code.last_line() != Some(code.map_line(start)) && right.line() > start
            {
                let mapped = code.map_line(start);
                code.line_replace_here(mapped);
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "areEqual".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
                false,
            ));
            Ok("Z".to_owned())
        }
        // A reference to a top-level function (`String::toInt`), an extension, or a static member
        // (`Period::parse`) is the lambda that calls it.
        // A reference to a function with a value class of the module among its parameters is the lambda or class that calls it
        // (`reference.rs`, `is_unbound_member_with_value_class`; the bridge unboxes the argument; rows 15u39e10g, 15u40e).
        // A reference to a Kotlin function given to a Java functional interface is an indy of a bridge method
        // (`Thread(::run2)`).
        // A reference that is a function value for a wrapper (a mapped JDK member's `Map.merge(k, v, ::add)`, or an
        // `in` projection whose parameters are not all `Any?`) is the `FunctionN` it is, adapted by a wrapper.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            line,
            sam: Some((interface, method, projected)),
            via_function,
            ..
        } if *via_function
            || (*projected
                && !function
                    .params
                    .iter()
                    .all(|value| descriptor(&value.ty).is_ok_and(|d| d == OBJECT_DESCRIPTOR))) =>
        {
            crate::lambda::reference_via_function(code, facades, expr, interface, method, *line)
        }
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound,
            line,
            sam: Some((interface, method, projected)),
            ..
        } => crate::lambda::java_sam_reference(
            code,
            facades,
            function,
            bound.as_deref(),
            interface,
            method,
            *projected,
            *line,
        ),
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: None,
            ty,
            line,
            local_number,
            local_path,
                ..
        } if crate::reference::needs_lambda(function)
            && !crate::reference::is_unbound_member_with_value_class(function)
            && !crate::reference::is_local_reference(facades, function) =>
        {
            let mut lambda = crate::library::reference_lambda(function, false, None, ty, *line)?;
            lambda.local_number = *local_number;
            lambda.local_path = local_path.clone();
            crate::lambda::lambda(code, facades, &lambda)
        }
        // A member of a companion or an `object` (`Duration.Companion::parseIsoString`) is called on
        // the singleton, which the lambda reads where it is. An implicit object receiver (`::parse`
        // inside the object) is a bound reference instead: kotlinc passes `H.INSTANCE` to its class
        // (derived from kotlinc output, `H$ACCEPT$1` of `ordlambda15s5i`).
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: Some(receiver),
            ty,
            line,
            local_number,
            local_path,
                ..
        } if matches!(receiver.as_ref(), Expr::Object { implicit: false, .. })
            && crate::reference::needs_lambda(function)
            && !is_value_class_type(&function.return_type) =>
        {
            let mut lambda =
                crate::library::reference_lambda(function, false, Some(receiver), ty, *line)?;
            lambda.local_number = *local_number;
            lambda.local_path = local_path.clone();
            crate::lambda::lambda(code, facades, &lambda)
        }
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: None,
            ty,
            line,
            local_number,
            local_path,
                ..
        } => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::reference_instance(code, facades, function, ty, *line);
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        // A constructor of an inner class bound to its outer instance (`Outer(2)::In`), a synthetic class
        // whose `invoke` makes the object with the bound receiver (row 15u20h).
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Constructor(constructor),
            bound: Some(receiver),
            ty,
            line,
            local_number,
            local_path,
                ..
        } => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::bound_constructor_reference_instance(
                code,
                facades,
                constructor,
                ty,
                receiver,
                *line,
            );
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Constructor(constructor),
            bound: None,
            ty,
            line,
            local_number,
            local_path,
                ..
        } => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::constructor_reference_instance(
                code,
                facades,
                constructor,
                ty,
                *line,
            );
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        // A property reference given to a Java functional interface (`Optional.map(String::length)`) is a class
        // of its own that kotlinc wraps (`PropertyReference1Impl`); not lowered, and not a function value.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Property(_),
            sam: Some(_),
            ..
        } => Err(
            "a property reference given to a Java functional interface is not lowered yet (row 15s4i16g1)"
                .to_owned(),
        ),
        // A reference to a member property, as a function value, is the lambda that reads it.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Property(property),
            bound: None,
            line,
            local_number,
            local_path,
            ..
        } if crate::reference::is_member_property(property) => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::property_instance(code, facades, property, *line);
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        // A top-level property (`::greeting`) or an extension property (`User::upper`) is a class of its
        // own, which reads its getter in the file's facade.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Property(property),
            bound: None,
            line,
            local_number,
            local_path,
            ..
        } if crate::reference::is_plain_file_property(property) => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::property_instance(code, facades, property, *line);
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        // A member property bound to a receiver (`user::name`) is a class that takes the receiver.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Property(property),
            bound: Some(receiver),
            line,
            local_number,
            local_path,
            ..
        } if crate::reference::is_bound_member_property(property) => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::bound_property_instance(
                code, facades, property, receiver, *line,
            );
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        // A reference to a member property, as a function value, is the lambda that reads it.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Property(property),
            bound: None,
            ty,
            line,
            local_number,
            local_path,
                ..
        } => {
            let mut lambda = crate::library::property_lambda(property, ty, *line)?;
            lambda.local_number = *local_number;
            lambda.local_path = local_path.clone();
            crate::lambda::lambda(code, facades, &lambda)
        }
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: Some(receiver),
            ty,
            line,
            local_number,
            local_path,
                ..
        } => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::bound_reference_instance(
                code, facades, function, ty, receiver, *line,
            );
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            line,
        } if is_safe_primitive_equality(left, right) => {
            safe_primitive_equality(code, facades, left, right, *line)
        }
        // `b == true` of a `Boolean?` is the value of `Intrinsics.areEqual` with the boxed
        // primitive, as kotlinc has it. A reference `==` a primitive of any type (`x == 'c'`, `x: Any`) is the
        // `areEqual` value too, not an `if` form (derived from kotlinc output, fixture eq15u49aabbb).
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if is_mixed_equality(left, right)
            && !is_null_constant(left)
            && !is_null_constant(right) =>
        {
            // The equality is a call: a constant or local operand marks its own line, and the call
            // marks its start line again before `areEqual` (derived from kotlinc output: `(a ?: b)
            // == true` over lines, `letelvis15s4`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitConst
            let start = expr_start_line(left);
            reference_operand(code, facades, left)?;
            if let Expr::Const { line, .. } | Expr::GetLocal { line, .. } = right.as_ref()
                && *line > start
                && start != 0
            {
                let mapped = code.map_line(*line);
                code.line_mark(mapped);
            }
            reference_operand(code, facades, right)?;
            if start != 0 && code.last_line() != Some(code.map_line(start)) && right.line() > start
            {
                let mapped = code.map_line(start);
                code.line_mark(mapped);
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "areEqual".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
                false,
            ));
            Ok("Z".to_owned())
        }
        Expr::Comparison { .. } | Expr::Equality { .. } | Expr::And { .. } | Expr::Or { .. } => {
            condition_value(code, facades, expr)
        }
        // `x is T` as a value is the `instanceof` result itself, as kotlinc pushes it.
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::Is,
            operand,
            target,
            ..
        } => {
            if let Some(holds) = constant_instance(expr, facades) {
                code.push_int(i32::from(holds));
                return Ok("Z".to_owned());
            }
            instance_test(code, facades, operand, target)?;
            Ok("Z".to_owned())
        }
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::NotIs,
            ..
        } => condition_value(code, facades, expr),
        // An extension function value (`"a".f(1)`) takes its receiver as its first argument.
        Expr::Call {
            function,
            dispatch: Some(value),
            extension: Some(extension),
            args,
            safe: false,
            ty,
            line,
            ..
        } if function.name == "invoke"
            && matches!(&function.owner, Owner::Class(class) if class.package == "kotlin"
                && class.relative.starts_with("Function")) =>
        {
            let mut with_receiver = vec![Argument::Value((**extension).clone())];
            with_receiver.extend(args.iter().cloned());
            // A receiver lambda parameter of an inline function, called in its body (`f()` in `fun String.app(f: String.() -> Unit)`),
            // is the lambda given for it, inlined with the receiver as its first argument (row 15u21a3).
            if let Expr::GetLocal { id, .. } = value.as_ref()
                && let Some((marker, lambda)) = code.params.get(id).cloned()
            {
                return crate::inline::invoke_lambda(code, facades, marker, &lambda, &with_receiver, *line);
            }
            crate::lambda::invoke(code, facades, value, function, &with_receiver, ty, *line, false)
        }
        Expr::Call {
            function,
            dispatch: None,
            extension: Some(receiver),
            type_args,
            args,
            safe: false,
            line,
            ..
        } if function.flags.inline && function.flags.body_class.is_some() => {
            crate::library::expand(
                code,
                facades,
                function,
                type_args,
                Some(receiver),
                args,
                *line,
            )
        }
        Expr::Call {
            function,
            dispatch: None,
            extension: Some(receiver),
            args,
            safe: false,
            line,
            ..
        } => match &function.owner {
            Owner::Local(key) => call_local(code, facades, function, *key, Some(receiver), args),
            Owner::Package {
                facade: Some(facade),
                ..
            } => {
                // Compile-time constant folding of `String.trimMargin` and `String.trimIndent`
                // on constant string literals (`ConstEvaluationLowering` in kotlinc).
                if facade == "kotlin/text/StringsKt"
                    && let Expr::Const {
                        value: kt_front::fir::Constant::String(text),
                        ..
                    } = receiver.as_ref()
                    && let Some(folded) = fold_string_trim(&function.name, text, args)
                {
                    code.line(*line);
                    code.insn(Insn::Ldc(Constant::String(folded)));
                    return Ok("Ljava/lang/String;".to_owned());
                }
                call_static_extension(
                    code,
                    facades,
                    function,
                    &facade.clone(),
                    receiver,
                    args,
                    *line,
                )
            }
            Owner::Package { facade: None, .. } => match &function.origin {
                Origin::Source { file } => {
                    let facade = facades[*file].clone();
                    call_static_extension(code, facades, function, &facade, receiver, args, *line)
                }
                _ => Err(format!(
                    "an extension call of `{}` is not lowered yet",
                    function.name
                )),
            },
            _ => Err(format!(
                "an extension call of `{}` is not lowered yet",
                function.name
            )),
        },
        Expr::Call {
            function,
            dispatch: Some(dispatch),
            extension: Some(extension),
            args,
            safe: false,
            ..
        } if matches!(function.owner, Owner::Class(_)) => {
            // kotlinc marks a call's start line before its receivers.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFunctionAccess
            let start = expr_start_line(expr);
            if start != 0 {
                code.line(start);
            }
            call_member_extension(code, facades, dispatch, extension, function, args, expr.line())
        }
        Expr::Call { safe: true, .. } => safe_call_with(code, facades, expr, None),
        Expr::Block { statements, .. } => {
            // A block's value is its last statement, which is an expression.
            let Some((Statement::Expr(value), rest)) = statements.split_last() else {
                return Err("a block without a value is not lowered yet".to_owned());
            };
            // The locals of an `if` branch's block end where its value is computed, before the branch's end
            // (kotlinc's scope of a `val` in an `if` branch: the instruction before the merge's return).
            let scoped = std::mem::take(&mut code.branch_block);
            // The value of a `try` part that is discarded: a call that returns its wrapper is popped as returned
            // (`try { it.next() }`, fixture `discard15u35d2ea`), as `part_value` does for a call part.
            let discarded = std::mem::take(&mut code.discarded_block);
            let marks_again = std::mem::take(&mut code.value_statement_block);
            let scope = code.open_scope();
            block_statements(code, facades, rest)?;
            // A value that follows statements on its own line is marked again, as its statement is (see
            // `Code::value_statement_block`; fixture `discard15u35d2eba`).
            if marks_again && !rest.is_empty() && code.last_line() == Some(code.map_line(value.line())) {
                code.line_again(value.line());
            } else {
                code.line(value.line());
            }
            let mut pushed = expression(code, facades, value)?;
            if discarded
                && !pushed.starts_with(['L', '['])
                && matches!(value, Expr::Call { function, .. } if !function.flags.inline)
                && code.drop_wrapper_unbox()
            {
                pushed = "Ljava/lang/Object;".to_owned();
            }
            if scoped {
                let end = code.here();
                code.close_scope(scope, end);
            }
            Ok(pushed)
        }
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
                copy_line: false,
                nothing: is_nothing(ty),
                statement_value: None,
            },
        ),
        Expr::GetProperty {
            property,
            dispatch: Some(receiver),
            safe: true,
            ty,
            line,
            ..
        } => {
            code.raw_chain_consumer = raw_underlying_read(property, receiver);
            let result = safe_property_with(code, facades, property, receiver, ty, *line, None);
            code.raw_chain_consumer = false;
            result
        }
        // A nullable value class over a reference (`Sku?` is its `String`) whose elvis is another reference type
        // (`v ?: "n"` of `Any`) is boxed on the non-null path before the join (row 15u40f2).
        Expr::Elvis { left, right, ty, .. } if elvis_boxes_left(left, right, ty) => {
            elvis_boxed_left(code, facades, left, right, ty)
        }
        Expr::Elvis { left, .. }
            if matches!(left.as_ref(), Expr::GetProperty { property, dispatch: Some(receiver), safe: true, .. }
                if raw_reference_read(property, receiver)) =>
        {
            // `x?.raw ?: y` of a nullable value class over a reference: the raw read is the receiver itself (`null`
            // stays `null`), so the elvis tests the receiver once, with no null test of the safe access before it.
            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt
            // (derived from kotlinc output, probe `g` of row 15u35g2bd: `dup; ifnonnull; pop; ldc`, one test).
            let mut rewritten = expr.clone();
            if let Expr::Elvis { left, .. } = &mut rewritten
                && let Expr::GetProperty { dispatch: Some(receiver), .. } = left.as_ref()
            {
                let receiver = receiver.as_ref().clone();
                **left = receiver;
            }
            expression_inner(code, facades, &rewritten)
        }
        Expr::Elvis { left, right, .. } => {
            // `left ?: right`: the left value stays when it is not null, else it is popped and the
            // right value is computed. A safe call on the left is the same test on its receiver, and
            // its result stays unboxed when it is primitive, as kotlinc has it.
            let discarding = std::mem::take(&mut code.elvis_statement);
            if let Expr::Call { safe: true, .. } = left.as_ref() {
                code.safe_discard = discarding;
                // A safe call of an inline function with a function value (`x?.let(handler) ?: y`,
                // not a lambda literal) is the left side of the elvis, a condition: its line is
                // written at once after the expansion, before the cast (derived from kotlinc output,
                // `handlelines15s7h`).
                let value_argument = matches!(left.as_ref(), Expr::Call { function, args, .. }
                    if function.flags.inline
                        && function.name == "let"
                        && args.first().is_some_and(|a| {
                            matches!(a, Argument::Value(value) if !matches!(value, Expr::Lambda(_)))
                        }));
                let was_condition = code.inside_condition;
                let inside_condition =
                    std::mem::replace(&mut code.inside_condition, value_argument || was_condition);
                let result = safe_call_with(code, facades, left, Some(right));
                code.inside_condition = inside_condition;
                return result;
            }
            if let Expr::GetProperty {
                property,
                dispatch: Some(receiver),
                safe: true,
                ty,
                line,
                ..
            } = left.as_ref()
            {
                return safe_property_with(
                    code,
                    facades,
                    property,
                    receiver,
                    ty,
                    *line,
                    Some(right),
                );
            }
            // A call on a receiver that is never null (`k?.plus(1) ?: 0` after `k!!`): the elvis is dropped, the call is
            // the value and the right side is not computed (`never_null_receiver_call`; row 15r35aq15g).
            if descriptor(&expr.ty()).is_ok_and(|wanted| !wanted.starts_with('L') && wanted != "V")
                && never_null_receiver_call(left)
            {
                let wanted = descriptor(&expr.ty())?;
                let value = expression(code, facades, left)?;
                if value != wanted {
                    return Err("an elvis of a primitive value is not lowered yet (row 15r35aq15f)".to_owned());
                }
                return Ok(value);
            }
            // The elvis is a block whose temporary holds the left value: its declaration marks the
            // line where the left value starts, before the value is computed.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
            let left_start = expr_start_line(left);
            if left_start != 0 {
                code.line(left_start);
            }
            // The end of an enclosing elvis whose left value this one is: a value found not null
            // here goes there at once (`a ?: b ?: c` jumps from `a`'s test to the end, derived
            // from kotlinc output).
            let outer_end = code.elvis_end.take();
            let end = code.new_label();
            let nested = matches!(left.as_ref(), Expr::Elvis { left: inner, .. }
                if !matches!(inner.as_ref(), Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }));
            if nested {
                code.elvis_end = Some(end);
            }
            // An elvis of two platform wrappers (`Integer.getInteger(p) ?: Integer.valueOf(11)`, of type `Int!`) keeps
            // its value boxed: each Java call is stored as its wrapper and the elvis is not unboxed (derived from kotlinc
            // output, fixture elvis15u35k: `getInteger; dup; ifnonnull; pop; bipush 11; valueOf; astore_1`, read later with
            // `intValue`).
            let boxed_elvis = boxed_platform_elvis(expr);
            code.boxed_store = boxed_elvis;
            // A generic Java member's platform wrapper on the LHS (`m[k] ?: 0` on a `LinkedHashMap<V, Int>`, `get` returns
            // `V` as `Int!`) is kept as its wrapper and not unboxed, so the elvis tests it for `null` (derived from kotlinc
            // output, probe `d` of row 15u36k: `checkcast Integer; dup; ifnull; intValue; goto; pop; iconst_0`).
            let generic_wrapper = matches!(left.as_ref(), Expr::Call { function, .. }
                if matches!(function.origin, Origin::Java | Origin::Builtin) && mentions_type_param(&function.return_type))
                && matches!(left.ty(), Type::Flexible(..));
            code.keep_generic_wrapper = generic_wrapper.then(|| std::ptr::from_ref(left.as_ref()) as usize);
            // A platform `Int!`/`Long!` left (a Java call, or a platform local) with a primitive right of its own type
            // (`Integer.getInteger("p") ?: 0`) keeps its wrapper, tested by `dup; ifnull` and unboxed where it is not null
            // (derived from kotlinc output, probes `a` and `b` of row 15r35aq15f: `invokestatic getInteger; dup; ifnull;
            // intValue; goto; pop; iconst_0`, and `aload_0; dup; ifnull; intValue; goto; pop; iconst_0` for a local).
            let platform_call_left = matches!(left.as_ref(), Expr::Call { function, .. }
                if matches!(function.origin, Origin::Java) && function.name != "valueOf")
                && matches!(left.ty(), Type::Flexible(..));
            let platform_local_left = matches!(left.as_ref(), Expr::GetLocal { id, .. }
                if matches!(code.types.get(id), Some(Type::Flexible(..))));
            let platform_primitive_elvis = (platform_call_left || platform_local_left)
                && self::descriptor(&expr.ty()).is_ok_and(|wanted| !wanted.starts_with('L') && wanted != "V")
                && self::descriptor(&left.ty()) == self::descriptor(&expr.ty())
                && self::descriptor(&right.ty()) == self::descriptor(&expr.ty());
            // A nullable value class read from a property declared as a type parameter (`nullable.first ?: "x"` of a
            // `Pair<Ticket?, Seat?>`) with a reference elvis is the erased `Object` cast to its box: `checkcast Ticket;
            // dup; ifnonnull`, with no `unbox-impl` (derived from kotlinc output, probe `e`, row 15r35aq15f).
            let erased_value_class_left = matches!(left.as_ref(), Expr::GetProperty {
                property: kt_front::fir::PropertyTarget::Property(symbol), safe: false, ..
            } if matches!(symbol.ty, Type::Param { .. }))
                && matches!(left.ty(), Type::Class { nullable: true, .. })
                && is_module_value_class(&left.ty())
                && self::descriptor(&expr.ty()).is_ok_and(|wanted| wanted.starts_with('L') || wanted.starts_with('['));
            code.erased_argument = erased_value_class_left;
            code.keep_platform_wrapper = platform_primitive_elvis && platform_local_left;
            code.boxed_store = boxed_elvis || (platform_primitive_elvis && platform_call_left);
            // The elvis temporary of an inline left side (see `elvis_value`; row 15u49aabbaa, probe `b10`).
            let elvis_slots = has_inline_lambda_call(facades, left).then(|| {
                let saved = code.save_slots();
                code.temporary(OBJECT_DESCRIPTOR);
                saved
            });
            let inside_condition = std::mem::replace(&mut code.inside_condition, true);
            let descriptor = expression(code, facades, left);
            code.erased_argument = false;
            code.keep_platform_wrapper = false;
            code.keep_generic_wrapper = None;
            code.boxed_store = false;
            code.inside_condition = inside_condition;
            code.elvis_end = None;
            if let Some(saved) = elvis_slots {
                code.free_temporaries(saved);
            }
            let mut descriptor = descriptor?;
            if !descriptor.starts_with('L') {
                return Err("an elvis of a primitive value is not lowered yet (row 15r35aq15f)".to_owned());
            }
            // A generic call on the LHS (`labels[key] ?: "UNMAPPED"`) erased to `Object` is cast
            // to its class before `dup; ifnonnull`, so the merge stack frame carries that class.
            // A generic property on the LHS (`p.second ?: ""` on `Pair<String, String?>`, `getSecond` erased
            // to `Object`) is cast the same way (derived from kotlinc output, `forelvis15s7k`).
            // A generic call whose result is a type parameter with a bound (`listOf(3L).minOrNull()`, `T : Comparable<T>`,
            // erased to `Comparable`) is cast the same way: `checkcast java/lang/Long; dup; ifnull` (derived from kotlinc
            // output, probe `b` of row 15u36q, which is fixture `elvis15u36q`).
            let erased_result = matches!(left.as_ref(), Expr::Call { function, .. }
                if matches!(function.return_type, Type::Param { .. })
                    && self::descriptor(&function.return_type).is_ok_and(|erased| erased == descriptor));
            if matches!(left.as_ref(), Expr::Call { .. } | Expr::GetProperty { safe: false, .. })
                && (descriptor == OBJECT_DESCRIPTOR || erased_result)
                && let Some(id) = erased_class(&left.ty())
            {
                // A nullable primitive of a generic result is cast to its wrapper (`Map<String, Int>.get` is
                // `Integer`, not `kotlin/Int`).
                let target = match id.internal_name().as_str() {
                    "kotlin/Int" => "java/lang/Integer".to_owned(),
                    "kotlin/Long" => "java/lang/Long".to_owned(),
                    "kotlin/Double" => "java/lang/Double".to_owned(),
                    "kotlin/Float" => "java/lang/Float".to_owned(),
                    "kotlin/Short" => "java/lang/Short".to_owned(),
                    "kotlin/Byte" => "java/lang/Byte".to_owned(),
                    "kotlin/Char" => "java/lang/Character".to_owned(),
                    "kotlin/Boolean" => "java/lang/Boolean".to_owned(),
                    other => jvm_name(other),
                };
                if target != "java/lang/Object" {
                    code.insn(Insn::Type(op::CHECKCAST, target.clone()));
                    descriptor = format!("L{target};");
                    // A nullable value class of the module over a reference (`Sku?` is its `String`) read from an erased
                    // `Object` (`m[k] ?: Sku("f")`) is unboxed null-safely after the cast, as the `as Sku?` cast is
                    // (`dup; ifnull; unbox-impl; goto; pop; aconst_null`). Derived from kotlinc output, probe a11.
                    if let Some(underlying) = module_value_class_underlying(&target)
                        .filter(|u| u.starts_with('L'))
                        && matches!(left.ty(), Type::Class { nullable: true, .. })
                        && is_module_value_class(&left.ty())
                    {
                        let null = code.new_label();
                        let end = code.new_label();
                        code.op(op::DUP);
                        code.insn(Insn::Jump(op::IFNULL, null));
                        code.insn(Insn::Method(
                            op::INVOKEVIRTUAL,
                            target.clone(),
                            "unbox-impl".to_owned(),
                            format!("(){underlying}"),
                            false,
                        ));
                        code.insn(Insn::Jump(op::GOTO, end));
                        code.mark(null);
                        code.op(op::POP);
                        code.op(op::ACONST_NULL);
                        code.mark(end);
                        descriptor = underlying;
                    }
                }
            }
            // A primitive elvis over an erased `Object` (`m[k] ?: 0` on a `Map<String, Int>`): the left value
            // is cast to the wrapper of the elvis's primitive type, as its type is (derived from kotlinc output).
            // The nullable `Int?` of a generic result is `kotlin/Int` in the descriptor of the call.
            let kotlin_class = |wanted: &str| {
                let name = match wanted {
                    "I" => "Int",
                    "J" => "Long",
                    "D" => "Double",
                    "F" => "Float",
                    "B" => "Byte",
                    "S" => "Short",
                    "Z" => "Boolean",
                    "C" => "Char",
                    _ => "",
                };
                format!("Lkotlin/{name};")
            };
            if let Ok(wanted) = self::descriptor(&expr.ty())
                && (descriptor == OBJECT_DESCRIPTOR || descriptor == kotlin_class(&wanted))
                && !wanted.starts_with('L')
                && wanted != "V"
                && self::descriptor(&right.ty()).is_ok_and(|right| right == wanted)
            {
                let wrapper = crate::lambda::boxed(&wanted);
                code.insn(Insn::Type(op::CHECKCAST, wrapper[1..wrapper.len() - 1].to_owned()));
                descriptor = wrapper;
            }
            // A nullable value class of the module over a primitive (`Pct?` is its box `LPct;`) with a right value of its
            // underlying primitive (`p ?: Pct(3)`): the left value is unboxed by `unbox-impl` where it is not null, and the
            // right value is computed where it is, as `Pct(3)` is `constructor-impl`. The elvis is the primitive (derived
            // from kotlinc output, probe a4: `dup; ifnull; unbox-impl; goto; pop; iconst_3; constructor-impl`).
            if let Ok(wanted) = self::descriptor(&expr.ty())
                && !wanted.starts_with('L')
                && wanted != "V"
                && let Type::Class { id, nullable: true, .. } = left.ty()
                && is_module_value_class(&left.ty())
                && module_value_class_underlying(&id.internal_name()).as_deref() == Some(wanted.as_str())
                && descriptor == format!("L{};", id.internal_name())
                && (is_nothing(&right.ty())
                    || self::descriptor(&right.ty()).is_ok_and(|right| right == wanted))
            {
                let null = code.new_label();
                let end = code.new_label();
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNULL, null));
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    id.internal_name(),
                    "unbox-impl".to_owned(),
                    format!("(){wanted}"),
                    false,
                ));
                code.insn(Insn::Jump(op::GOTO, end));
                code.mark(null);
                code.op(op::POP);
                elvis_right_value(code, facades, right)?;
                code.mark(end);
                return Ok(wanted);
            }
            // A primitive elvis over a wrapper (`(length ?: 0L).toInt()` with `length: Long?`): the
            // left value is unboxed where it is not null, and the right primitive is computed where it
            // is (kotlinc 2.4.21, measured on `jvm15g9f`). A right value that throws (`toIntOrNull() ?:
            // throw ..`) takes the same shape (derived from kotlinc output, `ParserKt.parseStatus`).
            if let Ok(wanted) = self::descriptor(&expr.ty())
                && !boxed_elvis
                && !wanted.starts_with('L')
                && wanted != "V"
                && crate::lambda::boxed(&wanted) == descriptor
                && (is_nothing(&right.ty())
                    || self::descriptor(&right.ty()).is_ok_and(|right| right == wanted))
            {
                let null = code.new_label();
                let end = code.new_label();
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNULL, null));
                let method = match wanted.as_str() {
                    "I" => "intValue",
                    "B" => "byteValue",
                    "S" => "shortValue",
                    "Z" => "booleanValue",
                    "C" => "charValue",
                    "J" => "longValue",
                    "D" => "doubleValue",
                    _ => "floatValue",
                };
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    descriptor[1..descriptor.len() - 1].to_owned(),
                    method.to_owned(),
                    format!("(){wanted}"),
                    false,
                ));
                code.insn(Insn::Jump(op::GOTO, end));
                code.mark(null);
                code.op(op::POP);
                elvis_right_value(code, facades, right)?;
                code.mark(end);
                return Ok(wanted);
            }
            // The test is on the line where the elvis starts, and the right value on its own line
            // (`when { ... } ?: EMPTY_STREAM` over several lines).
            let start = expr_start_line(left);
            if start != 0 {
                code.line(start);
            }
            // A left value known not to be null (`(x as String?)` of a non-null parameter `x`) always
            // jumps: kotlinc's `RedundantNullCheckMethodTransformer` turns its `dup; ifnonnull` into a
            // `goto`, and the `pop` and the right side are dead (derived from kotlinc output, the
            // `tri15g6go` fixture: `aload_0; checkcast String; goto end`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt:transformTrivialNullJump
            // A left value of type `Nothing?` (`val m: Nothing? = f(); m ?: "x"`) has a `Nothing` non-null path, which is
            // cast to the elvis type; the test is `ifnull`, with the right side on the null path (derived from kotlinc
            // output, probe `nullnothing15u49aa`: `dup; ifnull; checkcast String; goto; pop; ldc`).
            let nothing_left = matches!(left.ty(), Type::Class { id, nullable: true, .. } if id.internal_name() == "kotlin/Nothing");
            let elvis_cast = self::descriptor(&expr.ty())
                .ok()
                .filter(|d| d.starts_with('L') && d != OBJECT_DESCRIPTOR);
            if nothing_left && !is_nothing(&right.ty()) && let Some(target) = elvis_cast {
                let null = code.new_label();
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNULL, null));
                code.insn(Insn::Type(op::CHECKCAST, target[1..target.len() - 1].to_owned()));
                // The elvis is typed by its cast, so an append of it takes that class (`append(String)`, not `Object`).
                // Derived from kotlinc output, probe `s15u49aa`: `invokevirtual StringBuilder.append:(Ljava/lang/String;)`.
                descriptor = target;
                code.insn(Insn::Jump(op::GOTO, outer_end.unwrap_or(end)));
                code.mark(null);
            } else if code.top_is_non_null_local() {
                code.insn(Insn::Jump(op::GOTO, outer_end.unwrap_or(end)));
            } else {
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNONNULL, outer_end.unwrap_or(end)));
            }
            // In the left value of another elvis, the right value's line is on the `pop` (derived
            // from kotlinc output: `loadPath(path) ?: loadPath(index) ?: NOT_FOUND`).
            if outer_end.is_some() && right.line() != 0 {
                code.line(right.line());
            }
            code.op(op::POP);
            if outer_end.is_none() && right.line() != 0 {
                code.line(right.line());
            }
            code.boxed_store = boxed_elvis;
            code.boxed_elvis_right = boxed_elvis;
            // A non-inline `Nothing` call on the right is discarded and followed by `KotlinNothingValueException` (see
            // `elvis_right_value`; derived from kotlinc output, fixture `orfail15u49a`). An inlined one ends with its own `athrow`.
            let right_lowered = if ends_with_nothing_exception(right) {
                elvis_right_value(code, facades, right)
            } else {
                elvis_right_expression(code, facades, right)
            };
            code.boxed_store = false;
            code.boxed_elvis_right = false;
            let mut right_descriptor = right_lowered?;
            // A primitive that is the wrapper of the left side's type is boxed to it.
            if !right_descriptor.starts_with('L')
                && crate::lambda::boxed(&right_descriptor) == descriptor
            {
                right_descriptor = crate::lambda::box_value(code, &right_descriptor);
            }
            if right_descriptor != descriptor
                && !right_descriptor.starts_with('L')
                && !is_nothing(&right.ty())
            {
                return Err("the sides of an elvis have different types".to_owned());
            }
            // A right value of a subclass (`?: EMPTY_STREAM`, a `ByteArrayInputStream` for an
            // `InputStream`) is cast to the elvis's class, as kotlinc casts a `when` branch.
            if right_descriptor.starts_with('L')
                && right_descriptor != descriptor
                && descriptor != OBJECT_DESCRIPTOR
                && !is_nothing(&right.ty())
                && !matches!(
                    right.as_ref(),
                    Expr::Const {
                        value: kt_front::fir::Constant::Null,
                        ..
                    }
                )
                && self::descriptor(&expr.ty()).is_ok_and(|elvis| elvis == descriptor)
            {
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    descriptor[1..descriptor.len() - 1].to_owned(),
                ));
            }
            code.mark(end);
            Ok(descriptor)
        }
        Expr::NotNull { operand, .. } => {
            // `value!!`: the value is checked with `Intrinsics.checkNotNull`, which keeps it on the
            // stack.
            // A platform `Int!`/`Long!` Java call is pushed as its wrapper, unchecked: kotlinc checks the wrapper
            // with `dup; checkNotNull(Object)` and reads it with `intValue`, as for a receiver (row 15r35aq17a).
            let java_wrapper = matches!(operand.as_ref(), Expr::Call { function, .. }
                if matches!(function.origin, Origin::Java) && function.name != "valueOf")
                && platform_wrapper_primitive(operand).is_some();
            // A platform local is read as its wrapper too (`aload; dup; checkNotNull; intValue`, kotlinc).
            code.keep_platform_wrapper = matches!(operand.as_ref(), Expr::GetLocal { .. })
                && platform_wrapper_primitive(operand).is_some();
            // A `!!` of a nullable `kotlin.Result` call is its box, and the non-null value of the `!!` is the underlying
            // `Object`: it is unboxed after the check (`unbox_boxed_call`). Without it the value was boxed again by
            // `println` (`println(xs.firstOrNull { }!!)` printed `Success(Success(x))`, probe q8 of row 15u39c8a1).
            let boxed_call = matches!(operand.as_ref(), Expr::Call { .. })
                && is_non_null_result(&expr.ty())
                && is_boxed_nullable_result(code, operand);
            // A `!!` of a primitive read from a `Ref.ObjectRef` cell (`var n: Int? = 1; { n!! + 3 }`) reads the `Object`
            // element with no cast, so the check is on the `Object` and the read is `checkcast Number; intValue` (kotlinc,
            // row 15r44g1a; derived from kotlinc output, probe `all`).
            let cell_operand = object_cell_operand(code, operand).filter(|_| {
                descriptor(&expr.ty()).is_ok_and(|wanted| !wanted.starts_with(['L', '[']))
            });
            code.boxed_store = java_wrapper;
            let pushed = match cell_operand {
                Some(id) => read_object_cell(code, id),
                None => expression(code, facades, operand),
            };
            code.boxed_store = false;
            code.keep_platform_wrapper = false;
            let pushed = pushed?;
            // A `!!` of an erased generic call that initializes a local of a supertype (`val first: CharSequence =
            // xs.firstOrNull { .. }!!` over `String`): the erased value's cast to the inferred type is dropped, the value
            // is checked and cast to the local's type, with no cast before the check. Derived from kotlinc output (row
            // 15u49aabbaaaa, probe `a.kt`: `dup; checkNotNull; checkcast CharSequence`, no `checkcast String` first).
            if let Some((at, wanted)) = code.not_null_store.clone()
                && std::ptr::from_ref::<Expr<'_>>(expr) as usize == at
                && wanted.starts_with('L')
                && matches!(operand.as_ref(), Expr::Call { function, .. } if matches!(function.return_type, Type::Param { .. }))
                && let Some(last) = code.insns().iter().rposition(|insn| !matches!(insn, Insn::Label(_)))
                && matches!(&code.insns()[last], Insn::Type(op::CHECKCAST, _))
                && descriptor(&expr.ty()).is_ok_and(|own| own.starts_with('L') && own != wanted)
            {
                code.insns.remove(last);
                code.op(op::DUP);
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNull".to_owned(),
                    "(Ljava/lang/Object;)V".to_owned(),
                    false,
                ));
                // An `Object` local takes the checked value uncast (`val first: Any = ..!!`, sweep s15u49aabbaaaa).
                if wanted != OBJECT_DESCRIPTOR {
                    code.insn(Insn::Type(
                        op::CHECKCAST,
                        wanted[1..wanted.len() - 1].to_owned(),
                    ));
                }
                return Ok(wanted);
            }
            // A platform `Int!` value is read as its primitive with the call's own `checkNotNullExpressionValue`
            // (its message is the call's text), so the `!!` has no check of its own here. kotlinc checks the
            // `Integer` with `checkNotNull(Object)` and no message (probe `b1`, found by row 15r35aq17a): refused.
            if matches!(operand.ty(), Type::Flexible(..)) && !pushed.starts_with('L') {
                return Err(
                    "`!!` of a platform value read as a primitive is not lowered yet (row 15r35aq17a)".to_owned(),
                );
            }
            // The erased `R` of an inline call (`counts.values.maxByOrNull { it }!!` over `Int`) is cast to its wrapper
            // by the expansion's result cast. kotlinc checks the erased value and reads it with `checkcast Number;
            // intValue`, so the cast is dropped here and the value is read as `Object` (derived from kotlinc output,
            // probe p2 of row 15u48a, fixture `maxval15u48ab`: `dup; checkNotNull; checkcast Number; intValue`).
            let erased_cast = code.insns().iter().rposition(|insn| !matches!(insn, Insn::Label(_)));
            if let (Expr::Call { function, .. }, Some(at)) = (operand.as_ref(), erased_cast)
                && matches!(function.return_type, Type::Param { .. })
                && function.name == "maxByOrNull"
                && matches!(&code.insns()[at], Insn::Type(op::CHECKCAST, class) if class == "java/lang/Integer")
                && descriptor(&expr.ty()).is_ok_and(|wanted| wanted == "I")
            {
                // The line marks at the cast (the labels around it) move to the read's end, after `intValue`, when the
                // `!!` is the returned value (`return` line at the `ireturn`, probe `ret` of row 15u48aba). A store
                // (`val m = ...!!`) keeps them at the `dup`, where kotlinc writes the caller's line after the inline call
                // (probe of row 15u48aba: `line 2: 134`, the `dup`).
                let returned = !code.store_value && std::ptr::from_ref::<Expr<'_>>(expr) as usize == code.return_value_at;
                let mut marks: Vec<usize> = Vec::new();
                let mut before = at;
                while before > 0 && let Insn::Label(id) = code.insns()[before - 1] {
                    marks.push(id);
                    before -= 1;
                }
                let mut after = at + 1;
                while after < code.insns().len() && let Insn::Label(id) = code.insns()[after] {
                    marks.push(id);
                    after += 1;
                }
                code.insns.remove(at);
                code.op(op::DUP);
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNull".to_owned(),
                    "(Ljava/lang/Object;)V".to_owned(),
                    false,
                ));
                let read = crate::lambda::unbox_result(code, "I")?;
                if returned {
                    let end = code.here();
                    for (label, _) in code.lines.iter_mut() {
                        if marks.contains(label) {
                            *label = end;
                        }
                    }
                }
                return Ok(read);
            }
            // An operand already read as a primitive (an `Int?` local smart cast to `Int` after
            // `y = 4`) is not null: kotlinc writes no check there (derived from kotlinc output of
            // `var y: Int? = null; y = 4; run { println(y!! + 1) }`, sweep `s15u12c`; kotlinc reads it
            // with `checkcast Number; intValue`, row 15u12c).
            if !pushed.starts_with('L') && !pushed.starts_with('[') {
                return Ok(pushed);
            }
            code.op(op::DUP);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNull".to_owned(),
                "(Ljava/lang/Object;)V".to_owned(),
                false,
            ));
            // A call whose result is an erased type parameter (`peek()!!` of `T?` with `T : Comparable<T>`) is cast to
            // the expression's class after the check, before its member is read: `dup; checkNotNull; checkcast P;
            // getAt` (derived from kotlinc output, probe `s1`; the stored form `val q = peek(); q!!.at` already casts).
            if matches!(operand.as_ref(), Expr::Call { function, .. } if matches!(function.return_type, Type::Param { .. }))
                && let Ok(wanted) = descriptor(&expr.ty())
                && wanted.starts_with('L')
            {
                // A `!!` of an erased generic call stored in an `Object` local is checked and stored with no cast to
                // the expression's type (`val x: Any = m["add"]!!` over `(Double, Double) -> Double`, row 15u35g1ab,
                // probe `fnnull15u35g1ab`: kotlinc `dup; checkNotNull; astore`, no `checkcast Function2`). Derived
                // from kotlinc output, not from upstream source.
                if code.not_null_store.as_ref().is_some_and(|(at, store)| {
                    *at == std::ptr::from_ref::<Expr<'_>>(expr) as usize && store == OBJECT_DESCRIPTOR
                }) {
                    // A non-null `Result` read as its underlying value is boxed by its store into an `Any` local
                    // (row 15u39c3), so the `!!` of a box hands over the underlying value (`boxed_call`).
                    if boxed_call {
                        return Ok(unbox_boxed_call(code));
                    }
                    return Ok(OBJECT_DESCRIPTOR.to_owned());
                }
                checkcast_parameter(code, operand, &pushed, &expr.ty())?;
                if boxed_call {
                    return Ok(unbox_boxed_call(code));
                }
                return Ok(wanted);
            }
            // A wrapper or erased `Object` result of a primitive type (`m.get(k)!!` of `Int`) is read as the
            // primitive, as kotlinc does: `dup; checkNotNull; checkcast Number; intValue` (derived from kotlinc
            // output, fixture `platprint15s4i12`).
            if let Ok(wanted) = descriptor(&expr.ty())
                && !wanted.starts_with('L')
            {
                // A wrapper already on the stack needs no cast: a captured `Int?` val is a parameter of `Integer`, read
                // as `dup; checkNotNull; intValue` (derived from kotlinc output, probe `all`, `valCap`).
                if pushed == crate::lambda::boxed(&wanted) {
                    let at = code.insns.len();
                    unbox_wrapper(code, &wanted);
                    code.insns.remove(at);
                    return Ok(wanted);
                }
                if pushed == OBJECT_DESCRIPTOR {
                    return crate::lambda::unbox_result(code, &wanted);
                }
            }
            if boxed_call && pushed.starts_with('L') {
                return Ok(unbox_boxed_call(code));
            }
            Ok(pushed)
        }
        Expr::EnumEntry { class, name, .. } => {
            let owner = class.internal_name();
            let descriptor = format!("L{owner};");
            code.insn(Insn::Field(
                op::GETSTATIC,
                owner,
                name.clone(),
                descriptor.clone(),
            ));
            Ok(descriptor)
        }
        Expr::AnonymousObject {
            class,
            captures,
            super_params,
            ..
        } => {
            let name = class.internal_name();
            // An object in a lambda body is sorted in `InnerClasses` by the lambda's method (`MainKt.h$lambda$1`).
            // Derived from kotlinc output (probe `p11`, fixture `obj15u44e1`).
            if code.is_lambda {
                facades.record_lambda_outer(&name, &code.function_name);
            }
            code.insn(Insn::Type(op::NEW, name.clone()));
            code.op(op::DUP);
            let mut descriptors = String::new();
            for capture in captures {
                descriptors.push_str(&match capture {
                    Capture::Local { id, .. } => load_capture(code, *id)?,
                    Capture::This => load_current_this(code)?,
                    Capture::Receiver { key, ty } => load_receiver(code, *key, ty)?,
                });
            }
            // The lifted superclass arguments were evaluated into their temporaries before `new`.
            for (id, _) in super_params {
                descriptors.push_str(&load_local(code, *id)?);
            }
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                name.clone(),
                "<init>".to_owned(),
                format!("({descriptors})V"),
                false,
            ));
            Ok(format!("L{name};"))
        }
        // A companion used implicitly inside its own class is `this`, as kotlinc loads it; one named
        // explicitly (`Companion.a(3)`, `C(5)` for the companion's `invoke`) is read from its field
        // (measured with kotlinc 2.4.21, probe `jvm15g9f`).
        Expr::Object {
            class,
            companion_of: Some(_),
            implicit: true,
            ..
        } if code.this_class.as_deref() == Some(class.internal_name().as_str()) => {
            load_this(code, class)
        }
        Expr::Object {
            class,
            companion_of,
            implicit,
            ..
        } => {
            // An implicit call on the enclosing object (`square(n)` inside `object Shapes`) uses `this`;
            // an explicit object reference (`BasicAuth(...)`) loads `INSTANCE`.
            if *implicit
                && companion_of.is_none()
                && code.this_class.as_deref() == Some(class.internal_name().as_str())
            {
                return load_this(code, class);
            }
            let descriptor = if class.internal_name() == "kotlin/String$Companion" {
                "Lkotlin/jvm/internal/StringCompanionObject;".to_owned()
            } else {
                format!("L{};", class.internal_name())
            };
            let class_internal = class.internal_name();
            let (owner, field) = match companion_of {
                _ if class_internal == "kotlin/String$Companion" => (
                    "kotlin/jvm/internal/StringCompanionObject".to_owned(),
                    "INSTANCE".to_owned(),
                ),
                Some(outer)
                    if facades.is_interface(&outer.internal_name())
                        && (code.owner == class_internal
                            || code.owner.starts_with(&format!("{class_internal}$"))) =>
                {
                    (class_internal.clone(), "$$INSTANCE".to_owned())
                }
                Some(outer) => (
                    outer.internal_name(),
                    class
                        .relative
                        .rsplit('.')
                        .next()
                        .unwrap_or_default()
                        .to_owned(),
                ),
                None => (class_internal, "INSTANCE".to_owned()),
            };
            code.insn(Insn::Field(op::GETSTATIC, owner, field, descriptor.clone()));
            Ok(descriptor)
        }
        Expr::Super { class, .. } => load_this(code, class),
        // `Int.MAX_VALUE` and the other primitive companion constants are inlined as their values.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if primitive_companion_constant(symbol).is_some() => {
            let Some(constant) = primitive_companion_constant(symbol) else {
                return Err(format!("{}: no primitive companion constant", symbol.name));
            };
            let desc = descriptor(&symbol.ty)?;
            push_constant(code, &constant, &desc);
            Ok(desc)
        }
        // A property of a platform value class over a reference, a parameter of a Java SAM lambda (`a.name` of
        // `Comparator { a, b -> .. }` over `Tag`), is read after a null-safe box and check:
        // `load; dup; ifnull; box-impl; goto; pop; aconst_null; checkNotNull; load` (derived from kotlinc output, probe
        // `target/probe-15u35g2bcabaab/p1`, `MainKt$main$1.compare-3l-vTnI`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(_),
            dispatch: Some(receiver),
            extension: None,
            ..
        } if matches!(receiver.as_ref(), Expr::GetLocal { id, .. } if code.platform_nullable_value_locals.contains(id)) => {
            let Expr::GetLocal { id, .. } = receiver.as_ref() else {
                return Err("a platform value class read is not a local".to_owned());
            };
            let id = *id;
            let class = match receiver.ty() {
                Type::Flexible(lower, _) => *lower,
                other => other,
            };
            let Type::Class { id: class_id, .. } = &class else {
                return Err("a platform value class read has no class".to_owned());
            };
            let class_name = class_id.internal_name();
            let underlying = value_class_underlying(class_id).unwrap_or_default();
            let null = code.new_label();
            let end = code.new_label();
            load_local(code, id)?;
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNULL, null));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                class_name.clone(),
                "box-impl".to_owned(),
                format!("({underlying})L{class_name};"),
                false,
            ));
            code.insn(Insn::Jump(op::GOTO, end));
            code.mark(null);
            code.op(op::POP);
            code.op(op::ACONST_NULL);
            code.mark(end);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNull".to_owned(),
                "(Ljava/lang/Object;)V".to_owned(),
                false,
            ));
            // The slot holds the underlying value, which is the property's value.
            load_local(code, id)
        }
        // A property of a platform value class over a primitive (the `it` of `counts.keys.sortedBy { it.raw }`) is read
        // after its null check on the box: `load; box-impl; checkNotNull; load` (derived from kotlinc output, fixture
        // `valsel15u43c1`, `Comparator.compare` of the copy).
        // Only the underlying property (`raw`) is this read: a getter of the class (`domain`) is a call of its `-impl`
        // (the arm of the value class getter below, which checks the local first too).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(property),
            dispatch: Some(receiver),
            extension: None,
            ..
        } if property.constructor_parameter.is_some()
            && matches!(receiver.as_ref(), Expr::GetLocal { id, .. } if code.platform_value_locals.contains(id)) => {
            let Expr::GetLocal { id, .. } = receiver.as_ref() else {
                return Err("a platform value class read is not a local".to_owned());
            };
            let id = *id;
            let class = receiver.ty();
            let Type::Class { id: class_id, .. } = &class else {
                return Err("a platform value class read has no class".to_owned());
            };
            let class_name = class_id.internal_name();
            let underlying = value_class_underlying(class_id).unwrap_or_default();
            load_local(code, id)?;
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                class_name.clone(),
                "box-impl".to_owned(),
                format!("({underlying})L{class_name};"),
                false,
            ));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNull".to_owned(),
                "(Ljava/lang/Object;)V".to_owned(),
                false,
            ));
            // The slot holds the underlying value, which is the property's value.
            load_local(code, id)
        }
        // A library's top-level `const val` (`kotlin.math.PI`) is inlined as the `ConstantValue` of its field in the
        // facade class, as kotlinc does (derived from kotlinc output: `println(PI)` is `ldc2_w 3.141592653589793`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            dispatch: None,
            ..
        } if symbol.is_const
            && matches!(symbol.origin, Origin::Kotlin)
            && let Owner::Package {
                facade: Some(facade),
                ..
            } = &symbol.owner
            && let Some(constant) = facades.java_const_value(facade, &symbol.name) =>
        {
            let desc = descriptor(&symbol.ty)?;
            push_constant(code, &constant, &desc);
            Ok(desc)
        }
        // A `const val` property read is inlined as its compile-time constant value.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if is_const_property(symbol) => {
            let owner_key = match (&symbol.owner, &symbol.origin) {
                (Owner::Class(class), _) => Some(class.internal_name()),
                (Owner::Package { .. }, Origin::Source { file }) => Some(facades[*file].clone()),
                _ => None,
            };
            if let Some(owner_key) = owner_key
                && let Some(constant) = facades.const_value(&owner_key, &symbol.name)
            {
                let desc = descriptor(&symbol.ty)?;
                push_constant(code, &constant, &desc);
                return Ok(desc);
            }
            Err(format!(
                "{}: const val has no compile-time constant value",
                symbol.name
            ))
        }
        // `c?.code` of a nullable `Char`: a safe access, whose receiver is tested for `null` before it is read
        // (derived from kotlinc output, `List<Char?>.map { it?.code }`: `checkcast Character; dup; ifnull; charValue`).
        Expr::GetProperty {
            property,
            extension: Some(receiver),
            safe: true,
            ty,
            line,
            ..
        } if matches!(property, kt_front::fir::PropertyTarget::Property(symbol) if symbol.name == "code")
            && matches!(&receiver.ty(), Type::Class { id, .. } if id.internal_name() == "kotlin/Char") =>
        {
            safe_access(code, facades, receiver, None, None, *line, |stacked| Expr::GetProperty {
                property: property.clone(),
                dispatch: None,
                extension: Some(Box::new(stacked)),
                safe: false,
                ty: ty.clone(),
                line: *line,
            })
        }
        // `Char.code` is an extension property: a `Char` is an `int` on the stack, so it is the value.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            ..
        } if symbol.name == "code"
            && matches!(&receiver.ty(), Type::Class { id, .. } if id.internal_name() == "kotlin/Char") =>
        {
            // The receiver of `Char.code` that is an inline call is on its own line mark, written before it
            // (row 15u14a2c: `lowercase`/`uppercaseChar` in `s110`). When the `Char.code` is the whole value of a
            // `return`, an initializer or an expression body, the `nop` of the expansion goes before that mark
            // (derived from kotlinc output: probes `u1`, `d`, `g1`; an operand, probe `g2`, has no `nop`).
            if !is_constant_char_expr(receiver)
                && matches!(receiver.as_ref(), Expr::Call { function, .. } if function.flags.inline)
            {
                let mapped = code.map_line(receiver.line());
                if std::ptr::from_ref::<Expr<'_>>(expr) as usize == code.return_value_at {
                    code.line_forced(mapped);
                    code.optional_nop_op();
                }
                code.line_forced(mapped);
            }
            let pushed = expression(code, facades, receiver)?;
            // An erased receiver of a type parameter (`pair.second.code` of `Pair2<Int, Char>`) is unboxed first:
            // `checkcast Character; charValue` (derived from kotlinc output, probe `i20`).
            if pushed == OBJECT_DESCRIPTOR && (is_erased_property(receiver) || is_erased_call(receiver)) {
                crate::lambda::unbox_result(code, "C")?;
            }
            // The not-null path of a safe `?.code` reads the `Character` of a nullable `Char` as its `char`
            // (`charValue`, derived from kotlinc output: `ifnull; charValue; Integer.valueOf`, row 15u39e8c).
            if pushed == "Ljava/lang/Character;" {
                crate::lambda::unbox_result(code, "C")?;
            }
            // A `Char.code` of a constant (a literal, `Char.MAX_VALUE`, a `const val`) is folded by kotlinc
            // before any expansion, so it resets nothing (derived from kotlinc output: `println(1)` then
            // `println(Char.MAX_VALUE.code)`, probe `c1`).
            if !is_constant_char_expr(receiver) {
                // kotlinc expands the `@InlineOnly` getter, and the expansion resets its last line, so the
                // next line mark of the same line is written again (`LineNumberMapper`).
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
                code.line_reset_at = Some(code.line_count());
                code.char_code_reset_at = Some(code.line_count());
            }
            Ok("I".to_owned())
        }
        // `value.javaClass` is the `getClass()` of the value, as kotlinc calls it on `Object`; a safe
        // read of a null value is null.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            safe,
            ..
        } if symbol.name == "javaClass" => {
            expression(code, facades, receiver)?;
            if *safe {
                let null = code.new_label();
                let end = code.new_label();
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNULL, null));
                code.get_class();
                code.insn(Insn::Jump(op::GOTO, end));
                code.mark(null);
                code.op(op::POP);
                code.op(op::ACONST_NULL);
                code.mark(end);
            } else {
                code.get_class();
            }
            Ok("Ljava/lang/Class;".to_owned())
        }
        // `T::class` as a value is a `KClass`.
        Expr::ClassLiteral {
            class,
            bound: None,
            reified,
            ..
        } => kclass_value(code, class, reified.as_deref()),
        // `x::class` of a bound value: the value's runtime class (`Object.getClass`), then its `KClass`.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitClassReference
        Expr::ClassLiteral {
            bound: Some(bound),
            ..
        } => {
            expression(code, facades, bound)?;
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/Object".to_owned(),
                "getClass".to_owned(),
                "()Ljava/lang/Class;".to_owned(),
                false,
            ));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Reflection".to_owned(),
                "getOrCreateKotlinClass".to_owned(),
                "(Ljava/lang/Class;)Lkotlin/reflect/KClass;".to_owned(),
                false,
            ));
            Ok("Lkotlin/reflect/KClass;".to_owned())
        }
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            ..
        } if symbol.name == "java"
            && matches!(receiver.as_ref(), Expr::ClassLiteral { bound: None, .. }) =>
        {
            let Expr::ClassLiteral { class, reified, .. } = receiver.as_ref() else {
                // Not reached from user input: the match guard above already matched this shape.
                unreachable!("the guard matches a class literal")
            };
            class_java(code, class, reified.as_deref())
        }
        // A library's top-level extension property (`KClass.java`) is read through its static getter.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            line,
            ..
        } if matches!(symbol.origin, Origin::Kotlin)
            && matches!(
                &symbol.owner,
                Owner::Package {
                    facade: Some(_),
                    ..
                }
            ) =>
        {
            let Owner::Package {
                facade: Some(facade),
                ..
            } = &symbol.owner
            else {
                // Not reached from user input: the match guard above already matched this shape.
                unreachable!("the guard matches a facade")
            };
            let receiver_descriptor = match &symbol.receiver {
                Some(ty) => descriptor(ty)?,
                None => return Err(format!("{}: a property without a receiver", symbol.name)),
            };
            let descriptor = descriptor(&symbol.ty)?;
            let getter = symbol
                .getter_jvm
                .as_ref()
                .and_then(|(name, _)| name.clone())
                .unwrap_or_else(|| getter_name(&symbol.name));
            let method_descriptor = format!("({receiver_descriptor}){descriptor}");
            // An `@InlineOnly` getter is private in its class file, so kotlinc expands its body in place, as for a
            // call (`(-2.5).absoluteValue` is `ldc2_w; invokestatic Math.abs`).
            // Kotlin: libraries/stdlib/jvm/src/kotlin/util/MathJVM.kt:absoluteValue
            // The `@InlineOnly` of a property is on its synthetic `getX$annotations` method, not on the getter.
            if let Some(part) = &symbol.part
                && facades
                    .library_method(
                        part,
                        &format!("{getter}$annotations"),
                        &format!("({receiver_descriptor})V"),
                    )
                    .is_ok_and(|method| method.inline_only)
            {
                let flags = kt_front::symbols::FunctionFlags { return_value_status: 0,
                    inline: true,
                    body_class: Some(part.clone()),
                    ..Default::default()
                };
                let member = FunctionSymbol {
                    name: symbol.name.clone(),
                    owner: symbol.owner.clone(),
                    type_params: symbol.type_params.clone(),
                    receiver: symbol.receiver.clone(),
                    params: Vec::new(),
                    return_type: symbol.ty.clone(),
                    visibility: symbol.visibility,
                    modality: symbol.modality,
                    flags,
                    jvm_name: Some(getter),
                    jvm_descriptor: Some(method_descriptor),
                    origin: symbol.origin,
                    declaration: None,
                    contract: Rc::new(Vec::new()),
                };
                code.call_result = Some(descriptor.clone());
                return crate::library::expand(code, facades, &member, &[], Some(receiver), &[], *line);
            }
            let pushed = expression(code, facades, receiver)?;
            // The receiver is cast to the getter's receiver class, as the function call's is (`xs.indices` of a
            // `List` is `checkcast Collection; getIndices`).
            if let Some(receiver_type) = &symbol.receiver {
                checkcast_parameter(code, receiver, &pushed, receiver_type)?;
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade.clone(),
                getter,
                method_descriptor,
                false,
            ));
            Ok(descriptor)
        }
        // A member extension property of a source class (a companion's `val String.twice`) is read through its getter on
        // the dispatch receiver, which takes the extension receiver as its first parameter, as a member extension
        // function call is (derived from kotlinc output, probe `f1`, row 15r44a5f: `aload_0; aload_1; invokevirtual getTwice`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            dispatch: Some(dispatch),
            extension: Some(receiver),
            ..
        } if matches!(symbol.owner, Owner::Class(_))
            && matches!(symbol.origin, Origin::Source { .. })
            && symbol.receiver.is_some() =>
        {
            let Owner::Class(class) = &symbol.owner else {
                // Not reached from user input: the match guard above already matched this shape.
                unreachable!("the guard matches a class property")
            };
            let owner = class.internal_name();
            let receiver_type = symbol.receiver.clone().expect("the guard checked the receiver");
            let receiver_descriptor = descriptor(&receiver_type)?;
            let descriptor = descriptor(&symbol.ty)?;
            expression(code, facades, dispatch)?;
            let pushed = expression(code, facades, receiver)?;
            if pushed != receiver_descriptor {
                checkcast_parameter(code, receiver, &pushed, &receiver_type)?;
            }
            // A private getter of the companion is called with `invokespecial` (derived from kotlinc output, probe `f3`).
            let opcode = if symbol.visibility == kt_front::symbols::Visibility::Private {
                op::INVOKESPECIAL
            } else {
                op::INVOKEVIRTUAL
            };
            code.insn(Insn::Method(
                opcode,
                owner,
                crate::mangle::getter_name(&symbol.name, &symbol.ty),
                format!("({receiver_descriptor}){descriptor}"),
                false,
            ));
            Ok(descriptor)
        }
        // A top-level extension property is read through its static getter, which takes the receiver.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            ..
        } if matches!(symbol.owner, Owner::Package { .. })
            && matches!(symbol.origin, Origin::Source { .. }) =>
        {
            let Origin::Source { file } = symbol.origin else {
                // Not reached from user input: the match guard above already matched this shape.
                unreachable!("the guard matches a source property")
            };
            let facade = facades
                .get(file)
                .ok_or_else(|| format!("{}: the file of the property is unknown", symbol.name))?
                .clone();
            let receiver_descriptor = match &symbol.receiver {
                Some(ty) => descriptor(ty)?,
                None => return Err(format!("{}: a property without a receiver", symbol.name)),
            };
            let pushed = expression(code, facades, receiver)?;
            if pushed != receiver_descriptor {
                checkcast_parameter(code, receiver, &pushed, symbol.receiver.as_ref().expect("checked above"))?;
            }
            let descriptor = descriptor(&symbol.ty)?;
            // A private extension property read from another class of its file goes through the facade's
            // `access$getX`, which takes the receiver as `$receiver` and calls the private getter (derived from
            // kotlinc output, probe `p4`: `Holder.bump` calls `MainKt.access$getHidden(I)I`).
            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt
            if symbol.visibility == kt_front::symbols::Visibility::Private && code.owner != facade {
                let getter = getter_name(&symbol.name);
                let getter_descriptor = format!("({receiver_descriptor}){descriptor}");
                facades.request_member_at(
                    &facade,
                    crate::access::Synthetic::StaticCall {
                        name: getter.clone(),
                        descriptor: getter_descriptor.clone(),
                        names: vec!["$receiver".to_owned()],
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
                return Ok(descriptor);
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade,
                getter_name(&symbol.name),
                format!("({receiver_descriptor}){descriptor}"),
                false,
            ));
            Ok(descriptor)
        }
        // A property of a value class with no field of its own (`Result.isFailure`) is read with
        // the class's static getter, which takes the underlying value, as kotlinc calls it
        // (`Result.isFailure-impl(Ljava/lang/Object;)Z`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(property),
            dispatch: Some(receiver),
            line,
            ..
        } if (is_value_class_type(&receiver.ty())
            || matches!(receiver.ty(), Type::Flexible(lower, _) if is_value_class_type(&lower)))
            && property.constructor_parameter.is_none()
            && property.field_jvm.is_none()
            && matches!(property.origin, Origin::Kotlin | Origin::Source { .. })
            && let Owner::Class(class) = &property.owner =>
        {
            let underlying = value_class_underlying(class)
                .ok_or_else(|| format!("{}: the underlying type is unknown", property.name))?;
            super::println::platform_value_check(code, receiver)?;
            let pushed = expression_value_receiver(code, facades, receiver)?;
            // A nullable `kotlin.Result` receiver is its box, which the static getter does not take: unboxed first
            // (`n?.isSuccess`, `n.isFailure` after `n != null`; row 15u39c1a).
            if class.internal_name() == "kotlin/Result"
                && (pushed == "Lkotlin/Result;" || is_boxed_nullable_result(code, receiver))
            {
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    "kotlin/Result".to_owned(),
                    "unbox-impl".to_owned(),
                    "()Ljava/lang/Object;".to_owned(),
                    false,
                ));
            }
            let name = property
                .getter_jvm
                .as_ref()
                .and_then(|(name, _)| name.clone())
                .unwrap_or_else(|| getter_name(&property.name));
            let name = if name.ends_with("-impl") { name } else { format!("{name}-impl") };
            let returned = descriptor(&property.ty)?;
            // The getter is a call, marked on its line again only after an inline receiver's expansion reset kotlinc's
            // last line (derived from kotlinc output: `println(runCatching { }.isFailure)` marks, `r.isFailure` of a local `r`
            // does not, `t02`, `runcatch15g6gg`).
            let mapped = code.map_line(*line);
            if matches!(receiver.as_ref(), Expr::Call { function, .. } if function.flags.inline) {
                code.line_mark(mapped);
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                class.internal_name(),
                name,
                format!("({underlying}){returned}"),
                false,
            ));
            Ok(returned)
        }
        // The underlying property of a value class is the value itself. A receiver that comes back boxed (the
        // erased `Object` of a generic read, `pair.first.code`, or the boxed class) is unboxed first:
        // `checkcast Sku; unbox-impl` (derived from kotlinc output, row 15u39e10h); before, `.code` printed
        // `Sku(code=p)`.
        Expr::GetProperty {
            dispatch: Some(receiver),
            ..
        } if is_value_class_type(&receiver.ty())
            || matches!(receiver.ty(), Type::Flexible(lower, _) if is_value_class_type(&lower)) =>
        {
            let pushed = expression(code, facades, receiver)?;
            // A parameter of a value class typed as a platform type (`Flexible`) is the class itself: the lower bound.
            let ty = match receiver.ty() {
                Type::Flexible(lower, _) => *lower,
                other => other,
            };
            if let Type::Class { id, .. } = &ty
                && is_module_value_class(&ty)
                && let Some(underlying) = value_class_underlying(id)
                && pushed != underlying
                && (pushed == OBJECT_DESCRIPTOR || pushed == format!("L{};", id.internal_name()))
            {
                if pushed == OBJECT_DESCRIPTOR {
                    code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
                } else {
                    // A platform local of the class (`val p = dq.poll(); p.v`) is checked before its read, as kotlinc
                    // checks it (`aload; checkNotNull(Object); aload; unbox-impl`; probe `b1`, row 15u40c3b).
                    check_platform_local(code, receiver, &ty);
                }
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    id.internal_name(),
                    "unbox-impl".to_owned(),
                    format!("(){underlying}"),
                    false,
                ));
                return Ok(underlying);
            }
            Ok(pushed)
        }
        // `Colour.Red.name` of an enum entry is the entry's name as a constant (kotlinc, measured on `enumpub15r10a`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            dispatch: Some(receiver),
            ..
        } if symbol.name == "name"
            && matches!(symbol.origin, Origin::Builtin)
            && matches!(&**receiver, Expr::EnumEntry { .. }) =>
        {
            let Expr::EnumEntry { name, .. } = &**receiver else {
                // Not reached from user input: the match guard above already matched this shape.
                unreachable!("the guard checked the receiver")
            };
            code.insn(Insn::Ldc(Constant::String(name.clone())));
            Ok("Ljava/lang/String;".to_owned())
        }
        Expr::GetProperty {
            property,
            dispatch,
            line,
            ..
        } => get_property(code, facades, property, dispatch.as_deref(), *line),
        Expr::SetProperty {
            property,
            dispatch: Some(receiver),
            extension: None,
            value,
            line,
            safe: true,
        } => safe_set_property(code, facades, property, receiver, value, *line),
        Expr::SafeCompound {
            property,
            receiver,
            temp,
            value,
            line,
        } => safe_compound(code, facades, property, receiver, *temp, value, *line),
        Expr::SetProperty {
            property,
            dispatch,
            extension,
            value,
            line,
            safe: _,
        } => {
            set_property(
                code,
                facades,
                property,
                dispatch.as_deref(),
                extension.as_deref(),
                value,
                *line,
            )?;
            Ok("V".to_owned())
        }
        Expr::When {
            subject,
            branches,
            ty,
            exhaustive,
            line,
            ..
        } => {
            // The `when` of a statement has no value, though the front end types it by its branches
            // (`when { c -> i++; else -> n++ }` is `Int`), so its branches are lowered as statements. Only a `when`
            // with a subject or without, and only with increments, blocks, `Unit` and `Nothing` branches (derived from
            // kotlinc output): when all branches that are not `Nothing` have its type, an increment is `iinc` alone
            // (probes f1a, f3b, g1); when the types mix, an increment's value is loaded and popped, a block's last
            // increment too (probes f2 v1, v4, v6, f3 m1, f3a, g3, g6: `iload_1; iinc 1, 1; pop`). Other branches refused.
            let discarded_stmt = std::mem::take(&mut code.discarded_when);
            let statement_when = discarded_stmt && !is_unit(ty) && !is_nothing(ty);
            // A `Unit` `when` used as a value (not a statement, not the discarded tail of an inlined lambda) lowers as
            // a statement, and the `Unit` object is pushed once after the join. Only when no switch lowers it: a switch
            // leaves each branch's value on the stack (`switch_lowered`). Derived from kotlinc output, probes w1, w2, w4
            // (`val y = when (n) { 1 -> { Unit }; else -> { println(n) } }`: `iload_0; iconst_1; if_icmpeq 12; <println>;
            // 12: getstatic kotlin/Unit.INSTANCE; astore_1`, the `when` analogue of `unit_if_branches`).
            let unit_value = !discarded_stmt
                && is_unit(ty)
                && !is_nothing(ty)
                && std::ptr::from_ref::<Expr<'_>>(expr) as usize != code.discarded_if_at;
            let switches_before = code.switch_lowered;
            let shape_ok = |branch: &kt_front::fir::WhenBranch<'a>| {
                matches!(branch.body, Expr::IncDec { .. } | Expr::Block { .. })
                    || super::jump::inline_lambda_increment(&branch.body)
                    || is_nothing(&branch.body.ty())
                    || is_unit(&branch.body.ty())
            };
            // A `Nothing` branch (`else -> throw`) has every type, so it does not make the types differ.
            let same_type = branches
                .iter()
                .filter(|branch| !is_nothing(&branch.body.ty()))
                .all(|branch| branch.body.ty() == *ty);
            // A mixed-type statement `when` takes any branch: each branch's value is discarded as a statement's is
            // (`when (x) { is A -> l.add(1); is B -> s.append('c'); else -> println() }`, probes `u1`, `u2`).
            // A mixed-type statement `when` with a `Nothing` branch (`else -> break`) is an expression of the common
            // type `Any`: each value is boxed and joined, and the joined value is popped once (derived from kotlinc
            // output, probes `u5`, `u7`: `Boolean.valueOf; goto end; ... end: pop`). Other shapes are per branch.
            let joined = statement_when
                && !same_type
                && branches.iter().any(|branch| is_nothing(&branch.body.ty()))
                && branches
                    .iter()
                    .filter(|branch| !is_nothing(&branch.body.ty()))
                    .all(|branch| {
                        !matches!(branch.body, Expr::Block { .. } | Expr::IncDec { .. })
                            && !is_unit(&branch.body.ty())
                    });
            let discarded = statement_when
                && !joined
                && (!same_type || branches.iter().all(shape_ok));
            // A branch that is an inline call of a lambda whose last statement is an increment (`run { x++ }`): kotlinc
            // writes the branch without its value (probe `p6`, row 15r44c5d1). A discarded `when` lowers it (`shape_ok`,
            // `when_branch`); a value `when` keeps the value, so it is refused. The `if` form is row 15r44c5.
            if let Some(branch) = branches
                .iter()
                .find(|branch| !discarded && super::jump::inline_lambda_increment(&branch.body))
            {
                return Err(format!(
                    "line {}: an increment as the result of an inlined lambda in a when branch is not lowered yet (row 15r44c5d)",
                    branch.body.line()
                ));
            }
            let popped_start = code.value_popped_bodies.len();
            if discarded && !same_type {
                // Mixed types: each increment's value is loaded and popped, a block's last increment too
                // (derived from kotlinc output, probes `g3`, `g1`: `iload_3; iinc 3, 1; pop`).
                for branch in branches {
                    match &branch.body {
                        Expr::IncDec { .. } => {
                            code.value_popped_bodies.push(std::ptr::from_ref(&branch.body) as usize);
                        }
                        Expr::Block { statements, .. } => {
                            if let Some(Statement::Expr(last @ Expr::IncDec { .. })) = statements.last() {
                                code.value_popped_bodies.push(std::ptr::from_ref(last) as usize);
                            }
                        }
                        _ => {}
                    }
                }
            }
            let result = if joined {
                Some(OBJECT_DESCRIPTOR.to_owned())
            } else if discarded || is_unit(ty) || is_nothing(ty) {
                None
            } else {
                Some(descriptor(ty)?)
            };
            let saved_when_type = code.when_result_type.replace(!is_non_null_result(ty));
            // A `when` statement is complete without a check on its last branch when it has an `else`, or its subject
            // is a sealed or enum class (`quiet_when`; derived from kotlinc output, probes `e19`, `p2`, `p4`).
            let has_else = branches.iter().any(|branch| branch.conditions.is_empty());
            let sealed_subject = matches!(subject.as_ref(), Some((_, value))
                if matches!(value.ty(), Type::Class { id, .. }
                    if facades.is_sealed(&id.internal_name()) || facades.is_enum(&id.internal_name())));
            let saved_quiet = std::mem::replace(
                &mut code.quiet_when,
                result.is_none() && (has_else || sealed_subject),
            );
            let saved_unit_branches = std::mem::replace(
                &mut code.when_unit_branches,
                (discarded || is_unit(ty) || is_nothing(ty))
                    && (!has_else || !super::jump::primitive_result(ty)),
            );
            code.unit_when = unit_value;
            let lowered = when_expression(
                code,
                facades,
                subject.as_ref(),
                branches,
                result.as_deref(),
                *exhaustive,
                *line,
            );
            code.when_unit_branches = saved_unit_branches;
            code.quiet_when = saved_quiet;
            code.when_result_type = saved_when_type;
            code.value_popped_bodies.truncate(popped_start);
            let pushed = lowered?;
            // A switch that took a `Unit` value returns its `Unit`: each branch pushed one, and the join has a line entry
            // (derived from kotlinc output, probes w3, w6: an entry at the `astore_1` of the join).
            if unit_value && pushed == "Lkotlin/Unit;" {
                code.line_again(*line);
                return Ok(pushed);
            }
            if unit_value && pushed == "V" && code.switch_lowered == switches_before {
                // The join writes a line unless every branch writes no code (`unit_if_branches`).
                if !branches
                    .iter()
                    .all(|branch| super::jump::is_unit_value_branch(&branch.body))
                {
                    code.line_again(*line);
                }
                code.insn(Insn::Field(
                    op::GETSTATIC,
                    "kotlin/Unit".to_owned(),
                    "INSTANCE".to_owned(),
                    "Lkotlin/Unit;".to_owned(),
                ));
                return Ok("Lkotlin/Unit;".to_owned());
            }
            Ok(pushed)
        }
        Expr::SetLocal { id, value, line } => {
            set_local(code, facades, *id, value, *line)?;
            note_lateinit_store(code, *id, value);
            Ok("V".to_owned())
        }
        Expr::Break { loop_key, .. } => {
            let depth = code.loop_depth_of(*loop_key);
            let (_, end) = code.loop_labels(*loop_key)?;
            pop_jump_stack(code, *loop_key);
            jump_out_of_try(code, facades, depth, end)?;
            Ok("V".to_owned())
        }
        Expr::Continue { loop_key, .. } => {
            let depth = code.loop_depth_of(*loop_key);
            let (next, _) = code.loop_labels(*loop_key)?;
            pop_jump_stack(code, *loop_key);
            jump_out_of_try(code, facades, depth, next)?;
            Ok("V".to_owned())
        }
        Expr::If {
            condition,
            then,
            otherwise: None,
            line,
            ..
        } if if_switch_variable(code, condition, then, *line).is_some() => {
            if_statement(code, facades, condition, then, None, *line, true)?;
            Ok("V".to_owned())
        }
        Expr::If {
            condition,
            then,
            otherwise,
            ty,
            line,
        } if is_unit(ty) => {
            if_statement(code, facades, condition, then, otherwise.as_deref(), *line, true)?;
            Ok("V".to_owned())
        }
        Expr::Throw { value, line } => {
            // An `if` thrown is a value of the expected `Throwable`: each branch is cast to it
            // (derived from kotlinc output: `throw if (e is F) e else F(..)` has `checkcast
            // Throwable` in both branches, `BiDiBodyLensSpec.toLens$lambda$0`).
            // A branch smart-cast from a value that is a `Throwable` already is not cast to its
            // smart type: fir2ir casts it only where the expected type needs it.
            let stripped;
            let value: &Expr<'a> = match value.as_ref() {
                Expr::If {
                    condition,
                    then,
                    otherwise: Some(otherwise),
                    ty,
                    line,
                } if throwable_smart_cast(facades, then).is_some()
                    || throwable_smart_cast(facades, otherwise).is_some() =>
                {
                    let strip = |branch: &Expr<'a>| {
                        throwable_smart_cast(facades, branch)
                            .cloned()
                            .unwrap_or_else(|| branch.clone())
                    };
                    stripped = Expr::If {
                        condition: condition.clone(),
                        then: Box::new(strip(then)),
                        otherwise: Some(Box::new(strip(otherwise))),
                        ty: ty.clone(),
                        line: *line,
                    };
                    &stripped
                }
                other => other,
            };
            // `throw x ?: IllegalStateException(..)` of a `x` that is not a `Throwable`: each side is cast to `Throwable`
            // and the elvis ends in one `athrow` (row 15u41d).
            if matches!(value, Expr::Elvis { .. }) {
                let end = code.new_label();
                throw_elvis(code, facades, value, end)?;
                code.mark(end);
                code.op(op::ATHROW);
                return Ok("V".to_owned());
            }
            expression_returning(code, facades, value, "Ljava/lang/Throwable;")?;
            if is_control_flow(value) {
                code.line(*line);
            }
            code.op(op::ATHROW);
            Ok("V".to_owned())
        }
        // A `return@label` of an inlined lambda leaves the lambda's body with its value, which goes to
        // the end of the body, where the lambda's value is (kotlinc's `iconst_0; goto` to the test
        // of `filter`'s predicate; derived from kotlinc output, `DefaultCookieStorage.retrieve`).
        Expr::Return { target, value, line }
            if code
                .lambda_returns
                .iter()
                .any(|(key, ..)| key == target) =>
        {
            let index = code
                .lambda_returns
                .iter()
                .rposition(|(key, ..)| key == target)
                .expect("a lambda with the target is found");
            let (label, wanted, depth) = (
                code.lambda_returns[index].1,
                code.lambda_returns[index].2.clone(),
                code.lambda_returns[index].4,
            );
            code.lambda_returns[index].3 = true;
            // The value of the lambda's result, kept on the stack unless the lambda is `Unit`.
            let mut returned = None;
            if let Some(value) = value {
                let descriptor = expression(code, facades, value)?;
                if wanted == "V" {
                    discard(code, &descriptor);
                } else if descriptor != wanted
                    && !(descriptor.starts_with(['L', '[']) && wanted.starts_with(['L', '[']))
                {
                    if !descriptor.starts_with(['L', '['])
                        && crate::lambda::boxed(&descriptor) == wanted
                    {
                        crate::lambda::box_value(code, &descriptor);
                        returned = Some(wanted.clone());
                    } else {
                        return Err(format!(
                            "a return of {descriptor} from an inlined lambda of {wanted} is not lowered yet (line {line})"
                        ));
                    }
                } else {
                    returned = Some(wanted.clone());
                }
            } else if wanted != "V" {
                return Err(format!(
                    "a return without a value from an inlined lambda of {wanted} is not lowered yet (line {line})"
                ));
            }
            // The `finally` blocks of the `try`s the lambda's body is in, above its depth, are copied before
            // the jump to its end (`unwindBlockStack`, row 15u22f1). A value jump out of them to a lambda that
            // ends in a `try` lands one `nop` early, which is not lowered yet (row 15u22f1d).
            let saved_temporaries = code.save_slots();
            let unwinding = code.finally_above(depth);
            if unwinding && returned.is_some() {
                return Err(format!(
                    "a return@label with a value out of a try with a finally in an inlined lambda is not lowered yet (line {line}, row 15u22f1d)"
                ));
            }
            let end = unwinding.then(|| code.new_label());
            if let Some(end) = end {
                match &returned {
                    Some(descriptor) => {
                        let temp = code.temporary(descriptor);
                        copy_locals_from_store(code, facades, descriptor, temp, depth, end)?;
                        code.load(descriptor, temp);
                    }
                    None => unwind_finally(code, facades, depth, end)?,
                }
                // The jump to the lambda's end writes the return's line again after the copies (derived from
                // kotlinc output, probe `lab3`: `line 5`, the `return@forEach`, at the `goto`).
                if *line != 0 {
                    code.line_again(*line);
                }
            }
            code.insn(Insn::Jump(op::GOTO, label));
            if let Some(end) = end {
                code.mark(end);
            }
            code.free_temporaries(saved_temporaries);
            Ok("V".to_owned())
        }
        // A `return` of an inline function being expanded (or of a lambda inside it) leaves the expansion with
        // its value, which goes to the expansion's end, as kotlinc has it.
        Expr::Return { target, value, line }
            if code
                .frames
                .iter()
                .any(|frame| frame.return_key == Some(*target)) =>
        {
            // A return to a frame outside an inlined lambda of a library `try` with a `finally` leaves that `try`
            // (row 15h243b, `library_finally_frames`).
            if let Some(base) = code.library_finally_frames
                && code
                    .frames
                    .iter()
                    .rposition(|frame| frame.return_key == Some(*target))
                    .is_some_and(|at| at < base)
            {
                return Err(format!(
                    "a non-local return out of an inlined lambda in a `try` with a `finally` of a library body (`use`) is not lowered yet (line {line}, row 15h243b)"
                ));
            }
            code.returns += 1;
            let frame = code
                .frames
                .iter()
                .rev()
                .find(|frame| frame.return_key == Some(*target))
                .expect("a frame with the target is found");
            let (label, wanted, depth, generic) =
                (frame.return_label, frame.return_descriptor.clone(), frame.try_depth, frame.return_generic);
            // The value of a generic function's `return` keeps its own type where the erased `Object` would be
            // (`String` for `T = String`, `I` for `T = Int`, no box): a `finally` copy stores it in a temporary
            // of that type. Derived from kotlinc output, probes `p9` (`wrap { "v" + "w" }`: `astore_1`, the copy,
            // `aload_1`, `goto`, `areturn` in a `String` method) and `p11` (`wrap { 40 + 2 }`: `bipush 42;
            // istore_1`, the copy, `iload_1`, `goto`, `ireturn`). A non-generic `Object` return still boxes.
            let mut stored = wanted.clone();
            if let Some(value) = value {
                let descriptor = expression(code, facades, value)?;
                if descriptor != wanted {
                    if !descriptor.starts_with('L')
                        && wanted.starts_with('L')
                        && crate::lambda::boxed(&descriptor) == wanted
                    {
                        crate::lambda::box_value(code, &descriptor);
                    } else if wanted == "Ljava/lang/Object;"
                        && descriptor != "V"
                        && (descriptor.starts_with(['L', '[']) || generic)
                    {
                        stored = descriptor;
                    } else {
                        return Err(format!(
                            "a return of {descriptor} from an inline function of {wanted} is not lowered yet (line {line})"
                        ));
                    }
                }
            }
            // The `try`s the expansion has inside it are unwound, as kotlinc's `generateFinallyBlocksIfNeeded` does
            // for the expanded function's own body: the `try`s around the call are not (row 15u22f1).
            let unwinding = code.finally_above(depth);
            let saved_temporaries = code.save_slots();
            let end = unwinding.then(|| code.new_label());
            if let Some(end) = end {
                let temp = (value.is_some() && wanted != "V").then(|| code.temporary(&stored));
                let exchanged = exchange_expansion_lines(code);
                match temp {
                    Some(temp) => {
                        copy_locals_from_store(code, facades, &stored, temp, depth, end)?;
                        code.load(&stored, temp);
                    }
                    None => unwind_finally(code, facades, depth, end)?,
                }
                if exchanged {
                    swap_expansion_lines(code);
                }
                // The jump out of the expansion writes the return's line again after the copies of the `finally`
                // blocks (derived from kotlinc output, probe `wrapt` of row 15h243b2: `line 18` at the `goto` after
                // `return f()`'s copy inside `wrap`'s expansion).
                if *line != 0 {
                    code.line_again(*line);
                }
            }
            code.insn(Insn::Jump(op::GOTO, label));
            if let Some(end) = end {
                code.mark(end);
            }
            code.free_temporaries(saved_temporaries);
            // A generic value keeps its type as the expansion's value (`returned_value`, read by `inline_body`'s
            // caller), so the expansion's end returns it with its own opcode (`areturn`, `ireturn`), as kotlinc
            // does (probes `p9`, `p11`). The part itself stays `V`: its value jumps, it is not merged into the `try`.
            if stored != wanted
                && let Some(frame) = code.frames.iter_mut().rev().find(|frame| frame.return_key == Some(*target))
            {
                frame.returned_value = Some(stored);
            }
            Ok("V".to_owned())
        }
        Expr::Return { value, line, .. } => {
            // A return to the function out of an inlined lambda of a library `try` with a `finally` (`use`) copies
            // that `finally` first, which is not lowered yet (row 15h243b, `library_finally_frames`).
            if code.library_finally_frames.is_some() {
                return Err(format!(
                    "a non-local return out of an inlined lambda in a `try` with a `finally` of a library body (`use`) is not lowered yet (line {line}, row 15h243b)"
                ));
            }
            // A `kotlin.Result` returned as a type other than `Result` is boxed by kotlinc (`return r` of a function
            // that returns `Any` is `aload_0; box-impl; areturn`), which is not lowered yet (row 15u39c2).
            // A value class returned from a method that returns another descriptor (`return l` in a function of
            // return type `Any`) is boxed by kotlinc, which is not lowered yet (row 15u40f).
            if !code.is_lambda
                && let Some(value) = value.as_deref()
                && is_any_value_class(&value.ty())
                && !is_boxed_nullable_primitive(&value.ty())
                && !is_non_null_result(&value.ty())
                && code.function_descriptor.rfind(')').is_some_and(|close| {
                    // The value's own descriptor: a non-null value class is its underlying value, a nullable one its
                    // box over a primitive (`LLabel;`) or its nullable underlying over a reference (`Sku?` is `String`,
                    // as `descriptor` writes it; derived from kotlinc output, probe p1 of row 15u40f1, `localCastNullable`).
                    descriptor(&value.ty()).is_ok_and(|expected| code.function_descriptor[close + 1..] != expected)
                })
                && !code.function_descriptor.rfind(')').is_some_and(|close| {
                    value_boxed_as(&value.ty(), &code.function_descriptor[close + 1..])
                })
            {
                return Err(format!(
                    "line {line}: a value class returned as another type is not boxed yet (row 15u40f)"
                ));
            }
            // A return out of an inlined lambda or an expansion leaves the `finally`s of all the `try`s around it,
            // as a return out of a function does (row 15u22f1).
            code.returns += 1;
            // A `return Unit` of a function that returns `void` is a plain `return`: the `Unit` object is
            // not loaded (derived from kotlinc output, row 15r19q5).
            let void_result = code.function_descriptor.ends_with(")V");
            // `return if (c) Unit else Unit` of a `void` function is the `if` as statements, then a plain `return`
            // (derived from kotlinc output, probe `p3`: `ifeq; return`).
            let void_if = match value.as_deref() {
                Some(Expr::If {
                    condition,
                    then,
                    otherwise: Some(otherwise),
                    ty,
                    line,
                }) if void_result
                    && !code.is_lambda
                    && code.frames.is_empty()
                    && is_unit_if_shape(ty, then, otherwise) =>
                {
                    Some((condition, then, otherwise, *line))
                }
                _ => None,
            };
            if let Some((condition, then, otherwise, line)) = void_if {
                unit_if_branches(code, facades, condition, then, otherwise, line, false)?;
            }
            let value = match value.as_deref() {
                _ if void_if.is_some() => None,
                Some(unit) if is_unit_object(unit) && void_result && !code.is_lambda && code.frames.is_empty() => None,
                _ => value.as_ref(),
            };
            code.return_value_at = value.map_or(0, |value| std::ptr::from_ref::<Expr<'_>>(value) as usize);
            match value {
                Some(value) => {
                    // A platform value's not-null check holds the value in a temporary taken before the
                    // value is computed (`irLetS`); the temporary is left out (`dup`) unless the check
                    // has the line of a type operator inside the value, which marks it between the
                    // store and the load.
                    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:visitTypeOperator
                    let platform_check = code.returns_non_null
                        && !code.is_lambda
                        && code.frames.is_empty()
                        && platform_text(value).is_some();
                    let check = platform_check.then(|| PlatformCheck::begin(code));
                    // A library expansion's generic value is checked before its cast
                    // (`library::expand`).
                    code.checked_before_cast = false;
                    if platform_check
                        && matches!(value.as_ref(), Expr::Call { function, .. } if function.flags.inline)
                    {
                        code.check_before_cast = platform_text(value).map(|text| (code.library_depth + 1, text));
                    }
                    // A value returned from a `try` body is held in a temporary taken before it is
                    // computed, which kotlinc's optimizations remove: its slot stays taken (the
                    // `catch` takes it again), and the `nop` that ends an expansion stays before the
                    // return, which marks its line again (derived from kotlinc output, `compslot15s4`).
                    let try_return = code.try_bodies > 0 && code.frames.is_empty() && !code.is_lambda;
                    let saved = code.save_slots();
                    if try_return {
                        let returned = code
                            .function_descriptor
                            .rfind(')')
                            .map(|close| code.function_descriptor[close + 1..].to_owned())
                            .unwrap_or_default();
                        code.temporary(&returned);
                    }
                    // An `if` returned for a supertype of its own class casts each branch, as an
                    // expression body's does (`return if (c) { .. } else ".."` as `CharSequence`).
                    let wanted_return = code
                        .function_descriptor
                        .rfind(')')
                        .map(|close| code.function_descriptor[close + 1..].to_owned())
                        .filter(|_| !code.is_lambda && code.frames.is_empty());
                    // A Java generic call of a value class returned as that non-null class is read by the return: checked,
                    // cast and unboxed (`fun first(al: ArrayList<Id>): Id = al.get(0)`; derived from kotlinc output, probe
                    // `d3`: `get; dup; ldc "get(...)"; checkNotNullExpressionValue; checkcast Id; unbox-impl; ireturn`).
                    let outer_java_use = code.java_value_use;
                    if let Some(wanted) = wanted_return.as_deref()
                        && java_value_class_call(value)
                        && let Type::Class { id, nullable: false, .. } = match value.ty() {
                            Type::Flexible(lower, _) => *lower,
                            ty => ty,
                        }
                        && value_class_underlying(&id).as_deref() == Some(wanted)
                    {
                        code.java_value_use = Some((
                            std::ptr::from_ref(value.as_ref()) as usize,
                            JavaValueUse::NonNull,
                        ));
                    }
                    let mut descriptor = match &wanted_return {
                        Some(wanted)
                            if matches!(
                                value.as_ref(),
                                Expr::If { .. }
                                    | Expr::TypeOp {
                                        operator: kt_front::fir::TypeOperator::SmartCast,
                                        ..
                                    }
                            ) =>
                        {
                            code.join_sink_non_null = code.returns_non_null && !code.is_lambda && code.frames.is_empty();
                            let lowered = expression_returning(code, facades, value, wanted);
                            code.join_sink_non_null = false;
                            lowered?
                        }
                        // A platform wrapper returned for a nullable wrapper (`fun f(s: String): Int? = Integer.getInteger(s)`) is
                        // returned as it is: kotlinc has no check and no unboxing (derived from kotlinc output, probe
                        // `y25`: `invokestatic getInteger; areturn`).
                        _ if wanted_return.as_deref().is_some_and(|wanted| wanted.starts_with('L'))
                            && matches!(value.as_ref(), Expr::Call { function, .. } if matches!(function.origin, Origin::Java) && function.name != "valueOf")
                            && matches!(value.ty(), Type::Flexible(..))
                            && wanted_return.as_deref().is_some_and(|wanted| {
                                descriptor(&value.ty()).is_ok_and(|prim| crate::lambda::boxed(&prim) == wanted)
                            }) =>
                        {
                            code.boxed_store = true;
                            let lowered = expression(code, facades, value);
                            code.boxed_store = false;
                            lowered?
                        }
                        // A platform local returned for a non-null primitive is kept as its wrapper (`Integer`), checked
                        // and unboxed below, not unboxed at its load (derived from kotlinc output, probe `platret15u42a4`).
                        _ if wanted_return.as_deref().is_some_and(|wanted| matches!(wanted, "I" | "J"))
                            && code.returns_non_null
                            && !code.is_lambda
                            && code.frames.is_empty()
                            && matches!(value.as_ref(), Expr::GetLocal { id, .. } if !code.var_locals.contains(id))
                            && matches!(value.ty(), Type::Flexible(..)) =>
                        {
                            code.keep_platform_wrapper = true;
                            let lowered = expression(code, facades, value);
                            code.keep_platform_wrapper = false;
                            lowered?
                        }
                        _ => {
                        code.returned_expansion = !code.is_lambda
                            && matches!(value.as_ref(), Expr::Call { function, .. } if function.flags.inline);
                        let lowered = expression(code, facades, value);
                        code.returned_expansion = false;
                        lowered?
                    }
                    };
                    code.java_value_use = outer_java_use;
                    // A non-null `kotlin.Result` returned from a function that does not return `Result` is boxed by its
                    // `box-impl` (`return r` of a function that returns `Any` is `aload_0; box-impl; areturn`; derived from
                    // kotlinc output, row 15u39c2).
                    if !code.is_lambda && !code.returns_result && is_non_null_result(&value.ty()) {
                        descriptor = box_for(code, &descriptor, &value.ty());
                    }
                    // An erased primitive read (`items[i]` of `ArrayList<Int>`) returned for a reference result is cast to
                    // its wrapper, not unboxed and boxed again: `fun f(items: ArrayList<Int>, i: Int): Any = items[i]` is
                    // `checkcast Integer; areturn` (derived from kotlinc output, probe `15u42a6b3baab`).
                    if let Some(wanted) = wanted_return.as_deref()
                        && let Some(wrapped) = erased_read_as_wrapper(code, value, &descriptor, wanted)
                    {
                        descriptor = wrapped;
                    }
                    // A value class returned as another reference type (`return q` of a function that returns `Any`) is
                    // boxed by its `box-impl`, derived from kotlinc output (probe grid, row 15u40f).
                    if !code.is_lambda
                        && code.function_descriptor.rfind(')').is_some_and(|close| {
                            value_boxed_as(&value.ty(), &code.function_descriptor[close + 1..])
                        })
                    {
                        descriptor = box_checked(code, &descriptor, &value.ty());
                    }
                    // A platform `Int!` value returned for a primitive result is checked and unboxed, as kotlinc
                    // does (`dup; ldc "ai(...)"; checkNotNullExpressionValue; checkcast Number; intValue; ireturn`;
                    // derived from kotlinc output, row 15r35aq9).
                    if let Some(wanted) = &wanted_return
                        && !wanted.starts_with('L')
                        && descriptor == crate::lambda::boxed(wanted)
                        && matches!(value.ty(), Type::Flexible(..))
                    {
                        // A platform local returned for a primitive result is checked with `checkNotNull` before its
                        // load, then unboxed with no check of its own (`val node = q.poll(); return node`, `Int!`:
                        // `aload_1; checkNotNull(Object); aload_1; intValue; ireturn`; derived from kotlinc output,
                        // probe `platret15u42a4`).
                        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:IMPLICIT_NOTNULL
                        // A `var` local is not checked (`var v = ai(n); v = 7; return v` has no check, probe fixture platop15r35aq8x).
                        let local = matches!(value.as_ref(), Expr::GetLocal { id, .. } if !code.var_locals.contains(id));
                        if local && code.returns_non_null && !code.is_lambda && code.frames.is_empty() {
                            check_platform_slot(code);
                        }
                        descriptor = unbox_platform_operand(code, descriptor, value, wanted, !local)?;
                    }
                    if try_return {
                        code.free_temporaries(saved);
                    }
                    code.check_before_cast = None;
                    let checked_before_cast = std::mem::take(&mut code.checked_before_cast);
                    let check = check.map(|check| check.end(code));
                    // The value of an `@InlineOnly` call is returned without the `nop` that ends its expansion.
                    if code.expansion_inline_only
                        && matches!(value.as_ref(), Expr::Call { .. })
                        && !try_return
                    {
                        code.drop_last_nop();
                    }
                    if try_return && *line != 0 && code.ends_with_nop() {
                        code.line_again(*line);
                    }
                    // A platform value returned for a non-null type is checked, as an expression
                    // body's is.
                    if code.returns_non_null
                        && !checked_before_cast
                        && !code.is_lambda
                        && code.frames.is_empty()
                        && (descriptor.starts_with('L') || descriptor.starts_with('['))
                        && let Some(text) = platform_text(value)
                    {
                        let return_line = code.last_line();
                        let kept = check.is_some_and(|check| check.emit(code, text));
                        if kept && let Some(line) = return_line {
                            code.raw_line(line);
                        }
                        // A platform value of a reified class returned from a reified function is cast to its
                        // return class after the check (`inline fun <reified E : Event> record(): String =
                        // E::class.java.simpleName`: `dup; ldc; checkNotNullExpressionValue; checkcast String`).
                        // Derived from kotlinc output, sweep `s15u37i10`; same rule as `facade.rs` for expression bodies.
                        if code.reified_marker
                            && descriptor != OBJECT_DESCRIPTOR
                            && descriptor.starts_with('L')
                            && crate::facade::platform_on_reified_class(value)
                        {
                            code.insn(Insn::Type(
                                op::CHECKCAST,
                                descriptor[1..descriptor.len() - 1].to_owned(),
                            ));
                        }
                    }
                    // A platform local returned for a non-null type is checked with `checkNotNull`
                    // before its load, as a platform local given to a non-null parameter is
                    // (`val base = if (..) Duration.ZERO else ..; return base`, derived from kotlinc output).
                    if code.returns_non_null
                        && !code.is_lambda
                        && code.frames.is_empty()
                        && matches!(value.as_ref(), Expr::GetLocal { .. })
                        && matches!(value.ty(), Type::Flexible(..))
                        && descriptor.starts_with('L')
                    {
                        check_platform_slot(code);
                    }
                    // A platform join returned for a non-null type is checked as a local is (`check_join_value`).
                    if code.returns_non_null
                        && !code.is_lambda
                        && code.frames.is_empty()
                        && is_platform_join(value)
                        && descriptor.starts_with('L')
                    {
                        check_join_value(code);
                    }
                    // An erased generic call's value (`lens(v, t)` of `<R : OUT>`) is cast to the
                    // function's result, as the call's value is coerced (derived from kotlinc output).
                    let wanted_result = code
                        .function_descriptor
                        .rfind(')')
                        .map(|close| code.function_descriptor[close + 1..].to_owned());
                    if descriptor == OBJECT_DESCRIPTOR
                        && !code.is_lambda
                        && code.frames.is_empty()
                        && matches!(value.as_ref(), Expr::Call { function, .. }
                            if matches!(function.return_type, Type::Param { .. }))
                        && let Some(wanted) = wanted_result.clone()
                        && wanted.starts_with('L')
                        && wanted != descriptor
                    {
                        code.insn(Insn::Type(op::CHECKCAST, wanted[1..wanted.len() - 1].to_owned()));
                        descriptor = wanted;
                    }
                    // An erased value of a type parameter returned for a primitive result (`return w.v` of a
                    // `W<Int>`) is read as that primitive: `checkcast Number; intValue; ireturn` (the same as
                    // `val x: Int = w.v`, derived from kotlinc output, row 15u38u5f).
                    if descriptor.starts_with('L')
                        && !code.is_lambda
                        && code.frames.is_empty()
                        && let Some(wanted) = wanted_result.as_deref()
                        && matches!(wanted, "I" | "J" | "F" | "D")
                    {
                        descriptor =
                            erased_number_read_checked(code, facades, value, &descriptor, wanted, true);
                    }
                    // The value of a return out of a `try` with a `finally` is held in a temporary while the
                    // `finally` blocks are copied, then loaded (`generateFinallyBlocksIfNeeded`). A cast or a box
                    // after the load is not lowered yet with it.
                    // The value is cast and boxed to the function's result before the `finally` blocks are copied,
                    // as kotlinc materializes a return's value at the function's type first (`visitReturn`); the
                    // temporary has that type (row 15u22f2).
                    let unwinding = code.finally_above(0);
                    if unwinding {
                        if descriptor == "V" {
                            return Err(format!(
                                "a return of {descriptor} out of a try with a finally is not lowered yet (line {line}, row 15u22f2)"
                            ));
                        }
                        descriptor = cast_return_value(code, value.as_ref(), descriptor);
                        // The value must now have the function's result type, or the copies would be written
                        // over a wrong value (row 15u22f2).
                        if let Some(wanted) = wanted_result_descriptor_of(code)
                            && descriptor != wanted
                            && !(descriptor.starts_with(['L', '[']) && wanted.starts_with(['L', '[']))
                        {
                            return Err(format!(
                                "a return of {descriptor} out of a try with a finally to {wanted} is not lowered yet (line {line}, row 15u22f2)"
                            ));
                        }
                    }
                    let saved_temporaries = code.save_slots();
                    let return_end = unwinding.then(|| code.new_label());
                    if let Some(end) = return_end {
                        let temp = code.temporary(&descriptor);
                        // The value's temporary is stored without the line an expansion left for its value
                        // (as `store_value` does for a `try`).
                        if std::mem::take(&mut code.line_after_expansion)
                            && let Some(last) = code.last_line()
                        {
                            code.drop_line_at_end(last);
                        }
                        let exchanged = exchange_expansion_lines(code);
                        if exchanged {
                            code.copy_split_base = code.frames.first().map(|frame| frame.open_base);
                            // The value is stored on the first line of the innermost `finally` copied (derived from
                            // kotlinc output, probe `userinline` of row 15h243b2: `line 21` at the `astore` of `"user"`).
                            if let Some(finally) = code.try_frames.iter().rev().find_map(|frame| frame.finally.clone()) {
                                code.line_mark_again(finally_line(&finally));
                                // The copy writes its first line again after the store.
                                code.line_reset_at = Some(code.line_count());
                            }
                        }
                        copy_locals_from_store(code, facades, &descriptor, temp, 0, end)?;
                        code.copy_split_base = None;
                        if exchanged {
                            swap_expansion_lines(code);
                        }
                        code.load(&descriptor, temp);
                    }
                    code.free_temporaries(saved_temporaries);
                    // The `return` marks its line at the return instruction, which a value on
                    // other lines (`a\n.b()`) has left.
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitReturn
                    if *line != 0 && matches!(value.as_ref(), Expr::GetProperty { .. }) {
                        code.line_return(*line);
                    } else if *line != 0 && unsigned_operation(value) && code.line_reset_at == Some(code.line_count()) {
                        // The expansion of an unsigned operation resets its last line: the `return` writes it again
                        // (`fun g(u: UInt, v: UInt): UInt { return u * v }`, probe `p1`).
                        code.line_again(*line);
                    } else if *line != 0
                        && code.line_reset_at == Some(code.line_count())
                        && matches!(value.as_ref(), Expr::Call { function, args, .. }
                            if function.flags.inline
                                && args.iter().any(|a| matches!(a, Argument::Value(Expr::Lambda(_)))))
                    {
                        // After an inline call with a lambda, kotlinc has forgotten its last line, so
                        // the `return` writes its line again even when it is the same (`return
                        // b.use { it.available() }`; an `@InlineOnly` call without a lambda, `return
                        // s.isEmpty()`, leaves none; derived from kotlinc output, `useintret15s7`).
                        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitReturn
                        let mapped = code.map_line(*line);
                        code.line_mark(mapped);
                    } else if *line != 0
                        && matches!(value.as_ref(), Expr::Call { function, extension, dispatch, .. }
                            if crate::library::is_result_erased_member(extension.as_deref().or(dispatch.as_deref()), function.name.as_str()))
                        && code.lines.len() >= 2
                        && code.last_line() == Some(code.map_line(value.line()))
                    {
                        // The erased value of a `Result`'s `getOrThrow()` is cast or unboxed after the call's line was
                        // written, and the return writes the line again after the unbox, at `ireturn` (derived from
                        // kotlinc output, probe p9 of row 15u45b4e2: `line 3: 21; line 3: 34` for `checkcast Number;
                        // intValue; ireturn`). The expansion's own entry at the unbox is replaced by the return's.
                        code.lines.pop();
                        code.line_again(*line);
                    } else if *line != 0 {
                        code.line(*line);
                    }
                    // A return out of an inlined body after copies writes no line, as kotlinc has none (row 15u22f1).
                    if unwinding && code.inline_depth() > 0 {
                        code.hide_last_line();
                    }
                    if !unwinding {
                        // The `nop` that ends an `@InlineOnly` call's expansion is optional when the value is cast
                        // after it: the cleanup drops it, as kotlinc's `checkcast` of `return run { sortedSetOf() }`
                        // has no `nop` before it (derived from kotlinc output, probe `retinline15u49caa`, `a7`).
                        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantNopsCleanupMethodTransformer.kt:transform
                        if matches!(value.as_ref(), Expr::Call { function, .. } if function.flags.inline) {
                            code.optional_expansion_nop();
                        }
                        descriptor = cast_return_value(code, value.as_ref(), descriptor);
                    }
                    // A value of type `Nothing` (a call of a function returning it, `return fail()`, `return
                    // runCatching { .. }.getOrThrow()`) ends with kotlinc's exception, not a return (`nothing_call_end`).
                    if is_nothing(&value.ty()) {
                        nothing_call_end(code, value.as_ref(), &descriptor);
                    } else {
                        code.return_value(&descriptor);
                    }
                    if let Some(end) = return_end {
                        code.mark(end);
                    }
                }
                None => {
                    let return_end = code.finally_above(0).then(|| code.new_label());
                    if let Some(end) = return_end {
                        let exchanged = exchange_expansion_lines(code);
                        if exchanged {
                            code.copy_split_base = code.frames.first().map(|frame| frame.open_base);
                        }
                        unwind_finally(code, facades, 0, end)?;
                        code.copy_split_base = None;
                        if exchanged {
                            swap_expansion_lines(code);
                        }
                        // The `return` marks its line after the copies (`visitReturn`, `markLineNumber`), except
                        // a return out of an inlined body, whose line kotlinc does not write (row 15u22f1).
                        if *line != 0 {
                            code.line(*line);
                            if code.inline_depth() > 0 {
                                code.hide_last_line();
                            }
                        }
                    }
                    code.op(op::RETURN);
                    if let Some(end) = return_end {
                        code.mark(end);
                    }
                }
            }
            Ok("V".to_owned())
        }
        Expr::SafeIncDec {
            target,
            temp,
            function,
            prefix,
            ty,
            line,
        } => {
            let discarded = std::mem::take(&mut code.statement_increment);
            // A postfix increment that ends a discarded inline lambda is not lowered here (row 15r44a2a).
            std::mem::take(&mut code.inline_tail_increment);
            safe_increment(
                code,
                facades,
                target,
                *temp,
                &function.name,
                *prefix,
                discarded,
                ty,
                *line,
            )
        }
        Expr::IncDec {
            target,
            function,
            prefix,
            line,
            setter,
            ..
        } => {
            let discarded = std::mem::take(&mut code.statement_increment);
            let tail = std::mem::take(&mut code.inline_tail_increment);
            if let (Some(setter), Expr::Call { .. }) = (setter, &**target) {
                return increment_delegated_local(
                    code,
                    facades,
                    target,
                    setter,
                    &function.name,
                    *prefix,
                    discarded,
                    tail,
                    *line,
                );
            }
            if let Expr::GetLocal { id, .. } = &**target {
                if let Some(result) = increment_object_local(code, *id, function, *prefix, discarded, tail) {
                    return result;
                }
                return increment_local(code, *id, &function.name, *prefix, discarded, tail, *line);
            }
            // `x++` on an `Int?` local smart cast to `Int`, as a statement: read with `intValue`, the old value
            // in a temporary, then the sum boxed back into the local (derived from kotlinc output, row 15u12a:
            // `aload; intValue; istore_1; iload_1; iconst_1; iadd; Integer.valueOf; astore_0`).
            if let Expr::TypeOp { operand, .. } = &**target
                && let Expr::GetLocal { id, .. } = &**operand
                && let Some(result) = increment_boxed_int_local(code, *id, &function.name, *prefix, discarded)
            {
                return result;
            }
            // `a[i]++` on an `IntArray` or an `Array<Int>` element (row 15u36a).
            if let Some(result) = increment_element(code, facades, target, function, *prefix, discarded, *line) {
                return result;
            }
            // Other smart-cast targets are not lowered yet (row 15u12a).
            if let Expr::TypeOp { .. } = &**target {
                return Err(format!(
                    "line {line}: increment of a smart-cast value in this form is not lowered yet (row 15u12a)"
                ));
            }
            // A `lateinit` companion `var` of a class type with its own `inc` member (row 15r44a5i1).
            if let Some(result) =
                increment_lateinit_companion(code, facades, target, function, *prefix, discarded, tail && !*prefix)
            {
                return result;
            }
            increment_property(code, facades, target, &function.name, *prefix, discarded, tail, *line)
        }
        other => Err(format!("unsupported expression at line {}", other.line())),
    }
}

/// The box of a nullable `kotlin.Result` call read as its non-null value (`!!`): `checkcast kotlin/Result; unbox-impl`,
/// leaving the underlying `Object`, which is what a non-null `Result` value is (row 15u39c8a1).
fn unbox_boxed_call(code: &mut Code<'_>) -> String {
    code.insn(Insn::Type(op::CHECKCAST, "kotlin/Result".to_owned()));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "kotlin/Result".to_owned(),
        "unbox-impl".to_owned(),
        "()Ljava/lang/Object;".to_owned(),
        false,
    ));
    OBJECT_DESCRIPTOR.to_owned()
}
