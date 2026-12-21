//! Resolution tests against the real standard library and JDK. They find both the way `rmt` does
//! (`RMT_STDLIB` or the `kotlinc` on `PATH`; `JAVA_HOME` or the `java` on `PATH`) and are skipped
//! when either is missing.

use std::path::PathBuf;

use crate::Classifier;
use crate::{ClassId, Classpath, Resolver, SourceFile, SourceModule};

fn tool_home(variable: &str, tool: &str) -> Option<PathBuf> {
    if let Some(value) = std::env::var_os(variable) {
        return Some(PathBuf::from(value));
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(tool))
        .filter(|candidate| candidate.is_file())
        .filter_map(|candidate| std::fs::canonicalize(candidate).ok())
        .find_map(|binary| Some(binary.parent()?.parent()?.to_path_buf()))
}

fn classpath() -> Option<Classpath> {
    let stdlib = match std::env::var_os("RMT_STDLIB") {
        Some(path) => PathBuf::from(path),
        None => tool_home("KOTLIN_HOME", "kotlinc")?.join("lib/kotlin-stdlib.jar"),
    };
    let jdk = tool_home("JAVA_HOME", "java")?;
    if !stdlib.is_file() || !jdk.join("lib/modules").is_file() {
        return None;
    }
    Some(Classpath::open(Some(&stdlib), &[], Some(&jdk)).expect("classpath opens"))
}

fn files(sources: &[&str]) -> Vec<SourceFile> {
    sources
        .iter()
        .enumerate()
        .map(|(index, text)| SourceFile {
            path: format!("{index}.kt"),
            lines: text.matches('\n').count() as u32 + 1,
            file: kt_parse::parse(text).expect("parses"),
        })
        .collect()
}

fn class(package: &str, name: &str) -> Option<Classifier> {
    Some(Classifier::Class(ClassId::new(package, name)))
}

#[test]
fn default_imports_follow_fir_priority() {
    let Some(classpath) = classpath() else {
        eprintln!("skipped: no standard library or JDK found");
        return;
    };
    let sources = files(&[
        "package p\nimport java.util.*\nclass Local",
        "package q\nclass Duration",
    ]);
    let module = SourceModule::new(&sources);
    let resolver = Resolver::new(&module, &classpath);
    let at = |file, name: &[&str]| resolver.classifier_at_top_level(file, name).expect("reads");
    // Built-in classifiers are imported by name, above explicit star imports.
    assert_eq!(at(0, &["List"]), class("kotlin.collections", "List"));
    assert_eq!(at(0, &["String"]), class("kotlin", "String"));
    // The star import still provides what the defaults do not.
    assert_eq!(at(0, &["UUID"]), class("java.util", "UUID"));
    // `java.lang.*` is the lowest-priority default.
    assert_eq!(at(0, &["Thread"]), class("java.lang", "Thread"));
    assert_eq!(at(0, &["Local"]), class("p", "Local"));
    // A class of the file's package wins over a default import of the same name.
    assert_eq!(at(1, &["Duration"]), class("q", "Duration"));
    assert_eq!(
        at(0, &["Map", "Entry"]),
        class("kotlin.collections", "Map.Entry")
    );
    assert_eq!(
        at(0, &["java", "util", "concurrent", "TimeUnit"]),
        class("java.util.concurrent", "TimeUnit")
    );
    assert_eq!(
        at(0, &["Exception"]),
        Some(Classifier::TypeAlias(
            "kotlin".to_owned(),
            "Exception".to_owned()
        ))
    );
    assert_eq!(at(0, &["Nope"]), None);
}

