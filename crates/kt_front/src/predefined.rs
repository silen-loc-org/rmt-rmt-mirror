//! The JDK members whose parameter and result nullability Kotlin sets by table, not by the Java
//! signature (`@NotNull`, `@Nullable` and the type arguments of the Java declaration).
//!
//! Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/typeEnhancement/predefinedEnhancementInfo.kt
//! (`PREDEFINED_FUNCTION_ENHANCEMENT_INFO_BY_SIGNATURE`, ported verbatim at tag v2.4.21, commit
//! 9180ce6a7a7d3627f88b424717583f28ddca052d). Each entry is keyed by the JVM class, name and
//! descriptor. Each `parameters` / `ret` slice lists one qualifier per position of the Java type,
//! in Kotlin's flattened order: the outer type first, then its type arguments in order
//! (`Optional<T>` has 2 positions, `BiFunction<T, U, R>` has 4). An empty slice changes nothing.
//! The `BOOLEAN`, `V` (void) and primitive results have no qualifier (`ret: None`).
//!
//! Two behaviours of the table are not in the file: `errorsSinceLanguageVersion` (the entries
//! with `since` are applied at the default language version, 2.4) and `mustUseReturnValue`
//! (checker only, kept as `must_use` for completeness).

use crate::types::{Type, TypeArg};

/// `NOT_PLATFORM` (`T`: not platform, nullability from the substitution), `NOT_NULLABLE`
/// (`T & Any`), `NULLABLE` (`T?`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Qualifier {
    NotPlatform,
    NotNullable,
    Nullable,
}

use Qualifier::{NotNullable as NN, NotPlatform as NP, Nullable as NULL};

#[derive(Debug, Clone, Copy)]
pub struct Enhancement {
    pub class: &'static str,
    pub name: &'static str,
    pub descriptor: &'static str,
    /// One slice per parameter; an empty slice leaves the parameter unchanged.
    pub parameters: &'static [&'static [Qualifier]],
    pub ret: Option<&'static [Qualifier]>,
    /// `errorsSinceLanguageVersion`, if any.
    pub since: Option<&'static str>,
    pub must_use: bool,
}

const fn e(
    class: &'static str,
    name: &'static str,
    descriptor: &'static str,
    parameters: &'static [&'static [Qualifier]],
    ret: Option<&'static [Qualifier]>,
) -> Enhancement {
    Enhancement {
        class,
        name,
        descriptor,
        parameters,
        ret,
        since: None,
        must_use: false,
    }
}

const fn since(entry: Enhancement, version: &'static str) -> Enhancement {
    Enhancement {
        since: Some(version),
        ..entry
    }
}

const fn must_use(entry: Enhancement) -> Enhancement {
    Enhancement {
        must_use: true,
        ..entry
    }
}

