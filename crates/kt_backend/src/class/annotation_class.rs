use super::*;

use kt_asm::annotation::AnnotationValue;

use kt_asm::tree::AnnotationNode;
use kt_front::meta_annotation::{ClassAnnotation, KotlinMeta};
use kt_metadata::{MetaAnnotation, MetaValue};

/// The Java meta-annotation `Retention` of an annotation class, with the policy of its Kotlin `@Retention`
/// (`RUNTIME` when there is none). Visible: `java.lang.annotation.Retention` is `RUNTIME`-retained.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/AdditionalClassAnnotationLowering.kt:generateRetentionAnnotation
// (no Kotlin `Retention` gives `rpRuntime`) and compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSymbols.kt:annotationRetentionMap
// (`SOURCE` -> `SOURCE`, `BINARY` -> `CLASS`, `RUNTIME` -> `RUNTIME`); derived from kotlinc output too (probes `pd2`, `r1`).
fn java_retention(policy: &str) -> AnnotationNode {
    let java = match policy {
        "SOURCE" => "SOURCE",
        "BINARY" => "CLASS",
        _ => "RUNTIME",
    };
    AnnotationNode {
        descriptor: "Ljava/lang/annotation/Retention;".to_owned(),
        values: vec![(
            "value".to_owned(),
            AnnotationValue::Enum(
                "Ljava/lang/annotation/RetentionPolicy;".to_owned(),
                java.to_owned(),
            ),
        )],
    }
}

/// The Java `ElementType` of a Kotlin `AnnotationTarget` entry, or `None` when kotlinc drops it.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSymbols.kt:jvmTargetMap (`CLASS` -> `TYPE`,
// `ANNOTATION_CLASS` -> `ANNOTATION_TYPE`, `CONSTRUCTOR`, `LOCAL_VARIABLE`, `FUNCTION`, `PROPERTY_GETTER` and
// `PROPERTY_SETTER` -> `METHOD`, `FIELD` -> `FIELD`, `VALUE_PARAMETER` -> `PARAMETER`) and
// compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/AdditionalClassAnnotationLowering.kt:mapTarget
// (`TYPE_PARAMETER` -> `typeParameterTarget`, `TYPE` -> `typeUseTarget`; a target not in the map is dropped, so
// `PROPERTY`, `EXPRESSION`, `FILE` and `TYPEALIAS` give an empty list). Measured in probe `t1`.
fn java_element_type(kotlin: &str) -> Option<&'static str> {
    Some(match kotlin {
        "CLASS" => "TYPE",
        "ANNOTATION_CLASS" => "ANNOTATION_TYPE",
        "CONSTRUCTOR" => "CONSTRUCTOR",
        "LOCAL_VARIABLE" => "LOCAL_VARIABLE",
        "FUNCTION" | "PROPERTY_GETTER" | "PROPERTY_SETTER" => "METHOD",
        "FIELD" => "FIELD",
        "VALUE_PARAMETER" => "PARAMETER",
        "TYPE_PARAMETER" => "TYPE_PARAMETER",
        "TYPE" => "TYPE_USE",
        _ => return None,
    })
}

/// The declaration order of `java.lang.annotation.ElementType`, by which kotlinc sorts the mapped targets.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/AdditionalClassAnnotationLowering.kt:generateTargetAnnotation
// (`HashSet` of the mapped targets, then `sortedBy { ElementType.valueOf(...) }`, so duplicates go and the order is the
// enum's). Derived from kotlinc output too (probes `t1`: `[TYPE, FIELD]`, `[PARAMETER, CONSTRUCTOR, LOCAL_VARIABLE,
// TYPE_PARAMETER]`, `[TYPE, TYPE_USE]`).
const ELEMENT_TYPE_ORDER: [&str; 12] = [
    "TYPE",
    "FIELD",
    "METHOD",
    "PARAMETER",
    "CONSTRUCTOR",
    "LOCAL_VARIABLE",
    "ANNOTATION_TYPE",
    "PACKAGE",
    "TYPE_PARAMETER",
    "TYPE_USE",
    "MODULE",
    "RECORD_COMPONENT",
];