#[test]
fn unknown_imports_and_types_are_reported() {
    let Some(classpath) = classpath() else {
        eprintln!("skipped: no standard library or JDK found");
        return;
    };
    let sources = files(&[
        "package p\nimport java.util.Nope\nimport kotlin.collections.notAFunction\n\
         import kotlin.time.toJavaDuration\n\
         class Outer {\n  class Inner\n  fun f(a: Inner, b: Missing, c: Outer.Inner, d: Outer.Nope) {}\n}",
    ]);
    let module = SourceModule::new(&sources);
    let unresolved = Resolver::new(&module, &classpath)
        .unresolved()
        .expect("resolves");
    let names: Vec<&str> = unresolved.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "import java.util.Nope",
            "import kotlin.collections.notAFunction",
            "Missing",
            "Outer.Nope"
        ]
    );
}

fn stdlib_jar() -> Option<kt_jar::Jar> {
    let stdlib = match std::env::var_os("RMT_STDLIB") {
        Some(path) => PathBuf::from(path),
        None => tool_home("KOTLIN_HOME", "kotlinc")?.join("lib/kotlin-stdlib.jar"),
    };
    stdlib
        .is_file()
        .then(|| kt_jar::Jar::open(&stdlib).expect("stdlib opens"))
}

#[test]
fn metadata_reader_reads_builtins_classes_and_facades() {
    use kt_metadata::model::*;
    let Some(jar) = stdlib_jar() else {
        eprintln!("skipped: no standard library found");
        return;
    };
    let builtins = jar
        .read("kotlin/collections/collections.kotlin_builtins")
        .expect("reads")
        .expect("present");
    let (classes, _) = read_builtins_fragment(&builtins).expect("decodes");
    let list = classes
        .iter()
        .find(|class| class.name == "kotlin/collections/List")
        .expect("List is a builtin");
    assert_eq!(list.kind(), MClassKind::Interface);
    assert_eq!(list.type_parameters.len(), 1);
    assert_eq!(list.type_parameters[0].name, "E");
    assert_eq!(list.type_parameters[0].variance, MVariance::Out);
    let get = list
        .functions
        .iter()
        .find(|function| function.name == "get")
        .expect("List.get");
    assert_eq!(
        get.return_type.classifier,
        MClassifier::TypeParameter(list.type_parameters[0].id)
    );
    assert!(function_flags::is_operator(get.flags));
    assert!(
        list.supertypes
            .iter()
            .any(|ty| ty.classifier
                == MClassifier::Class("kotlin/collections/Collection".to_owned()))
    );

    let regex = jar
        .read("kotlin/text/Regex.class")
        .expect("reads")
        .expect("present");
    let metadata = kt_classfile::read_kotlin_metadata(&regex)
        .expect("reads")
        .expect("has metadata");
    let class = read_class_metadata(&metadata.data1, &metadata.data2).expect("decodes");
    assert_eq!(class.name, "kotlin/text/Regex");
    let find = class
        .functions
        .iter()
        .find(|function| function.name == "find")
        .expect("Regex.find");
    assert!(find.return_type.nullable);
    assert_eq!(
        find.return_type.classifier,
        MClassifier::Class("kotlin/text/MatchResult".to_owned())
    );
    assert!(
        class
            .constructors
            .iter()
            .any(|c| c.value_parameters.len() == 1)
    );

    let part = jar
        .read("kotlin/collections/CollectionsKt__CollectionsKt.class")
        .expect("reads")
        .expect("present");
    let metadata = kt_classfile::read_kotlin_metadata(&part)
        .expect("reads")
        .expect("has metadata");
    let package = read_package_metadata(&metadata.data1, &metadata.data2).expect("decodes");
    let list_of: Vec<&MFunction> = package
        .functions
        .iter()
        .filter(|function| function.name == "listOf")
        .collect();
    assert!(list_of.len() >= 2, "listOf overloads: {}", list_of.len());
    assert!(list_of.iter().any(|function| {
        function
            .value_parameters
            .first()
            .is_some_and(|p| p.vararg_element.is_some())
    }));
}

