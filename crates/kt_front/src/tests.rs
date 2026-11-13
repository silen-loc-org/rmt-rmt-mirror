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