/// The Java `Target` of an annotation class with a Kotlin `@Target`: the mapped `ElementType`s, sorted and without
/// duplicates. An empty list is written as `value=[]`.
fn java_target(kotlin: &[String]) -> AnnotationNode {
    let mut types: Vec<&str> = kotlin
        .iter()
        .filter_map(|target| java_element_type(target))
        .collect();
    types.sort_by_key(|ty| {
        ELEMENT_TYPE_ORDER
            .iter()
            .position(|known| known == ty)
            .unwrap_or(usize::MAX)
    });
    types.dedup();
    AnnotationNode {
        descriptor: "Ljava/lang/annotation/Target;".to_owned(),
        values: vec![(
            "value".to_owned(),
            AnnotationValue::Array(
                types
                    .into_iter()
                    .map(|ty| {
                        AnnotationValue::Enum(
                            "Ljava/lang/annotation/ElementType;".to_owned(),
                            ty.to_owned(),
                        )
                    })
                    .collect(),
            ),
        )],
    }
}

/// The Kotlin meta-annotation `kotlin.annotation.Target(allowedTargets=[...])` or
/// `kotlin.annotation.Retention(value=...)` as a visible annotation, with its entries in written order.
fn kotlin_meta_node(meta: &KotlinMeta) -> AnnotationNode {
    match meta {
        KotlinMeta::Target(targets) => AnnotationNode {
            descriptor: "Lkotlin/annotation/Target;".to_owned(),
            values: vec![(
                "allowedTargets".to_owned(),
                AnnotationValue::Array(
                    targets
                        .iter()
                        .map(|target| {
                            AnnotationValue::Enum(
                                "Lkotlin/annotation/AnnotationTarget;".to_owned(),
                                target.clone(),
                            )
                        })
                        .collect(),
                ),
            )],
        },
        KotlinMeta::Retention(policy) => AnnotationNode {
            descriptor: "Lkotlin/annotation/Retention;".to_owned(),
            values: vec![(
                "value".to_owned(),
                AnnotationValue::Enum(
                    "Lkotlin/annotation/AnnotationRetention;".to_owned(),
                    policy.clone(),
                ),
            )],
        },
    }
}

/// The metadata annotation of a Kotlin meta-annotation: the same arguments, as the `Annotation` message writes them.
fn kotlin_meta_annotation(meta: &KotlinMeta) -> MetaAnnotation {
    match meta {
        KotlinMeta::Target(targets) => MetaAnnotation {
            class: "kotlin/annotation/Target".to_owned(),
            arguments: vec![(
                "allowedTargets".to_owned(),
                MetaValue::Array(
                    targets
                        .iter()
                        .map(|target| MetaValue::Enum {
                            class: "kotlin/annotation/AnnotationTarget".to_owned(),
                            entry: target.clone(),
                        })
                        .collect(),
                ),
            )],
        },
        KotlinMeta::Retention(policy) => MetaAnnotation {
            class: "kotlin/annotation/Retention".to_owned(),
            arguments: vec![(
                "value".to_owned(),
                MetaValue::Enum {
                    class: "kotlin/annotation/AnnotationRetention".to_owned(),
                    entry: policy.clone(),
                },
            )],
        },
    }
}