#[test]
fn every_stdlib_class_and_the_jdk_classes_http4k_uses_load() {
    let Some(classpath) = classpath() else {
        eprintln!("skipped: no standard library or JDK found");
        return;
    };
    let Some(jar) = stdlib_jar() else {
        return;
    };
    let sources = files(&[]);
    let module = SourceModule::new(&sources);
    let session = crate::Session::new(&module, &classpath);
    let mut names: Vec<String> = jar
        .names()
        .filter_map(|name| name.strip_suffix(".class"))
        .filter(|name| !name.ends_with("module-info") && !name.starts_with("META-INF"))
        .map(str::to_owned)
        .collect();
    let stdlib_count = names.len();
    // The JDK classes that kotlinc's output for http4k core refers to (from `javap`).
    names.extend(
        include_str!("jdk_classes_used_by_http4k_core.txt")
            .lines()
            .map(str::to_owned),
    );
    let mut failures = Vec::new();
    for name in &names {
        let id = crate::session::class_id_of_internal_name(name);
        match session.class(&id) {
            Ok(Some(_)) => {}
            Ok(None) => failures.push(format!("{name}: not found")),
            Err(error) => failures.push(format!("{name}: {error}")),
        }
    }
    assert!(stdlib_count > 900, "{stdlib_count} stdlib classes");
    assert!(
        failures.is_empty(),
        "{} of {}: {failures:#?}",
        failures.len(),
        names.len()
    );
}

/// The `.kt` files under a directory, recursively and sorted, leaving out kotlinc's `expected`.
fn kotlin_sources(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("readable directory")
        .map(|entry| entry.expect("readable entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() && !path.ends_with("expected") {
            kotlin_sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "kt") {
            out.push(path);
        }
    }
}

/// The standard library, the JDK and extra jars, if the first two are found.
fn classpath_with(jars: &[PathBuf]) -> Option<Classpath> {
    let stdlib = match std::env::var_os("RMT_STDLIB") {
        Some(path) => PathBuf::from(path),
        None => tool_home("KOTLIN_HOME", "kotlinc")?.join("lib/kotlin-stdlib.jar"),
    };
    let jdk = tool_home("JAVA_HOME", "java")?;
    if !stdlib.is_file() || !jdk.join("lib/modules").is_file() {
        return None;
    }
    Some(Classpath::open(Some(&stdlib), jars, Some(&jdk)).expect("classpath opens"))
}

#[test]
fn property_reference_must_fit_the_expected_return_type() {
    let Some(classpath) = classpath() else {
        eprintln!("skipped: no standard library or JDK found");
        return;
    };
    // kotlinc 2.4.21 on `twice("q", { it + it }, String::length)` with `finish: (T) -> String`:
    // `main.kt:5:45: error: inapplicable candidate(s): val length: Int`.
    let rejected = files(&[
        "fun <T> twice(start: T, step: (T) -> T, finish: (T) -> String): String {\n\
         return finish(step(step(start)))\n}\n\
         fun main() {\n    println(twice(\"q\", { it + it }, String::length))\n}\n",
    ]);
    let module = SourceModule::new(&rejected);
    let session = crate::Session::new(&module, &classpath);
    let result = crate::check::check_module(&session).expect("checks");
    let messages: Vec<&str> = result
        .errors
        .iter()
        .flatten()
        .map(|e| e.message.as_str())
        .collect();
    assert_eq!(
        messages,
        ["inapplicable candidate(s): val length: kotlin.Int"]
    );
    // The same reference fits `(T) -> Int`, and a type variable return type is left to inference.
    let accepted = files(&[
        "fun <T> twice(start: T, step: (T) -> T, finish: (T) -> Int): Int {\n\
         return finish(step(step(start)))\n}\n\
         fun <T, R> pipeline(start: T, finish: (T) -> R): R = finish(start)\n\
         fun main() {\n    println(twice(\"q\", { it + it }, String::length))\n\
         println(pipeline(\"abc\", String::length))\n}\n",
    ]);
    let module = SourceModule::new(&accepted);
    let session = crate::Session::new(&module, &classpath);
    let result = crate::check::check_module(&session).expect("checks");
    assert!(
        result.errors.iter().all(|e| e.is_empty()),
        "{:#?}",
        result.errors
    );
}

