//! Types as the checker sees them: class types with arguments, type parameters, Java's flexible
//! (platform) types.

use crate::names::ClassId;

/// A type parameter, by its index in the session's arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TypeParamId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Variance {
    In,
    Out,
    Invariant,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TypeArg {
    Star,
    Type(Variance, Type),
}

#[derive(Debug, Clone)]
pub struct TypeAbbrev {
    pub id: ClassId,
    pub args: Vec<TypeArg>,
    pub nullable: bool,
}

#[derive(Debug, Clone, Default)]
struct TypeMetaInner {
    abbreviated: Option<TypeAbbrev>,
    parameter_name: Option<String>,
    /// True when this typealias expansion originated in a class supertype's type argument
    /// (`fun interface Filter : (HttpHandler) -> HttpHandler`), which FIR keeps unexpanded so
    /// `FirJvmSignatureSerializer.mapTypeDefault` emits `methodSignature` when inferred as a
    /// function's return type.
    unexpanded_alias: bool,
    /// A JDK member's enhanced result (`Optional.of`): kotlinc writes `EnhancedNullability` on it.
    enhanced: bool,
    /// A definitely-not-null type parameter (`T & Any`): the lower bound of a platform type whose
    /// type parameter is nullable, as K2 makes it after a substitution. kotlinc writes it with
    /// `Type.flags = 2` and the function gets the `DefinitelyNonNullableTypes` version requirement.
    definitely_not_null: bool,
    /// A `suspend` function type (`suspend SequenceScope<T>.() -> Unit`), from `Type.flags` `SUSPEND_TYPE` (bit 0).
    suspend: bool,
    /// The type arguments of the outer class of an inner class type (`Bst<Int>.Cursor`): the type parameters of
    /// the outer class that the inner class's supertypes and members mention. Empty when unknown.
    outer: Vec<TypeArg>,
}

/// Non-semantic metadata carried by a `Type` for Kotlin metadata emission (`abbreviated_type`
/// from a typealias expansion, and `@ParameterName` from a named function-type parameter).
/// Excluded from `PartialEq`/`Eq`/`Hash` so two identical expanded types remain equal.
#[derive(Debug, Clone, Default)]
pub struct TypeMeta(Option<Box<TypeMetaInner>>);

impl PartialEq for TypeMeta {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for TypeMeta {}

impl std::hash::Hash for TypeMeta {
    fn hash<H: std::hash::Hasher>(&self, _state: &mut H) {}
}

impl TypeMeta {
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    pub fn abbreviated(&self) -> Option<&TypeAbbrev> {
        self.0.as_ref().and_then(|inner| inner.abbreviated.as_ref())
    }

    pub fn parameter_name(&self) -> Option<&str> {
        self.0
            .as_ref()
            .and_then(|inner| inner.parameter_name.as_deref())
    }

    pub fn is_enhanced(&self) -> bool {
        self.0.as_ref().is_some_and(|inner| inner.enhanced)
    }

    pub fn set_enhanced(&mut self, value: bool) {
        if value {
            self.0
                .get_or_insert_with(|| Box::new(TypeMetaInner::default()))
                .enhanced = true;
        } else if let Some(inner) = self.0.as_mut() {
            inner.enhanced = false;
            if inner.abbreviated.is_none()
                && inner.parameter_name.is_none()
                && !inner.suspend
                && inner.outer.is_empty()
            {
                self.0 = None;
            }
        }
    }

    /// Whether the function type is a `suspend` one.
    pub fn is_suspend(&self) -> bool {
        self.0.as_ref().is_some_and(|inner| inner.suspend)
    }

    /// Marks the function type as `suspend`; it is never unmarked (a substitution builds a new type).
    pub fn set_suspend(&mut self) {
        self.0
            .get_or_insert_with(|| Box::new(TypeMetaInner::default()))
            .suspend = true;
    }

    pub fn is_definitely_not_null(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|inner| inner.definitely_not_null)
    }

    /// Marks the type as definitely not null; it is never unmarked (a substitution builds a new type).
    pub fn set_definitely_not_null(&mut self) {
        self.0
            .get_or_insert_with(|| Box::new(TypeMetaInner::default()))
            .definitely_not_null = true;
    }

    pub fn is_unexpanded_alias(&self) -> bool {
        self.0.as_ref().is_some_and(|inner| inner.unexpanded_alias)
    }

    pub fn set_unexpanded_alias(&mut self, value: bool) {
        if value {
            self.0
                .get_or_insert_with(|| Box::new(TypeMetaInner::default()))
                .unexpanded_alias = true;
        } else if let Some(inner) = self.0.as_mut() {
            inner.unexpanded_alias = false;
            if inner.abbreviated.is_none()
                && inner.parameter_name.is_none()
                && !inner.enhanced
                && !inner.suspend
                && inner.outer.is_empty()
            {
                self.0 = None;
            }
        }
    }

