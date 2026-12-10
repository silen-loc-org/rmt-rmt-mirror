//! Value classes (`@JvmInline value class`) with one property of type `String`: the class is
//! `final`, its property is a `private final` field, and the members that kotlinc gives it are the
//! static `-impl` functions over the underlying value, which the instance members call.

use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{ClassNode, FieldNode, Insn};
use kt_front::check::CheckedClass;
use kt_front::symbols::{Modality, Visibility};
use kt_front::types::Type;
use kt_metadata::{
    ConstructorSignature, DEFAULT_FLAGS, FunctionSignature, OPEN_MODALITY, OPERATOR_FUNCTION,
    PropertySignature, RETURN_VALUE_STATUS, SYNTHESIZED_MEMBER, VALUE_CLASS, ValueParameter,
    encode_class,
};

use crate::code::{self, Code};
use crate::data::{function_named, method};
use crate::facade::{CLASS_KIND, JAVA_8_MAJOR_VERSION, annotation, metadata_annotation};
use crate::module::Module;

const NOT_NULL: &str = "Lorg/jetbrains/annotations/NotNull;";
const STRING: &str = "Ljava/lang/String;";
const STRING_BUILDER: &str = "java/lang/StringBuilder";
const INTRINSICS: &str = "kotlin/jvm/internal/Intrinsics";
/// The class flag of an annotated class (`hasAnnotations`).
const HAS_ANNOTATIONS: i32 = 1;