#[test]
fn lambda_result_must_fit_the_expected_return_type() {
    let Some(classpath) = classpath() else {
        eprintln!("skipped: no standard library or JDK found");
        return;
    };
    // kotlinc 2.4.21 on each probe (`main.kt:LINE: error: return type mismatch: expected 'Int', actual 'String'.`):
    // a lambda checked against `(String) -> Int` (probe `rej1`), and one inside `listOf` for `List<(String) -> Int>`
    // (probe `rej2`). Both report the body's line.
    let rejected = [
        "fun main() {\n    val f: (String) -> Int = { it + 1 }\n    println(f(\"a\"))\n}\n",
        "fun g(fs: List<(String) -> Int>) {}\nfun main() {\n    g(listOf({ it + 1 }))\n}\n",
    ];
    for source in rejected {
        let rejected = files(&[source]);
        let module = SourceModule::new(&rejected);
        let session = crate::Session::new(&module, &classpath);
        let result = crate::check::check_module(&session).expect("checks");
        let messages: Vec<&str> = result
            .errors
            .iter()
            .flatten()
            .map(|e| e.message.as_str())
            .collect();
        assert_eq!(
            messages,
            ["return type mismatch: expected 'Int', actual 'String'"],
            "{source}"
        );
    }
}

#[test]
fn interface_companion_jvm_field_must_be_public_final_val() {
    let Some(classpath) = classpath() else {
        eprintln!("skipped: no standard library or JDK found");
        return;
    };
    // kotlinc 2.4.21 on the probes of row 15r44a5g1a (`main.kt:3:9: error: ...` on the `@JvmField` line):
    // a `@JvmField var` (probe `b`), a `@JvmField val` beside a plain `val` (probe `c`), and a `private`
    // `@JvmField val` (probe `d`: `jvmField has no effect on a private property`).
    let cases = [
        (
            "interface I {\n    companion object {\n        @JvmField\n        var x = 1\n    }\n}\n\
             fun main() {\n    println(I.x)\n}\n",
            vec![(
                3,
                "jvmField could be applied only if all interface companion properties are 'public final val' with '@JvmField' annotation",
            )],
        ),
        (
            "interface I {\n    companion object {\n        @JvmField\n        val x = 1\n        val y = 2\n    }\n}\n\
             fun main() {\n    println(I.x)\n}\n",
            vec![(
                3,
                "jvmField could be applied only if all interface companion properties are 'public final val' with '@JvmField' annotation",
            )],
        ),
        (
            "interface I {\n    companion object {\n        @JvmField\n        private val x = 1\n    }\n}\n\
             fun main() {\n    println(1)\n}\n",
            vec![(3, "jvmField has no effect on a private property")],
        ),
    ];
    for (source, expected) in cases {
        let rejected = files(&[source]);
        let module = SourceModule::new(&rejected);
        let session = crate::Session::new(&module, &classpath);
        let result = crate::check::check_module(&session).expect("checks");
        let errors: Vec<(u32, &str)> = result
            .errors
            .iter()
            .flatten()
            .map(|e| (e.line, e.message.as_str()))
            .collect();
        assert_eq!(errors, expected, "{source}");
    }
    // kotlinc accepts `@JvmField val`s only (probe `a`), and a plain `var` with no `@JvmField` (the fixture
    // `ifacerecv15r44a5g1`), and a companion's `fun` beside them (probe `h`).
    let accepted = files(&[
        "interface I {\n    companion object {\n        @JvmField\n        val x = 1\n        @JvmField\n        val y = 2\n        fun f() = 2\n    }\n}\n\
         interface J {\n    companion object {\n        var n = 0\n    }\n}\n\
         fun main() {\n    println(I.x + I.y + I.f() + J.n)\n}\n",
    ]);
    let module = SourceModule::new(&accepted);
    let session = crate::Session::new(&module, &classpath);
    let result = crate::check::check_module(&session).expect("checks");
    assert!(
        result.errors.iter().all(|e| e.is_empty()),
        "{:#?}",
        result.errors
    );
}