/// `PREDEFINED_FUNCTION_ENHANCEMENT_INFO_BY_SIGNATURE`, in the order of the file.
pub static ENHANCEMENTS: &[Enhancement] = &[
    // java.util.Iterator
    e(
        "java/util/Iterator",
        "forEachRemaining",
        "(Ljava/util/function/Consumer;)V",
        &[&[NP, NP]],
        None,
    ),
    // java.lang.Iterable
    must_use(e(
        "java/lang/Iterable",
        "spliterator",
        "()Ljava/util/Spliterator;",
        &[],
        Some(&[NP, NP]),
    )),
    // java.util.Collection
    e(
        "java/util/Collection",
        "removeIf",
        "(Ljava/util/function/Predicate;)Z",
        &[&[NP, NP]],
        None,
    ),
    must_use(e(
        "java/util/Collection",
        "stream",
        "()Ljava/util/stream/Stream;",
        &[],
        Some(&[NP, NP]),
    )),
    must_use(e(
        "java/util/Collection",
        "parallelStream",
        "()Ljava/util/stream/Stream;",
        &[],
        Some(&[NP, NP]),
    )),
    // java.util.List
    e(
        "java/util/List",
        "replaceAll",
        "(Ljava/util/function/UnaryOperator;)V",
        &[&[NP, NP]],
        None,
    ),
    since(
        e(
            "java/util/List",
            "addFirst",
            "(Ljava/lang/Object;)V",
            &[&[NP]],
            None,
        ),
        "2.1",
    ),
    since(
        e(
            "java/util/List",
            "addLast",
            "(Ljava/lang/Object;)V",
            &[&[NP]],
            None,
        ),
        "2.1",
    ),
    since(
        e(
            "java/util/List",
            "removeFirst",
            "()Ljava/lang/Object;",
            &[],
            Some(&[NP]),
        ),
        "2.1",
    ),
    since(
        e(
            "java/util/List",
            "removeLast",
            "()Ljava/lang/Object;",
            &[],
            Some(&[NP]),
        ),
        "2.1",
    ),
    // java.util.LinkedList
    since(
        e(
            "java/util/LinkedList",
            "addFirst",
            "(Ljava/lang/Object;)V",
            &[&[NP]],
            None,
        ),
        "2.1",
    ),
    since(
        e(
            "java/util/LinkedList",
            "addLast",
            "(Ljava/lang/Object;)V",
            &[&[NP]],
            None,
        ),
        "2.1",
    ),
    since(
        e(
            "java/util/LinkedList",
            "removeFirst",
            "()Ljava/lang/Object;",
            &[],
            Some(&[NP]),
        ),
        "2.1",
    ),
    since(
        e(
            "java/util/LinkedList",
            "removeLast",
            "()Ljava/lang/Object;",
            &[],
            Some(&[NP]),
        ),
        "2.1",
    ),
    // java.util.LinkedHashSet
    since(
        e(
            "java/util/LinkedHashSet",
            "addFirst",
            "(Ljava/lang/Object;)V",
            &[&[NP]],
            None,
        ),
        "2.2",
    ),
    since(
        e(
            "java/util/LinkedHashSet",
            "addLast",
            "(Ljava/lang/Object;)V",
            &[&[NP]],
            None,
        ),
        "2.2",
    ),
    since(
        e(
            "java/util/LinkedHashSet",
            "removeFirst",
            "()Ljava/lang/Object;",
            &[],
            Some(&[NP]),
        ),
        "2.2",
    ),
    since(
        e(
            "java/util/LinkedHashSet",
            "removeLast",
            "()Ljava/lang/Object;",
            &[],
            Some(&[NP]),
        ),
        "2.2",
    ),
    since(
        must_use(e(
            "java/util/LinkedHashSet",
            "getFirst",
            "()Ljava/lang/Object;",
            &[],
            Some(&[NP]),
        )),
        "2.2",
    ),
    since(
        must_use(e(
            "java/util/LinkedHashSet",
            "getLast",
            "()Ljava/lang/Object;",
            &[],
            Some(&[NP]),
        )),
        "2.2",
    ),
    // java.util.Map
    e(
        "java/util/Map",
        "forEach",
        "(Ljava/util/function/BiConsumer;)V",
        &[&[NP, NP, NP]],
        None,
    ),
    e(
        "java/util/Map",
        "putIfAbsent",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        &[&[NP], &[NP]],
        Some(&[NULL]),
    ),
    e(
        "java/util/Map",
        "replace",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        &[&[NP], &[NP]],
        Some(&[NULL]),
    ),
    e(
        "java/util/Map",
        "replace",
        "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Z",
        &[&[NP], &[NP], &[NP]],
        None,
    ),
    e(
        "java/util/Map",
        "replaceAll",
        "(Ljava/util/function/BiFunction;)V",
        &[&[NP, NP, NP, NP]],
        None,
    ),
    // while it is possible to return nullable value from lambda in computeIfAbsent,
    // the table deliberately makes it just NOT_PLATFORM V in order to have the return type V and not V?
    e(
        "java/util/Map",
        "compute",
        "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        &[&[NP], &[NP, NP, NULL, NULL]],
        Some(&[NULL]),
    ),
    e(
        "java/util/Map",
        "computeIfAbsent",
        "(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;",
        &[&[NP], &[NP, NP, NP]],
        Some(&[NP]),
    ),
    e(
        "java/util/Map",
        "computeIfPresent",
        "(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        &[&[NP], &[NP, NP, NN, NULL]],
        Some(&[NULL]),
    ),
    e(
        "java/util/Map",
        "merge",
        "(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
        &[&[NP], &[NN], &[NP, NN, NN, NULL]],
        Some(&[NULL]),
    ),
    // java.util.LinkedHashMap
    since(
        e(
            "java/util/LinkedHashMap",
            "putFirst",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            &[&[NP], &[NP]],
            Some(&[NULL]),
        ),
        "2.2",
    ),
    since(
        e(
            "java/util/LinkedHashMap",
            "putLast",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            &[&[NP], &[NP]],
            Some(&[NULL]),
        ),
        "2.2",
    ),
    // java.util.Optional
    must_use(e(
        "java/util/Optional",
        "empty",
        "()Ljava/util/Optional;",
        &[],
        Some(&[NP, NN]),
    )),
    must_use(e(
        "java/util/Optional",
        "of",
        "(Ljava/lang/Object;)Ljava/util/Optional;",
        &[&[NN]],
        Some(&[NP, NN]),
    )),
    must_use(e(
        "java/util/Optional",
        "ofNullable",
        "(Ljava/lang/Object;)Ljava/util/Optional;",
        &[&[NULL]],
        Some(&[NP, NN]),
    )),
    must_use(e(
        "java/util/Optional",
        "get",
        "()Ljava/lang/Object;",
        &[],
        Some(&[NN]),
    )),
    e(
        "java/util/Optional",
        "ifPresent",
        "(Ljava/util/function/Consumer;)V",
        &[&[NP, NN]],
        None,
    ),
    // java.lang.ref.Reference
    e(
        "java/lang/ref/Reference",
        "get",
        "()Ljava/lang/Object;",
        &[],
        Some(&[NULL]),
    ),
    // java.util.function
    e(
        "java/util/function/Predicate",
        "test",
        "(Ljava/lang/Object;)Z",
        &[&[NP]],
        None,
    ),
    e(
        "java/util/function/BiPredicate",
        "test",
        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
        &[&[NP], &[NP]],
        None,
    ),
    e(
        "java/util/function/Consumer",
        "accept",
        "(Ljava/lang/Object;)V",
        &[&[NP]],
        None,
    ),
    e(
        "java/util/function/BiConsumer",
        "accept",
        "(Ljava/lang/Object;Ljava/lang/Object;)V",
        &[&[NP], &[NP]],
        None,
    ),
    e(
        "java/util/function/Function",
        "apply",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        &[&[NP]],
        Some(&[NP]),
    ),
    e(
        "java/util/function/BiFunction",
        "apply",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        &[&[NP], &[NP]],
        Some(&[NP]),
    ),
    e(
        "java/util/function/Supplier",
        "get",
        "()Ljava/lang/Object;",
        &[],
        Some(&[NP]),
    ),
];

