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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    Class {
        id: ClassId,
        args: Vec<TypeArg>,
        nullable: bool,
        /// A function type with a receiver (`A.(B) -> C`, `@ExtensionFunctionType`).
        extension: bool,
    },
    Param {
        id: TypeParamId,
        nullable: bool,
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
    pub fn class(id: ClassId, args: Vec<TypeArg>) -> Type {
        Type::Class {
            id,
            args,
            nullable: false,
            extension: false,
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
        }
    }

    pub fn with_nullable(self, nullable: bool) -> Type {
        match self {
            Type::Class {
                id,
                args,
                extension,
                ..
            } => Type::Class {
                id,
                args,
                nullable,
                extension,
            },
            Type::Param { id, .. } => Type::Param { id, nullable },
            Type::Flexible(_, upper) if nullable => upper.with_nullable(true),
            Type::Flexible(lower, _) => lower.with_nullable(false),
            Type::Error => Type::Error,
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
        _ => return None,
    })
}