#[test]
fn jvm_field_problems_follow_upstream_when() {
    let Some(classpath) = classpath() else {
        eprintln!("skipped: no standard library or JDK found");
        return;
    };
    // kotlinc 2.4.21 on each probe (`main.kt:LINE: error: MESSAGE`, the first letter lowercased and the period
    // dropped): the line is the `@JvmField` annotation's. Each case is a source and its expected (line, message)s.
    let cases: Vec<(&str, Vec<(u32, &str)>)> = vec![
        // NOT_FINAL: an `open` property (probe `r`), an `override` in an open class (probe `u`), an anonymous
        // object's `override` (probe `w2`).
        (
            "open class C {\n    @JvmField open val x: Int = 1\n}\nfun main() {\n    println(1)\n}\n",
            vec![(2, "jvmField can only be applied to final property")],
        ),
        (
            "open class B {\n    open val x: Int = 1\n}\nopen class C : B() {\n    @JvmField override val x: Int = 2\n}\nfun main() {\n    println(1)\n}\n",
            vec![(5, "jvmField can only be applied to final property")],
        ),
        (
            "open class B {\n    open val x: Int = 1\n}\nfun main() {\n    val o = object : B() {\n        @JvmField override val x: Int = 2\n    }\n    println(o.x)\n}\n",
            vec![(6, "jvmField can only be applied to final property")],
        ),
        // OVERRIDES: an `override` in a final class (probes `b`, `w5`).
        (
            "open class B {\n    open val x: Int = 1\n}\nclass C : B() {\n    @JvmField override val x: Int = 2\n}\nfun main() {\n    println(1)\n}\n",
            vec![(
                5,
                "jvmField cannot be applied to a property that overrides some other property",
            )],
        ),
        // PRIVATE: a class member (probe `d`), a top-level one (probe `e`), a primary constructor one (probe `v4`).
        (
            "class C {\n    @JvmField private val x: Int = 1\n    fun get() = x\n}\nfun main() {\n    println(C().get())\n}\n",
            vec![(2, "jvmField has no effect on a private property")],
        ),
        (
            "@JvmField private val x: Int = 1\nfun main() {\n    println(x)\n}\n",
            vec![(1, "jvmField has no effect on a private property")],
        ),
        (
            "class C(@JvmField private val x: Int) {\n    fun get() = x\n}\nfun main() {\n    println(C(1).get())\n}\n",
            vec![(1, "jvmField has no effect on a private property")],
        ),
        // CUSTOM_ACCESSOR: a setter (probe `f`), a getter (probes `g`, `w4`), a `private set` (probe `v1`).
        (
            "class C {\n    @JvmField var x: Int = 1\n        set(v) { field = v + 1 }\n}\nfun main() {\n    println(C().x)\n}\n",
            vec![(
                2,
                "jvmField cannot be applied to a property with a custom accessor",
            )],
        ),
        (
            "class C {\n    @JvmField var x: Int = 1\n        private set\n}\nfun main() {\n    println(C().x)\n}\n",
            vec![(
                2,
                "jvmField cannot be applied to a property with a custom accessor",
            )],
        ),
        // LATEINIT (probe `i`), CONST in an object (probe `j`) and at the top level (probe `k`).
        (
            "class C {\n    @JvmField lateinit var s: String\n}\nfun main() {\n    println(C().s)\n}\n",
            vec![(2, "jvmField cannot be applied to lateinit property")],
        ),
        (
            "object O {\n    @JvmField const val X = 1\n}\nfun main() {\n    println(O.X)\n}\n",
            vec![(2, "jvmField cannot be applied to const property")],
        ),
        (
            "@JvmField const val X = 1\nfun main() {\n    println(X)\n}\n",
            vec![(1, "jvmField cannot be applied to const property")],
        ),
        // CONST (probe `l`) and LATEINIT (probe `t`) come before the interface companion branch.
        (
            "interface I {\n    companion object {\n        @JvmField const val X = 1\n    }\n}\nfun main() {\n    println(I.X)\n}\n",
            vec![(3, "jvmField cannot be applied to const property")],
        ),
        (
            "interface I {\n    companion object {\n        @JvmField lateinit var s: String\n    }\n}\nfun main() {\n    println(1)\n}\n",
            vec![(3, "jvmField cannot be applied to lateinit property")],
        ),
        // DELEGATE (probe `m`).
        (
            "class C {\n    @JvmField val x: Int by lazy { 1 }\n}\nfun main() {\n    println(C().x)\n}\n",
            vec![(2, "jvmField cannot be applied to delegated property")],
        ),
        // TOP_LEVEL_PROPERTY_OF_MULTIFILE_FACADE (probe `n`).
        (
            "@file:JvmMultifileClass\n@file:JvmName(\"F\")\n@JvmField val x: Int = 1\nfun main() {\n    println(x)\n}\n",
            vec![(
                3,
                "jvmField cannot be applied to top level property of a file annotated with JvmMultifileClass",
            )],
        ),
        // RETURN_TYPE_IS_VALUE_CLASS: a value class (probe `o`), a nullable one (probe `v2`), one over a String (probe `w1`).
        (
            "@JvmInline value class V(val v: Int)\nclass C {\n    @JvmField val x: V = V(1)\n}\nfun main() {\n    println(C().x)\n}\n",
            vec![(
                3,
                "jvmField cannot be applied to a property of a value class type",
            )],
        ),
        (
            "@JvmInline value class V(val v: Int)\nclass C {\n    @JvmField val x: V? = V(1)\n}\nfun main() {\n    println(C().x)\n}\n",
            vec![(
                3,
                "jvmField cannot be applied to a property of a value class type",
            )],
        ),
        (
            "@JvmInline value class S(val s: String)\nclass C {\n    @JvmField val x: S = S(\"a\")\n}\nfun main() {\n    println(C().x)\n}\n",
            vec![(
                3,
                "jvmField cannot be applied to a property of a value class type",
            )],
        ),
        // Accepted (kotlinc: no error): a final property of a final class (probe `a`'s final property), a
        // primary constructor `val` of an open class (probe `v3`), and a top-level property (probe `v5`).
        (
            "open class C(@JvmField val x: Int) {\n    @JvmField val y: Int = 2\n}\n@JvmField val top: Int = 1\nfun main() {\n    println(C(1).x + top)\n}\n",
            vec![],
        ),
    ];
    for (source, expected) in cases {
        let sources = files(&[source]);
        let module = SourceModule::new(&sources);
        let session = crate::Session::new(&module, &classpath);
        let result = crate::check::check_module(&session).expect("checks");
        let errors: Vec<(u32, &str)> = result
            .errors
            .iter()
            .flatten()
            .map(|e| (e.line, e.message.as_str()))
            .collect();
        assert_eq!(errors, expected, "{source}");
    }
}