    pub fn set_abbreviated(&mut self, abbrev: Option<TypeAbbrev>) {
        if let Some(abbrev) = abbrev {
            self.0
                .get_or_insert_with(|| Box::new(TypeMetaInner::default()))
                .abbreviated = Some(abbrev);
        } else if let Some(inner) = self.0.as_mut() {
            inner.abbreviated = None;
            if inner.parameter_name.is_none()
                && !inner.enhanced
                && !inner.suspend
                && inner.outer.is_empty()
            {
                self.0 = None;
            }
        }
    }

    pub fn set_parameter_name(&mut self, name: Option<String>) {
        if let Some(name) = name {
            self.0
                .get_or_insert_with(|| Box::new(TypeMetaInner::default()))
                .parameter_name = Some(name);
        } else if let Some(inner) = self.0.as_mut() {
            inner.parameter_name = None;
            if inner.abbreviated.is_none()
                && !inner.enhanced
                && !inner.suspend
                && inner.outer.is_empty()
            {
                self.0 = None;
            }
        }
    }

    /// The outer class's type arguments of an inner class type (empty when unknown).
    pub fn outer_args(&self) -> &[TypeArg] {
        self.0.as_ref().map_or(&[], |inner| inner.outer.as_slice())
    }

    pub fn set_outer_args(&mut self, args: Vec<TypeArg>) {
        if args.is_empty() {
            if let Some(inner) = self.0.as_mut() {
                inner.outer.clear();
            }
        } else {
            self.0
                .get_or_insert_with(|| Box::new(TypeMetaInner::default()))
                .outer = args;
        }
    }