/// An annotation class: a public interface `extends java.lang.annotation.Annotation` with the
/// `ACC_ANNOTATION` flag, no constructor and no members. Only the shape without parameters, members or nested
/// classes is lowered (row 15h254c; `@Target` and `@Retention` are rows 15h254c2, 15h254c2b).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ClassCodegen.kt:getFlags
// (`isAnnotationClass -> ACC_ANNOTATION or ACC_INTERFACE or ACC_ABSTRACT`); the supertype
// `java/lang/annotation/Annotation` is derived from kotlinc output (probes `pd2`, `pd1`).
pub(crate) fn annotation_class(
    checked: &CheckedClass<'_>,
    source_file: &str,
    facades: &Module<'_>,
    module: Option<&str>,
) -> Result<ClassNode, String> {
    let symbol = &checked.symbol;
    let name = symbol.id.internal_name();
    // The checker records no constructor for an annotation class without parameters (probe `pd2`).
    let parameters_empty = symbol
        .constructors
        .iter()
        .all(|constructor| constructor.params.is_empty());
    let supertypes_ok = symbol.supertypes.iter().all(|ty| {
        matches!(ty, Type::Class { id, .. } if matches!(id.internal_name().as_str(), "kotlin/Any" | "kotlin/Annotation"))
    });
    if symbol.visibility != Visibility::Public
        || symbol.id.relative.contains('.')
        || symbol.companion.is_some()
        || !symbol.nested.is_empty()
        || !symbol.properties.is_empty()
        || !checked.functions.is_empty()
        || !checked.secondary.is_empty()
        || !checked.property_initializers.is_empty()
        || symbol.constructors.len() > 1
        || !parameters_empty
        || !supertypes_ok
        || checked.deprecated.clone()?.is_some()
    {
        return Err(format!(
            "annotation class {name}: only public annotation classes without parameters, members or nested classes are lowered yet (rows 15h254c1 for `val` parameters)"
        ));
    }
    // The annotations in source order: the Kotlin meta-annotations, the user's annotations and their metadata.
    // Then the Java `Retention` (its policy from the Kotlin one) and the Java `Target` when there is a Kotlin
    // `@Target`, then the metadata (probes `o1`, `t1`, `r1`).
    let mut visible_annotations = Vec::new();
    let mut invisible_annotations = Vec::new();
    let mut meta_annotations: Vec<MetaAnnotation> = Vec::new();
    let mut policy = "RUNTIME";
    let mut targets: Option<&[String]> = None;
    for item in &checked.class_annotations {
        match item {
            ClassAnnotation::Runtime(class) => {
                visible_annotations.push(annotation(&format!("L{class};")));
                meta_annotations.push(MetaAnnotation::new(class));
            }
            ClassAnnotation::Binary(class) => {
                invisible_annotations.push(annotation(&format!("L{class};")));
                meta_annotations.push(MetaAnnotation::new(class));
            }
            ClassAnnotation::Meta(meta) => {
                visible_annotations.push(kotlin_meta_node(meta));
                meta_annotations.push(kotlin_meta_annotation(meta));
                match meta {
                    KotlinMeta::Target(list) => targets = Some(list.as_slice()),
                    KotlinMeta::Retention(kept) => policy = kept.as_str(),
                }
            }
        }
    }
    visible_annotations.push(java_retention(policy));
    if let Some(list) = targets {
        visible_annotations.push(java_target(list));
    }
    let (d1, d2) = encode_class(
        &name,
        DEFAULT_FLAGS + kt_metadata::ANNOTATION_KIND,
        "kotlin/Annotation",
        &[],
        None,
        None,
        false,
        &[],
        0,
        Some(&ConstructorSignature {
            parameters: Vec::new(),
            parameter_outer_arguments: Vec::new(),
            descriptor: String::new(),
            jvm_name: None,
            flags: DEFAULT_FLAGS,
            annotations: Vec::new(),
        }),
        &[],
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
        module,
        0,
        false,
        &[],
        None,
        &meta_annotations,
        facades.inner_outers(),
        0,
        &[],
    );
    visible_annotations.push(metadata_annotation(CLASS_KIND, d1, d2));
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC | op::ACC_INTERFACE | op::ACC_ABSTRACT | op::ACC_ANNOTATION,
        name,
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: vec!["java/lang/annotation/Annotation".to_owned()],
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: Vec::new(),
        visible_annotations,
        invisible_annotations,
        fields: Vec::new(),
        methods: Vec::new(),
    })
}