#[test]
fn function_reference_must_fit_the_expected_return_type() {
    let Some(classpath) = classpath() else {
        eprintln!("skipped: no standard library or JDK found");
        return;
    };
    // kotlinc 2.4.21 on `twice("q", { it + it }, ::len)` with `finish: (T) -> String` and
    // `fun len(s: String): Int`: `main.kt:6:39: error: inapplicable candidate(s): fun len(s: String): Int`.
    let rejected = files(&[
        "fun <T> twice(start: T, step: (T) -> T, finish: (T) -> String): String {\n\
         return finish(step(step(start)))\n}\n\
         fun len(s: String): Int = s.length\n\
         fun main() {\n    println(twice(\"q\", { it + it }, ::len))\n}\n",
    ]);
    let module = SourceModule::new(&rejected);
    let session = crate::Session::new(&module, &classpath);
    let result = crate::check::check_module(&session).expect("checks");
    let messages: Vec<&str> = result
        .errors
        .iter()
        .flatten()
        .map(|e| e.message.as_str())
        .collect();
    assert_eq!(
        messages,
        ["inapplicable candidate(s): fun len(s: kotlin.String): kotlin.Int"]
    );
    // The same reference fits `(T) -> Int`, and a function whose return is a subtype fits too.
    let accepted = files(&[
        "fun <T> twice(start: T, step: (T) -> T, finish: (T) -> Int): Int {\n\
         return finish(step(step(start)))\n}\n\
         fun len(s: String): Int = s.length\n\
         fun main() {\n    println(twice(\"q\", { it + it }, ::len))\n}\n",
    ]);
    let module = SourceModule::new(&accepted);
    let session = crate::Session::new(&module, &classpath);
    let result = crate::check::check_module(&session).expect("checks");
    assert!(
        result.errors.iter().all(|e| e.is_empty()),
        "{:#?}",
        result.errors
    );
}