/// The table entry of a JDK member, by class, name and descriptor.
pub fn lookup(class: &str, name: &str, descriptor: &str) -> Option<&'static Enhancement> {
    ENHANCEMENTS
        .iter()
        .find(|entry| entry.class == class && entry.name == name && entry.descriptor == descriptor)
}

/// A JDK member's parameter, with its table qualifiers (if any) applied.
pub fn enhance_param(ty: Type, quals: Option<&[Qualifier]>) -> Type {
    match quals {
        Some(quals) => apply(&ty, quals).0,
        None => ty,
    }
}

/// A JDK member's result, with its table qualifiers (if any) applied. A type argument that got a
/// qualifier marks the result enhanced (`EnhancedNullability` in the metadata).
pub fn enhance_result(ty: Type, quals: Option<&[Qualifier]>) -> Type {
    let Some(quals) = quals else {
        return ty;
    };
    let (mut ty, changed) = apply(&ty, quals);
    if changed && let Type::Class { meta, .. } = &mut ty {
        meta.set_enhanced(true);
    }
    ty
}

/// Applies the qualifiers of `quals` to the positions of `ty`, in order. Returns the enhanced type
/// and whether a type argument position had a qualifier (kotlinc writes `EnhancedNullability` on
/// such a result). A non-platform qualifier takes the lower bound of a platform type; `Nullable`
/// takes the upper bound. A position past the end of `quals` keeps its type.
pub fn apply(ty: &Type, quals: &[Qualifier]) -> (Type, bool) {
    let mut index = 0;
    apply_at(ty, quals, &mut index)
}

fn apply_at(ty: &Type, quals: &[Qualifier], index: &mut usize) -> (Type, bool) {
    let Some(&qualifier) = quals.get(*index) else {
        return (ty.clone(), false);
    };
    *index += 1;
    let nullable = qualifier == Qualifier::Nullable;
    match ty {
        Type::Flexible(lower, upper) => {
            let base = if nullable { upper } else { lower };
            let (inner, changed) = apply_children(base, quals, index);
            (inner.with_nullable(nullable), changed)
        }
        Type::Class { .. } => {
            let (inner, changed) = apply_children(ty, quals, index);
            (inner.with_nullable(nullable), changed)
        }
        Type::Param { .. } => (ty.clone().with_nullable(nullable), false),
        Type::Error => (ty.clone(), false),
    }
}

/// The type arguments of a class type, each walked as the next positions.
fn apply_children(ty: &Type, quals: &[Qualifier], index: &mut usize) -> (Type, bool) {
    let Type::Class {
        id,
        args,
        nullable,
        extension,
        meta,
    } = ty
    else {
        return (ty.clone(), false);
    };
    let mut changed = false;
    let args = args
        .iter()
        .map(|arg| match arg {
            TypeArg::Star => {
                *index += 1;
                TypeArg::Star
            }
            TypeArg::Type(variance, inner) => {
                changed |= *index < quals.len();
                let (inner, _) = apply_at(inner, quals, index);
                TypeArg::Type(*variance, inner)
            }
        })
        .collect();
    (
        Type::Class {
            id: id.clone(),
            args,
            nullable: *nullable,
            extension: *extension,
            meta: meta.clone(),
        },
        changed,
    )
}