    pub fn set_abbreviated_nullable(&mut self, nullable: bool) {
        if let Some(inner) = self.0.as_mut()
            && let Some(abbrev) = inner.abbreviated.as_mut()
        {
            abbrev.nullable = nullable;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    Class {
        id: ClassId,
        args: Vec<TypeArg>,
        nullable: bool,
        /// A function type with a receiver (`A.(B) -> C`, `@ExtensionFunctionType`).
        extension: bool,
        meta: TypeMeta,
    },
    Param {
        id: TypeParamId,
        nullable: bool,
        meta: TypeMeta,
    },
    /// A Java platform type: anything between the lower and the upper bound (`T!`).
    Flexible(Box<Type>, Box<Type>),
    /// A type that could not be determined; it is reported once and then accepted anywhere.
    Error,
}

pub fn kotlin(name: &str) -> ClassId {
    ClassId::new("kotlin", name)
}

pub fn collections(name: &str) -> ClassId {
    ClassId::new("kotlin.collections", name)
}

impl Type {
    /// The type with the outer class's type arguments recorded (`Bst<Int>.Cursor`), see `TypeMeta::outer_args`.
    pub fn with_outer_args(mut self, args: Vec<TypeArg>) -> Type {
        if let Type::Class { meta, .. } = &mut self {
            meta.set_outer_args(args);
        }
        self
    }

    pub fn outer_args(&self) -> &[TypeArg] {
        match self {
            Type::Class { meta, .. } => meta.outer_args(),
            _ => &[],
        }
    }

    pub fn class(id: ClassId, args: Vec<TypeArg>) -> Type {
        Type::Class {
            id,
            args,
            nullable: false,
            extension: false,
            meta: TypeMeta::default(),
        }
    }

    pub fn param(id: TypeParamId) -> Type {
        Type::Param {
            id,
            nullable: false,
            meta: TypeMeta::default(),
        }
    }

    pub fn simple(id: ClassId) -> Type {
        Type::class(id, Vec::new())
    }

    pub fn any() -> Type {
        Type::simple(kotlin("Any"))
    }

    pub fn nullable_any() -> Type {
        Type::any().with_nullable(true)
    }

    pub fn unit() -> Type {
        Type::simple(kotlin("Unit"))
    }

    pub fn nothing() -> Type {
        Type::simple(kotlin("Nothing"))
    }

    pub fn string() -> Type {
        Type::simple(kotlin("String"))
    }

    pub fn int() -> Type {
        Type::simple(kotlin("Int"))
    }

    pub fn boolean() -> Type {
        Type::simple(kotlin("Boolean"))
    }

    /// `kotlin.FunctionN<P1, ..., R>`, with the receiver first for an extension function type.
    pub fn function(receiver: Option<Type>, parameters: Vec<Type>, result: Type) -> Type {
        let extension = receiver.is_some();
        let mut args: Vec<TypeArg> = receiver
            .into_iter()
            .chain(parameters)
            .map(|ty| TypeArg::Type(Variance::Invariant, ty))
            .collect();
        let arity = args.len();
        args.push(TypeArg::Type(Variance::Invariant, result));
        Type::Class {
            id: kotlin(&format!("Function{arity}")),
            args,
            nullable: false,
            extension,
            meta: TypeMeta::default(),
        }
    }

    pub fn with_nullable(self, nullable: bool) -> Type {
        match self {
            Type::Class {
                id,
                args,
                extension,
                mut meta,
                ..
            } => {
                meta.set_abbreviated_nullable(nullable);
                Type::Class {
                    id,
                    args,
                    nullable,
                    extension,
                    meta,
                }
            }
            Type::Param { id, meta, .. } => Type::Param { id, nullable, meta },
            Type::Flexible(_, upper) if nullable => upper.with_nullable(true),
            Type::Flexible(lower, _) => lower.with_nullable(false),
            Type::Error => Type::Error,
        }
    }

    pub fn with_abbreviated(mut self, id: ClassId, args: Vec<TypeArg>, nullable: bool) -> Type {
        if let Type::Class { meta, .. } = &mut self {
            meta.set_abbreviated(Some(TypeAbbrev { id, args, nullable }));
        }
        self
    }

    pub fn with_parameter_name(mut self, name: String) -> Type {
        match &mut self {
            Type::Class { meta, .. } | Type::Param { meta, .. } => {
                meta.set_parameter_name(Some(name));
            }
            _ => {}
        }
        self
    }

    pub fn abbreviated(&self) -> Option<&TypeAbbrev> {
        match self {
            Type::Class { meta, .. } => meta.abbreviated(),
            Type::Flexible(lower, _) => lower.abbreviated(),
            _ => None,
        }
    }

    pub fn parameter_name(&self) -> Option<&str> {
        match self {
            Type::Class { meta, .. } | Type::Param { meta, .. } => meta.parameter_name(),
            Type::Flexible(lower, _) => lower.parameter_name(),
            _ => None,
        }
    }

    pub fn is_extension_function(&self) -> bool {
        match self {
            Type::Class { extension, .. } => *extension,
            Type::Flexible(lower, _) => lower.is_extension_function(),
            _ => false,
        }
    }

    /// Whether the type is a JDK member's enhanced result (`Optional.of`).
    pub fn is_enhanced(&self) -> bool {
        matches!(self, Type::Class { meta, .. } if meta.is_enhanced())
    }

    /// Whether the type or one of its arguments is a definitely-not-null type parameter.
    pub fn contains_definitely_not_null(&self) -> bool {
        match self {
            Type::Param { .. } => self.is_definitely_not_null(),
            Type::Class { args, .. } => args.iter().any(|arg| match arg {
                TypeArg::Type(_, inner) => inner.contains_definitely_not_null(),
                TypeArg::Star => false,
            }),
            Type::Flexible(lower, upper) => {
                lower.contains_definitely_not_null() || upper.contains_definitely_not_null()
            }
            Type::Error => false,
        }
    }

    /// Whether the type is a definitely-not-null type parameter (`T & Any`).
    pub fn is_definitely_not_null(&self) -> bool {
        matches!(self, Type::Param { meta, .. } if meta.is_definitely_not_null())
    }

    pub fn is_unexpanded_alias(&self) -> bool {
        match self {
            Type::Class { meta, .. } => meta.is_unexpanded_alias(),
            Type::Flexible(lower, _) => lower.is_unexpanded_alias(),
            _ => false,
        }
    }

    /// Whether the type admits `null` (a flexible type does not count as nullable).
    pub fn is_marked_nullable(&self) -> bool {
        match self {
            Type::Class { nullable, .. } | Type::Param { nullable, .. } => *nullable,
            Type::Flexible(..) | Type::Error => false,
        }
    }

    /// The class of the type, if it is a class type (the lower bound of a flexible type).
    pub fn class_id(&self) -> Option<&ClassId> {
        match self {
            Type::Class { id, .. } => Some(id),
            Type::Flexible(lower, _) => lower.class_id(),
            _ => None,
        }
    }

    pub fn args(&self) -> &[TypeArg] {
        match self {
            Type::Class { args, .. } => args,
            Type::Flexible(lower, _) => lower.args(),
            _ => &[],
        }
    }

    pub fn is_class(&self, id: &ClassId) -> bool {
        self.class_id() == Some(id)
    }
}

/// A Java class that Kotlin sees as another class: `(read-only Kotlin class, mutable Kotlin class)`.
/// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/builtins/jvm/JavaToKotlinClassMap.kt
pub fn java_to_kotlin(internal_name: &str) -> Option<(ClassId, Option<ClassId>)> {
    let top = |name: &str| Some((kotlin(name), None));
    let collection =
        |read_only: &str, mutable: &str| Some((collections(read_only), Some(collections(mutable))));
    match internal_name {
        "java/lang/Object" => top("Any"),
        "java/lang/String" => top("String"),
        "java/lang/CharSequence" => top("CharSequence"),
        "java/lang/Throwable" => top("Throwable"),
        "java/lang/Cloneable" => top("Cloneable"),
        "java/lang/Number" => top("Number"),
        "java/lang/Comparable" => top("Comparable"),
        "java/lang/Enum" => top("Enum"),
        "java/lang/annotation/Annotation" => Some((ClassId::new("kotlin", "Annotation"), None)),
        "java/lang/Iterable" => collection("Iterable", "MutableIterable"),
        "java/util/Iterator" => collection("Iterator", "MutableIterator"),
        "java/util/Collection" => collection("Collection", "MutableCollection"),
        "java/util/List" => collection("List", "MutableList"),
        "java/util/Set" => collection("Set", "MutableSet"),
        "java/util/ListIterator" => collection("ListIterator", "MutableListIterator"),
        "java/util/Map" => collection("Map", "MutableMap"),
        "java/util/Map$Entry" => collection("Map.Entry", "MutableMap.MutableEntry"),
        "java/lang/Boolean" => top("Boolean"),
        "java/lang/Character" => top("Char"),
        "java/lang/Byte" => top("Byte"),
        "java/lang/Short" => top("Short"),
        "java/lang/Integer" => top("Int"),
        "java/lang/Float" => top("Float"),
        "java/lang/Long" => top("Long"),
        "java/lang/Double" => top("Double"),
        "java/lang/Void" => top("Nothing"),
        _ => {
            let arity = internal_name.strip_prefix("kotlin/jvm/functions/Function")?;
            let arity: usize = arity.parse().ok()?;
            Some((kotlin(&format!("Function{arity}")), None))
        }
    }
}

/// The JVM class a Kotlin class is stored as, when it differs from its own name: `kotlin.Any` is
/// `java/lang/Object`. The inverse of `java_to_kotlin` for the read-only and mutable classes.
pub fn kotlin_to_java(id: &ClassId) -> Option<&'static str> {
    Some(match (id.package.as_str(), id.relative.as_str()) {
        ("kotlin", "Any") => "java/lang/Object",
        ("kotlin", "String") => "java/lang/String",
        ("kotlin", "CharSequence") => "java/lang/CharSequence",
        ("kotlin", "Throwable") => "java/lang/Throwable",
        ("kotlin", "Cloneable") => "java/lang/Cloneable",
        ("kotlin", "Number") => "java/lang/Number",
        ("kotlin", "Comparable") => "java/lang/Comparable",
        ("kotlin", "Enum") => "java/lang/Enum",
        ("kotlin", "Annotation") => "java/lang/annotation/Annotation",
        ("kotlin", "Nothing") => "java/lang/Void",
        ("kotlin.collections", "Iterable" | "MutableIterable") => "java/lang/Iterable",
        ("kotlin.collections", "Iterator" | "MutableIterator") => "java/util/Iterator",
        ("kotlin.collections", "Collection" | "MutableCollection") => "java/util/Collection",
        ("kotlin.collections", "List" | "MutableList") => "java/util/List",
        ("kotlin.collections", "Set" | "MutableSet") => "java/util/Set",
        ("kotlin.collections", "ListIterator" | "MutableListIterator") => "java/util/ListIterator",
        ("kotlin.collections", "Map" | "MutableMap") => "java/util/Map",
        ("kotlin.collections", "Map.Entry" | "MutableMap.MutableEntry") => "java/util/Map$Entry",
        // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/builtins/jvm/JavaToKotlinClassMap.kt:init
        ("kotlin.concurrent.atomics", "AtomicInt") => "java/util/concurrent/atomic/AtomicInteger",
        ("kotlin.concurrent.atomics", "AtomicLong") => "java/util/concurrent/atomic/AtomicLong",
        ("kotlin.concurrent.atomics", "AtomicBoolean") => {
            "java/util/concurrent/atomic/AtomicBoolean"
        }
        ("kotlin.concurrent.atomics", "AtomicReference") => {
            "java/util/concurrent/atomic/AtomicReference"
        }
        ("kotlin.concurrent.atomics", "AtomicIntArray") => {
            "java/util/concurrent/atomic/AtomicIntegerArray"
        }
        ("kotlin.concurrent.atomics", "AtomicLongArray") => {
            "java/util/concurrent/atomic/AtomicLongArray"
        }
        ("kotlin.concurrent.atomics", "AtomicArray") => {
            "java/util/concurrent/atomic/AtomicReferenceArray"
        }
        _ => return None,
    })
}