#[test]
fn extension_reference_must_fit_the_expected_return_type() {
    let Some(classpath) = classpath() else {
        eprintln!("skipped: no standard library or JDK found");
        return;
    };
    // kotlinc 2.4.21 on `twice("q", { it + it }, String::trim)` with `finish: (T) -> Int`: every overload of
    // `trim` is listed as `none of the following candidates is applicable:` (order and text differ here).
    let rejected = files(&[
        "fun <T> twice(start: T, step: (T) -> T, finish: (T) -> Int): Int {\n\
         return finish(step(step(start)))\n}\n\
         fun main() {\n    println(twice(\"q\", { it + it }, String::trim))\n}\n",
    ]);
    let module = SourceModule::new(&rejected);
    let session = crate::Session::new(&module, &classpath);
    let result = crate::check::check_module(&session).expect("checks");
    let messages: Vec<&str> = result
        .errors
        .iter()
        .flatten()
        .map(|e| e.message.as_str())
        .collect();
    assert_eq!(messages.len(), 1, "{messages:#?}");
    assert!(
        messages[0].starts_with("none of the following candidates is applicable:"),
        "{messages:#?}"
    );
    assert!(messages[0].contains("kotlin.String.trim(): kotlin.String"));
    // An extension whose return is the expected `Int` fits.
    let accepted = files(&[
        "fun <T> twice(start: T, step: (T) -> T, finish: (T) -> Int): Int {\n\
         return finish(step(step(start)))\n}\n\
         fun String.weight(): Int = length * 3\n\
         fun main() {\n    println(twice(\"q\", { it + it }, String::weight))\n}\n",
    ]);
    let module = SourceModule::new(&accepted);
    let session = crate::Session::new(&module, &classpath);
    let result = crate::check::check_module(&session).expect("checks");
    assert!(
        result.errors.iter().all(|e| e.is_empty()),
        "{:#?}",
        result.errors
    );
}

/// Checks a module's sources and returns the errors found.
fn check_sources(paths: &[PathBuf], classpath: &Classpath) -> Vec<String> {
    let sources: Vec<SourceFile> = paths
        .iter()
        .map(|path| {
            let text = std::fs::read_to_string(path).expect("readable");
            SourceFile {
                path: path.display().to_string(),
                lines: text.matches('\n').count() as u32 + 1,
                file: kt_parse::parse(&text).expect("parses"),
            }
        })
        .collect();
    let module = SourceModule::new(&sources);
    let session = crate::Session::new(&module, classpath);
    let result = crate::check::check_module(&session).expect("checks");
    result
        .errors
        .iter()
        .enumerate()
        .flat_map(|(file, errors)| {
            errors
                .iter()
                .map(move |e| format!("{}:{}: {}", paths[file].display(), e.line, e.message))
        })
        .collect()
}

