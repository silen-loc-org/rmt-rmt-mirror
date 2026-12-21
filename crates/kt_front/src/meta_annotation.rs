//! The annotations of a class as kotlinc writes them: an annotation class's own `@Target` and `@Retention`
//! (the Kotlin meta-annotations `kotlin.annotation.Target(allowedTargets=[...])` and
//! `kotlin.annotation.Retention(value=...)`), and the use-site annotations by their retention. Read from the
//! written arguments; fixtures `annot15h254c2`, `annot15h254c2b`.

use kt_parse::ast::{Annotation, Expr, Modifiers};

/// The `AnnotationTarget` entries (`kotlin/annotation/AnnotationTarget`), in declaration order.
const TARGETS: &[&str] = &[
    "CLASS",
    "ANNOTATION_CLASS",
    "TYPE_PARAMETER",
    "PROPERTY",
    "FIELD",
    "LOCAL_VARIABLE",
    "VALUE_PARAMETER",
    "CONSTRUCTOR",
    "FUNCTION",
    "PROPERTY_GETTER",
    "PROPERTY_SETTER",
    "TYPE",
    "EXPRESSION",
    "FILE",
    "TYPEALIAS",
];

/// The `AnnotationRetention` entries (`kotlin/annotation/AnnotationRetention`).
const RETENTIONS: &[&str] = &["SOURCE", "BINARY", "RUNTIME"];

/// A Kotlin meta-annotation of an annotation class, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KotlinMeta {
    /// `@Target(...)`: its `AnnotationTarget` entries, in written order (`CLASS`, `FUNCTION`).
    Target(Vec<String>),
    /// `@Retention(...)`: its `AnnotationRetention` entry (`SOURCE`, `BINARY` or `RUNTIME`).
    Retention(String),
}

/// A class's annotation, in source order, by the way kotlinc writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassAnnotation {
    /// A source or library annotation class with `RUNTIME` retention (the default): a visible annotation, in
    /// the metadata. Its internal name (`Mark`).
    Runtime(String),
    /// A source annotation class with `BINARY` retention (`kotlin/DslMarker`, `Bin`): an invisible annotation,
    /// in the metadata. A `SOURCE` one is not written at all.
    Binary(String),
    /// A Kotlin `@Target` or `@Retention` of the annotation class itself.
    Meta(KotlinMeta),
}

/// The Kotlin meta-annotation an annotation is, when it is `@Target` or `@Retention` without a use-site target.
/// Any other annotation gives `None`. An argument that is not an `AnnotationTarget` or `AnnotationRetention`
/// entry, or a spread argument, is refused.
pub fn kotlin_meta(annotation: &Annotation) -> Result<Option<KotlinMeta>, String> {
    if annotation.target.is_some() {
        return Ok(None);
    }
    match annotation.simple_name() {
        Some("Target") => {
            let mut targets = Vec::with_capacity(annotation.arguments.len());
            for argument in &annotation.arguments {
                if argument.name.is_some() || argument.spread {
                    return Err(
                        "@Target: only unnamed, non-spread targets are lowered yet".to_owned()
                    );
                }
                targets.push(enum_entry(&argument.value, "AnnotationTarget", TARGETS)?);
            }
            Ok(Some(KotlinMeta::Target(targets)))
        }
        Some("Retention") => {
            let [argument] = annotation.arguments.as_slice() else {
                return Err("@Retention: exactly one argument is expected".to_owned());
            };
            if argument.name.as_deref().is_some_and(|name| name != "value") || argument.spread {
                return Err("@Retention: only the `value` argument is lowered yet".to_owned());
            }
            let policy = enum_entry(&argument.value, "AnnotationRetention", RETENTIONS)?;
            Ok(Some(KotlinMeta::Retention(policy)))
        }
        _ => Ok(None),
    }
}

/// The retention of a source annotation class from its declaration's `@Retention`: `RUNTIME` when there is none.
pub fn declared_retention(modifiers: &Modifiers) -> Result<String, String> {
    for annotation in &modifiers.annotations {
        if let Some(KotlinMeta::Retention(policy)) = kotlin_meta(annotation)? {
            return Ok(policy);
        }
    }
    Ok("RUNTIME".to_owned())
}

/// The entry name of an enum argument written `Class.ENTRY` or, with the class imported, `ENTRY`.
fn enum_entry(expression: &Expr, class: &str, entries: &[&str]) -> Result<String, String> {
    let name = match expression {
        Expr::Member { receiver, name, .. } => match receiver.as_ref() {
            Expr::Name { name: owner, .. } if owner == class => name,
            _ => return Err(format!("annotation argument: expected `{class}.<entry>`")),
        },
        Expr::Name { name, .. } => name,
        _ => return Err(format!("annotation argument: expected `{class}.<entry>`")),
    };
    if entries.contains(&name.as_str()) {
        Ok(name.clone())
    } else {
        Err(format!(
            "annotation argument: `{name}` is not a {class} entry"
        ))
    }
}
