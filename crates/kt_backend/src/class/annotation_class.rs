use super::*;

use kt_asm::annotation::AnnotationValue;

use kt_asm::tree::AnnotationNode;

/// The `Retention` annotation of an annotation class without an explicit one: `RUNTIME`, written as a
/// visible annotation (derived from kotlinc output, probe `pd2`: `RuntimeVisibleAnnotations` `Retention(RUNTIME)`).
fn default_retention() -> AnnotationNode {
    AnnotationNode {
        descriptor: "Ljava/lang/annotation/Retention;".to_owned(),
        values: vec![(
            "value".to_owned(),
            AnnotationValue::Enum(
                "Ljava/lang/annotation/RetentionPolicy;".to_owned(),
                "RUNTIME".to_owned(),
            ),
        )],
    }
}

/// An annotation class: a public interface `extends java.lang.annotation.Annotation` with the
/// `ACC_ANNOTATION` flag, no constructor and no members. Only the shape without parameters, members or
/// meta-annotations other than `@DslMarker` is lowered (row 15h254c).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ClassCodegen.kt:getFlags
// (`isAnnotationClass -> ACC_ANNOTATION or ACC_INTERFACE or ACC_ABSTRACT`); the supertype
// `java/lang/annotation/Annotation` and the `Retention` default are derived from kotlinc output (probes `pd2`, `pd1`).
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
    let mut visible_annotations = vec![default_retention()];
    visible_annotations.extend(
        checked
            .runtime_annotations
            .iter()
            .map(|class| annotation(&format!("L{class};"))),
    );
    let invisible_annotations: Vec<AnnotationNode> = checked
        .binary_annotations
        .iter()
        .map(|class| annotation(&format!("L{class};")))
        .collect();
    let meta_annotations: Vec<kt_metadata::MetaAnnotation> = checked
        .runtime_annotations
        .iter()
        .map(|class| kt_metadata::MetaAnnotation::new(class))
        .chain(
            checked
                .binary_annotations
                .iter()
                .map(|class| kt_metadata::MetaAnnotation::new(class)),
        )
        .collect();
    // The metadata of an annotation class: kind `ANNOTATION_CLASS`, final, public, whose only supertype is
    // `kotlin/Annotation` (predefined string 27 in `d1`, probe `pd2`), and a constructor with no JVM signature
    // (`d1` `B\u0000`, no `<init>` in `d2`).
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