#[test]
fn http4k_core_checks_without_errors() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
    let mut paths = Vec::new();
    kotlin_sources(&root.join("projects/http4k-core/src"), &mut paths);
    assert_eq!(paths.len(), 106);
    let jars: Vec<PathBuf> = ["result4k-3.0.0.0.jar", "values4k-3.0.0.0.jar"]
        .iter()
        .map(|jar| root.join("libraries/forkhandles").join(jar))
        .collect();
    let Some(classpath) = classpath_with(&jars) else {
        eprintln!("skipped: no standard library or JDK found");
        return;
    };
    let errors = check_sources(&paths, &classpath);
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn kotlin_only_fixtures_check_without_errors() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").path())
        .filter(|dir| {
            !std::fs::read_dir(dir).expect("fixture").any(|entry| {
                entry
                    .expect("entry")
                    .path()
                    .extension()
                    .is_some_and(|e| e == "java")
            })
        })
        .collect();
    dirs.sort();
    if classpath_with(&[]).is_none() {
        eprintln!("skipped: no standard library or JDK found");
        return;
    }
    let repository = root.join("../..");
    // The fixtures are checked on as many threads as there are cores (the classpath is not `Send`,
    // so each thread opens its own); one thread took 7.7 s, the longest test of the suite.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = dirs.len().div_ceil(threads).max(1);
    let failures: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = dirs
            .chunks(chunk)
            .map(|part| {
                let repository = &repository;
                scope.spawn(move || {
                    let shared = classpath_with(&[]).expect("found above");
                    let mut failures = Vec::new();
                    for dir in part {
                        let mut paths = Vec::new();
                        kotlin_sources(dir, &mut paths);
                        // A fixture's `classpath` file names jars relative to the repository root.
                        let errors = match std::fs::read_to_string(dir.join("classpath")) {
                            Ok(list) => {
                                let jars: Vec<PathBuf> = list
                                    .lines()
                                    .filter(|line| !line.trim().is_empty())
                                    .map(|line| repository.join(line.trim()))
                                    .collect();
                                let own = classpath_with(&jars).expect("found above");
                                check_sources(&paths, &own)
                            }
                            Err(_) => check_sources(&paths, &shared),
                        };
                        failures.extend(errors);
                    }
                    failures
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a check thread panicked"))
            .collect()
    });
    let checked = dirs.len();
    assert!(checked >= 80, "{checked} fixtures");
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn sibling_calls_on_one_line_keep_their_own_marks() {
    let Some(classpath) = classpath() else {
        eprintln!("skipped: no standard library or JDK found");
        return;
    };
    // `listOf(n)` is a `List<Int>`, not a `List<Long>`: kotlinc refuses it (`argument type mismatch`). Its sibling
    // `listOf(3)` (integer literals) must not make it an integer call on the same line.
    let same_line = files(&[
        "fun r(a: List<Long>, b: List<Long>): String = \"\" + a + b\n\
         fun main() {\n    val n: Int = 7\n    println(r(listOf(3), listOf(n)))\n}\n",
    ]);
    let module = SourceModule::new(&same_line);
    let session = crate::Session::new(&module, &classpath);
    let result = crate::check::check_module(&session).expect("checks");
    assert!(
        result.errors.iter().flatten().next().is_some(),
        "listOf(n) takes the mark of listOf(3)"
    );
    // `listOf("n")` beside `listOf(3)` on one line fits `List<Any>`.
    let accepted = files(&[
        "fun r(a: List<Long>, b: List<Any>): String = \"\" + a + b\n\
         fun main() {\n    println(r(listOf(3), listOf(\"n\")))\n}\n",
    ]);
    let module = SourceModule::new(&accepted);
    let session = crate::Session::new(&module, &classpath);
    let result = crate::check::check_module(&session).expect("checks");
    let messages: Vec<&str> = result
        .errors
        .iter()
        .flatten()
        .map(|e| e.message.as_str())
        .collect();
    assert!(messages.is_empty(), "{messages:?}");
}