pub fn value_class<'a>(
    checked: &CheckedClass<'a>,
    companion: Option<&CheckedClass<'a>>,
    source_file: &str,
    facades: &Module<'a>,
    module: Option<&str>,
) -> Result<ClassNode, String> {
    let symbol = &checked.symbol;
    let name = symbol.id.internal_name();
    let simple = symbol.id.relative.clone();
    let underlying = match symbol.properties.as_slice() {
        [property] if !property.is_var && property.receiver.is_none() => property,
        _ => {
            return Err(format!(
                "value class {name}: one read-only property is lowered yet"
            ));
        }
    };
    let property = &underlying.name;
    let string = matches!(
        &underlying.ty,
        Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/String"
    );
    let companion_ok = companion.is_none_or(|companion| {
        companion.property_initializers.iter().all(|initialized| {
            initialized.getter.is_none()
                && !initialized.symbol.is_var
                && initialized.initializer.is_some()
                && matches!(&initialized.symbol.ty, Type::Class { id, nullable: false, .. } if code::value_class_underlying(id).is_some())
        })
    });
    if !string
        || !companion_ok
        || symbol.modality != Modality::Final
        || !symbol.type_params.is_empty()
        || symbol.nested.len() != usize::from(companion.is_some())
        || symbol.companion.is_some() != companion.is_some()
        || !checked.functions.is_empty()
        || symbol.visibility != Visibility::Public
    {
        return Err(format!(
            "value class {name}: only public final classes over a non-null String are lowered yet"
        ));
    }
    let line = checked.line;
    let getter = format!("get{}", capitalize(property));
    let class_descriptor = format!("L{name};");

    let companion_name = companion.map(|companion| companion.symbol.id.internal_name());
    let mut fields = Vec::new();
    if let Some(companion_name) = &companion_name {
        fields.push(FieldNode {
            access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
            name: "Companion".to_owned(),
            descriptor: format!("L{companion_name};"),
            signature: None,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: vec![annotation(NOT_NULL)],
        });
    }
    fields.push(FieldNode {
        access: op::ACC_PRIVATE | op::ACC_FINAL,
        name: property.clone(),
        descriptor: STRING.to_owned(),
        signature: None,
        constant: None::<Constant>,
        visible_annotations: Vec::new(),
        invisible_annotations: vec![annotation(NOT_NULL)],
    });
    // The companion's properties are static fields of the class, holding the underlying values.
    let companion_properties: Vec<_> = companion
        .map(|companion| companion.property_initializers.iter().collect())
        .unwrap_or_default();
    for initialized in &companion_properties {
        fields.push(FieldNode {
            access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL,
            name: initialized.symbol.name.clone(),
            descriptor: STRING.to_owned(),
            signature: None,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: vec![annotation(NOT_NULL)],
        });
    }

    let mut methods = Vec::new();

    // `getValue()`: the underlying value, checked as non-null.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.this_local(&name, start);
    c.line(line);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Field(
        op::GETFIELD,
        name.clone(),
        property.clone(),
        STRING.to_owned(),
    ));
    c.return_value(STRING);
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_FINAL,
        &getter,
        format!("(){STRING}"),
        c,
        end,
        vec![annotation(NOT_NULL)],
        Vec::new(),
    ));

    // `toString-impl(value)`: `Name(value=...)`.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.anonymous_parameter("arg0", STRING, start);
    c.insn(Insn::Type(op::NEW, STRING_BUILDER.to_owned()));
    c.op(op::DUP);
    c.insn(Insn::Method(
        op::INVOKESPECIAL,
        STRING_BUILDER.to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    c.insn(Insn::Ldc(Constant::String(format!("{simple}({property}="))));
    append(&mut c, STRING);
    c.insn(Insn::Var(op::ALOAD, 0));
    append(&mut c, STRING);
    c.push_int(i32::from(b')'));
    append(&mut c, "C");
    c.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        STRING_BUILDER.to_owned(),
        "toString".to_owned(),
        format!("(){STRING}"),
        false,
    ));
    c.return_value(STRING);
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_STATIC,
        "toString-impl",
        format!("({STRING}){STRING}"),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // `toString()`.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.this_local(&name, start);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Field(
        op::GETFIELD,
        name.clone(),
        property.clone(),
        STRING.to_owned(),
    ));
    c.insn(Insn::Method(
        op::INVOKESTATIC,
        name.clone(),
        "toString-impl".to_owned(),
        format!("({STRING}){STRING}"),
        false,
    ));
    c.return_value(STRING);
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC,
        "toString",
        format!("(){STRING}"),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // `hashCode-impl(value)`.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.anonymous_parameter("arg0", STRING, start);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/String".to_owned(),
        "hashCode".to_owned(),
        "()I".to_owned(),
        false,
    ));
    c.return_value("I");
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_STATIC,
        "hashCode-impl",
        format!("({STRING})I"),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // `hashCode()`.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.this_local(&name, start);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Field(
        op::GETFIELD,
        name.clone(),
        property.clone(),
        STRING.to_owned(),
    ));
    c.insn(Insn::Method(
        op::INVOKESTATIC,
        name.clone(),
        "hashCode-impl".to_owned(),
        format!("({STRING})I"),
        false,
    ));
    c.return_value("I");
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC,
        "hashCode",
        "()I".to_owned(),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // `equals-impl(value, other)`: an instance of the class with an equal underlying value.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.anonymous_parameter("arg0", STRING, start);
    c.anonymous_parameter("other", "Ljava/lang/Object;", start);
    let is_instance = c.new_label();
    let unequal = c.new_label();
    c.insn(Insn::Var(op::ALOAD, 1));
    c.insn(Insn::Type(op::INSTANCEOF, name.clone()));
    c.insn(Insn::Jump(op::IFNE, is_instance));
    c.push_int(0);
    c.return_value("I");
    c.mark(is_instance);
    c.insn(Insn::Var(op::ALOAD, 1));
    c.insn(Insn::Type(op::CHECKCAST, name.clone()));
    c.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        name.clone(),
        "unbox-impl".to_owned(),
        format!("(){STRING}"),
        false,
    ));
    c.insn(Insn::Var(op::ALOAD, 0));
    c.op(op::SWAP);
    c.insn(Insn::Method(
        op::INVOKESTATIC,
        INTRINSICS.to_owned(),
        "areEqual".to_owned(),
        "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
        false,
    ));
    c.insn(Insn::Jump(op::IFNE, unequal));
    c.push_int(0);
    c.return_value("I");
    c.mark(unequal);
    c.push_int(1);
    c.return_value("I");
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_STATIC,
        "equals-impl",
        format!("({STRING}Ljava/lang/Object;)Z"),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // `equals(other)`.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.this_local(&name, start);
    c.anonymous_parameter("other", "Ljava/lang/Object;", start);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Field(
        op::GETFIELD,
        name.clone(),
        property.clone(),
        STRING.to_owned(),
    ));
    c.insn(Insn::Var(op::ALOAD, 1));
    c.insn(Insn::Method(
        op::INVOKESTATIC,
        name.clone(),
        "equals-impl".to_owned(),
        format!("({STRING}Ljava/lang/Object;)Z"),
        false,
    ));
    c.return_value("I");
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC,
        "equals",
        "(Ljava/lang/Object;)Z".to_owned(),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // The private constructor, which takes the underlying value.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.this_local(&name, start);
    let slot = c.anonymous_parameter(property, STRING, start);
    c.line(line);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Method(
        op::INVOKESPECIAL,
        "java/lang/Object".to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Var(op::ALOAD, i32::from(slot)));
    c.insn(Insn::Field(
        op::PUTFIELD,
        name.clone(),
        property.clone(),
        STRING.to_owned(),
    ));
    c.op(op::RETURN);
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PRIVATE | op::ACC_SYNTHETIC,
        "<init>",
        format!("({STRING})V"),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // `constructor-impl(value)`: the value, checked as non-null.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.anonymous_parameter(property, STRING, start);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Ldc(Constant::String(property.clone())));
    c.insn(Insn::Method(
        op::INVOKESTATIC,
        INTRINSICS.to_owned(),
        "checkNotNullParameter".to_owned(),
        "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
        false,
    ));
    c.insn(Insn::Var(op::ALOAD, 0));
    c.return_value(STRING);
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_STATIC,
        "constructor-impl",
        format!("({STRING}){STRING}"),
        c,
        end,
        vec![annotation(NOT_NULL)],
        vec![vec![annotation(NOT_NULL)]],
    ));

    // `box-impl(v)`: the class over the value.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.anonymous_parameter("v", STRING, start);
    c.insn(Insn::Type(op::NEW, name.clone()));
    c.op(op::DUP);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Method(
        op::INVOKESPECIAL,
        name.clone(),
        "<init>".to_owned(),
        format!("({STRING})V"),
        false,
    ));
    c.return_value(&class_descriptor);
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_STATIC | op::ACC_SYNTHETIC,
        "box-impl",
        format!("({STRING}){class_descriptor}"),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // `unbox-impl()`: the underlying value.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.this_local(&name, start);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Field(
        op::GETFIELD,
        name.clone(),
        property.clone(),
        STRING.to_owned(),
    ));
    c.return_value(STRING);
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SYNTHETIC,
        "unbox-impl",
        format!("(){STRING}"),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // `equals-impl0(p1, p2)`: the underlying values are equal.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.anonymous_parameter("p1", STRING, start);
    c.anonymous_parameter("p2", STRING, start);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Var(op::ALOAD, 1));
    c.insn(Insn::Method(
        op::INVOKESTATIC,
        INTRINSICS.to_owned(),
        "areEqual".to_owned(),
        "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
        false,
    ));
    c.return_value("I");
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_STATIC,
        "equals-impl0",
        format!("({STRING}{STRING})Z"),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // `access$getX$cp()`: a companion property's value, for the companion's getter.
    for initialized in &companion_properties {
        let property_name = &initialized.symbol.name;
        let mut c = Code::default();
        let start = c.new_label();
        c.mark(start);
        c.line(checked.start_line);
        c.insn(Insn::Field(
            op::GETSTATIC,
            name.clone(),
            property_name.clone(),
            STRING.to_owned(),
        ));
        c.return_value(STRING);
        let end = c.new_label();
        c.mark(end);
        methods.push(method(
            op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_STATIC | op::ACC_SYNTHETIC,
            &format!("access$get{}$cp", capitalize(property_name)),
            format!("(){STRING}"),
            c,
            end,
            Vec::new(),
            Vec::new(),
        ));
    }
    // `<clinit>`: the companion is created, then each property is the underlying value of its
    // initializer, which is stored in the static field.
    if let Some(companion_name) = &companion_name {
        let mut c = Code::default();
        let start = c.new_label();
        c.mark(start);
        c.insn(Insn::Type(op::NEW, companion_name.clone()));
        c.op(op::DUP);
        c.op(op::ACONST_NULL);
        c.insn(Insn::Method(
            op::INVOKESPECIAL,
            companion_name.clone(),
            "<init>".to_owned(),
            "(Lkotlin/jvm/internal/DefaultConstructorMarker;)V".to_owned(),
            false,
        ));
        c.insn(Insn::Field(
            op::PUTSTATIC,
            name.clone(),
            "Companion".to_owned(),
            format!("L{companion_name};"),
        ));
        for initialized in &companion_properties {
            let Some(initializer) = &initialized.initializer else {
                return Err(format!(
                    "value class {name}: a companion property has no value"
                ));
            };
            c.line(initialized.line);
            let pushed = code::expression(&mut c, facades, initializer)?;
            if pushed != STRING {
                return Err(format!(
                    "value class {name}: a companion value has another type"
                ));
            }
            c.insn(Insn::Field(
                op::PUTSTATIC,
                name.clone(),
                initialized.symbol.name.clone(),
                STRING.to_owned(),
            ));
        }
        c.op(op::RETURN);
        let end = c.new_label();
        c.mark(end);
        methods.push(method(
            op::ACC_STATIC,
            "<clinit>",
            "()V".to_owned(),
            c,
            end,
            Vec::new(),
            Vec::new(),
        ));
    }

    let parameter = ValueParameter {
        noinline: false,
        crossinline: false,
        alias: None,
        extension: false,
        vararg_element: None,
        flexible: None,
        name: property.clone(),
        class_name: "kotlin/String".to_owned(),
        nullable: false,
        type_parameter: None,
        arguments: Vec::new(),
        declares_default: false,
    };
    let constructor = ConstructorSignature {
        parameters: vec![parameter],
        descriptor: format!("({STRING}){STRING}"),
        jvm_name: Some("constructor-impl".to_owned()),
        flags: DEFAULT_FLAGS,
        annotations: Vec::new(),
    };
    let property_signature = PropertySignature {
        enum_constructor: false,
        enhanced: false,
        order: 0,
        declared: 0,
        has_field: true,
        field_name: None,
        setter_flags: 0,
        setter_parameter: None,
        getter_flags: 0,
        arguments: Vec::new(),
        type_parameter: None,
        field_descriptor: None,
        flags: 0,
        name: property.clone(),
        class_name: "kotlin/String".to_owned(),
        nullable: false,
        alias: None,
        extension: false,
        flexible: None,
        backing_field_annotations: Vec::new(),
        jvm_flags: 0,
        getter_name: getter.clone(),
        getter_descriptor: format!("(){STRING}"),
        setter_name: String::new(),
        setter_descriptor: String::new(),
        annotations: Vec::new(),
        synthetic_method: None,
    };
    let functions = vec![
        mangled_function(
            "equals",
            vec![ValueParameter {
                noinline: false,
                crossinline: false,
                alias: None,
                extension: false,
                vararg_element: None,
                flexible: None,
                name: "other".to_owned(),
                class_name: "kotlin/Any".to_owned(),
                nullable: true,
                type_parameter: None,
                arguments: Vec::new(),
                declares_default: false,
            }],
            "kotlin/Boolean",
            OPERATOR_FUNCTION,
            "equals-impl",
            format!("({STRING}Ljava/lang/Object;)Z"),
        ),
        mangled_function(
            "hashCode",
            Vec::new(),
            "kotlin/Int",
            0,
            "hashCode-impl",
            format!("({STRING})I"),
        ),
        mangled_function(
            "toString",
            Vec::new(),
            "kotlin/String",
            0,
            "toString-impl",
            format!("({STRING}){STRING}"),
        ),
    ];
    let (d1, d2) = encode_class(
        &name,
        DEFAULT_FLAGS + HAS_ANNOTATIONS + VALUE_CLASS,
        "kotlin/Any",
        &[],
        None,
        None,
        &[],
        0,
        Some(&constructor),
        &[],
        std::slice::from_ref(&property_signature),
        &functions,
        &[],
        &[],
        companion_name.is_some().then_some("Companion"),
        &companion_name
            .iter()
            .map(|_| "Companion".to_owned())
            .collect::<Vec<_>>(),
        module,
        0,
        false,
        &[],
        Some(property),
        &[kt_metadata::MetaAnnotation {
            class: "kotlin/jvm/JvmInline".to_owned(),
            arguments: Vec::new(),
        }],
        facades.inner_outers(),
        0,
    );
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER,
        name,
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: Vec::new(),
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: companion
            .map(|companion| vec![crate::class::inner_class_entry(&companion.symbol.id)])
            .unwrap_or_default(),
        visible_annotations: vec![
            annotation("Lkotlin/jvm/JvmInline;"),
            metadata_annotation(CLASS_KIND, d1, d2),
        ],
        invisible_annotations: Vec::new(),
        fields,
        methods,
    })
}

/// A synthesized member over the underlying value: its metadata names the static `-impl` method.
fn mangled_function(
    name: &str,
    parameters: Vec<ValueParameter>,
    return_type: &str,
    flags: i32,
    jvm_name: &str,
    jvm_descriptor: String,
) -> FunctionSignature {
    FunctionSignature {
        type_parameter_offset: 0,
        annotations: Vec::new(),
        order: 0,
        declared: u32::MAX,
        jvm_descriptor: Some(jvm_descriptor),
        jvm_name: Some(jvm_name.to_owned()),
        flags: DEFAULT_FLAGS + SYNTHESIZED_MEMBER + OPEN_MODALITY + RETURN_VALUE_STATUS + flags,
        ..function_named(name, parameters, return_type, 0)
    }
}

fn append(code: &mut Code<'_>, descriptor: &str) {
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        STRING_BUILDER.to_owned(),
        "append".to_owned(),
        format!("({descriptor})L{STRING_BUILDER};"),
        false,
    ));
}

fn capitalize(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
