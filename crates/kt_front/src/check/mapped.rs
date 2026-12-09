//! Which members of a Java class that Kotlin maps to a built-in class (`java.lang.String` to
//! `kotlin.String`) a Kotlin call can see.
//!
//! Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/scopes/jvm/JvmMappedScope.kt
//! (`processFunctionsByName`, `getJdkMethodStatus`, `isMutabilityViolation`) and
//! core/compiler.common.jvm/src/org/jetbrains/kotlin/builtins/jvm/JvmBuiltInsSignatures.kt. Only
//! `VISIBLE` members can be called; `HIDDEN` and unknown ones are hidden in the mapped class itself.

/// `JvmBuiltInsSignatures.VISIBLE_METHOD_SIGNATURES`.
const VISIBLE: &[&str] = &[
    "java/lang/CharSequence.codePoints()Ljava/util/stream/IntStream;",
    "java/lang/CharSequence.chars()Ljava/util/stream/IntStream;",
    "java/util/Iterator.forEachRemaining(Ljava/util/function/Consumer;)V",
    "java/lang/Iterable.forEach(Ljava/util/function/Consumer;)V",
    "java/lang/Iterable.spliterator()Ljava/util/Spliterator;",
    "java/lang/Throwable.setStackTrace([Ljava/lang/StackTraceElement;)V",
    "java/lang/Throwable.fillInStackTrace()Ljava/lang/Throwable;",
    "java/lang/Throwable.getLocalizedMessage()Ljava/lang/String;",
    "java/lang/Throwable.printStackTrace()V",
    "java/lang/Throwable.printStackTrace(Ljava/io/PrintStream;)V",
    "java/lang/Throwable.printStackTrace(Ljava/io/PrintWriter;)V",
    "java/lang/Throwable.getStackTrace()[Ljava/lang/StackTraceElement;",
    "java/lang/Throwable.initCause(Ljava/lang/Throwable;)Ljava/lang/Throwable;",
    "java/lang/Throwable.getSuppressed()[Ljava/lang/Throwable;",
    "java/lang/Throwable.addSuppressed(Ljava/lang/Throwable;)V",
    "java/util/Collection.spliterator()Ljava/util/Spliterator;",
    "java/util/Collection.parallelStream()Ljava/util/stream/Stream;",
    "java/util/Collection.stream()Ljava/util/stream/Stream;",
    "java/util/Collection.removeIf(Ljava/util/function/Predicate;)Z",
    "java/util/List.replaceAll(Ljava/util/function/UnaryOperator;)V",
    "java/util/List.addFirst(Ljava/lang/Object;)V",
    "java/util/List.addLast(Ljava/lang/Object;)V",
    "java/util/List.removeFirst()Ljava/lang/Object;",
    "java/util/List.removeLast()Ljava/lang/Object;",
    "java/util/Map.getOrDefault(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
    "java/util/Map.forEach(Ljava/util/function/BiConsumer;)V",
    "java/util/Map.replaceAll(Ljava/util/function/BiFunction;)V",
    "java/util/Map.merge(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
    "java/util/Map.computeIfPresent(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
    "java/util/Map.putIfAbsent(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
    "java/util/Map.replace(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Z",
    "java/util/Map.replace(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
    "java/util/Map.computeIfAbsent(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;",
    "java/util/Map.compute(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
];

/// `JvmBuiltInsSignatures.MUTABLE_METHOD_SIGNATURES`: visible only on the mutable Kotlin class.
const MUTABLE: &[&str] = &[
    "java/util/Collection.removeIf(Ljava/util/function/Predicate;)Z",
    "java/util/List.replaceAll(Ljava/util/function/UnaryOperator;)V",
    "java/util/List.sort(Ljava/util/Comparator;)V",
    "java/util/List.addFirst(Ljava/lang/Object;)V",
    "java/util/List.addLast(Ljava/lang/Object;)V",
    "java/util/List.removeFirst()Ljava/lang/Object;",
    "java/util/List.removeLast()Ljava/lang/Object;",
    "java/util/Map.computeIfAbsent(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;",
    "java/util/Map.computeIfPresent(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
    "java/util/Map.compute(Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
    "java/util/Map.merge(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;",
    "java/util/Map.putIfAbsent(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
    "java/util/Map.remove(Ljava/lang/Object;Ljava/lang/Object;)Z",
    "java/util/Map.replaceAll(Ljava/util/function/BiFunction;)V",
    "java/util/Map.replace(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
    "java/util/Map.replace(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Z",
];

/// A mapped Java class and the mapped Java classes above it (`allJavaMappedSuperClassIds`).
fn mapped_supers(class: &str) -> &'static [&'static str] {
    match class {
        "java/util/List" => &[
            "java/util/List",
            "java/util/Collection",
            "java/lang/Iterable",
        ],
        "java/util/Set" => &[
            "java/util/Set",
            "java/util/Collection",
            "java/lang/Iterable",
        ],
        "java/util/Collection" => &["java/util/Collection", "java/lang/Iterable"],
        "java/util/ListIterator" => &["java/util/ListIterator", "java/util/Iterator"],
        "java/lang/String" => &["java/lang/String", "java/lang/CharSequence"],
        "java/lang/Iterable" => &["java/lang/Iterable"],
        "java/util/Iterator" => &["java/util/Iterator"],
        "java/util/Map" => &["java/util/Map"],
        "java/lang/CharSequence" => &["java/lang/CharSequence"],
        "java/lang/Throwable" => &["java/lang/Throwable"],
        _ => &[],
    }
}

/// Whether a member `name` + `descriptor` declared in the mapped Java class `class` can be called
/// on the Kotlin class it maps to; `mutable` is whether that Kotlin class is a mutable collection.
/// Whether `name` + `descriptor` of the mapped Java class `class` is in `MUTABLE_METHOD_SIGNATURES`,
/// visible or not on the read-only Kotlin class (`List.sort` is not in `VISIBLE_METHOD_SIGNATURES`).
pub fn is_mutable_only(class: &str, name: &str, descriptor: &str) -> bool {
    MUTABLE.contains(&format!("{class}.{name}{descriptor}").as_str())
}

/// Whether `name` + `descriptor` of the Java class or interface `class` is listed in either table
/// (visible or mutable-only): a JDK member of a mapped collection that takes a function is one.
pub fn is_listed(class: &str, name: &str, descriptor: &str) -> bool {
    let own = format!("{class}.{name}{descriptor}");
    VISIBLE.contains(&own.as_str()) || MUTABLE.contains(&own.as_str())
}

pub fn is_visible(class: &str, name: &str, descriptor: &str, mutable: bool) -> bool {
    let own = format!("{class}.{name}{descriptor}");
    // A mutable-only member is hidden from the read-only class; a visible one is shown on both (`Collection.stream`
    // on a `List`, which a mutable hierarchy would otherwise hide). Derived from kotlinc output (`stream15u35n`).
    if MUTABLE.contains(&own.as_str()) && !mutable {
        return false;
    }
    mapped_supers(class)
        .iter()
        .any(|sup| VISIBLE.contains(&format!("{sup}.{name}{descriptor}").as_str()))
}
