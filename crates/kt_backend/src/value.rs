//! Value classes (`@JvmInline value class`) over a non-null `String`, `Long`, `Int`, `Double`, `Float`, `Char`,
//! `Boolean`, `Short`, `Byte` or `IntArray` with one
//! read-only property: the class is `final`, its property is a `private final` field, and the members that
//! kotlinc gives it are the static `-impl` functions over the underlying value, which the instance members
//! call. The members of the class are static methods too, with the underlying value as their first parameter.

use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{ClassNode, FieldNode, Insn, MethodNode};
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
const OBJECT: &str = "Ljava/lang/Object;";
const MARKER: &str = "Lkotlin/jvm/internal/DefaultConstructorMarker;";
/// The class flag of an annotated class (`hasAnnotations`).
const HAS_ANNOTATIONS: i32 = 1;

/// The underlying value of a value class: its descriptor and its class (the metadata's name for it).
/// Derived from kotlinc output for `String` (fixtures `value15g4b18a`, `vctemplate15u5c2`), `Long`
/// (`value15u39e`), `Int` (`value15u39eint`) and `IntArray` (`value15u39earr`).
fn underlying_of(ty: &Type) -> Option<(&'static str, &'static str)> {
    match ty {
        Type::Class {
            id,
            nullable: false,
            ..
        } => match id.internal_name().as_str() {
            "kotlin/String" => Some((STRING, "kotlin/String")),
            "kotlin/Long" => Some(("J", "kotlin/Long")),
            "kotlin/Int" => Some(("I", "kotlin/Int")),
            "kotlin/Double" => Some(("D", "kotlin/Double")),
            "kotlin/Float" => Some(("F", "kotlin/Float")),
            "kotlin/Char" => Some(("C", "kotlin/Char")),
            "kotlin/Boolean" => Some(("Z", "kotlin/Boolean")),
            "kotlin/Short" => Some(("S", "kotlin/Short")),
            "kotlin/Byte" => Some(("B", "kotlin/Byte")),
            "kotlin/IntArray" => Some(("[I", "kotlin/IntArray")),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the underlying value is a reference (a `String` or an array), which is checked as non-null.
fn is_reference(descriptor: &str) -> bool {
    descriptor.starts_with(['L', '['])
}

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
    // A secondary constructor (`constructor(text: String) : this(text.length)`) is a static `constructor-impl` of its
    // own, and its call is that method: not lowered yet, refused rather than dropped (row 15u39e10i10c; probe p7).
    if symbol.constructors.len() > 1 {
        return Err(format!(
            "value class {name}: a secondary constructor is not lowered yet (row 15u39e10i10c)"
        ));
    }
    // The first property is the underlying value; the others are computed read-only properties, each
    // with a getter body and no backing field (`val version: Int get() = raw ushr 28`).
    let (underlying, computed) = match symbol.properties.split_first() {
        Some((property, rest))
            if !property.is_var
                && property.receiver.is_none()
                && rest
                    .iter()
                    .all(|property| !property.is_var && property.receiver.is_none()) =>
        {
            (property, rest)
        }
        _ => {
            return Err(format!(
                "value class {name}: a read-only property with a receiver or a var is not lowered yet (row 15u39e1b)"
            ));
        }
    };
    // The getter bodies of the computed properties, in declaration order.
    let mut computed_getters = Vec::new();
    for property in computed {
        let initialized = checked
            .property_initializers
            .iter()
            .find(|initialized| initialized.symbol.name == property.name);
        let body = initialized.and_then(|initialized| initialized.getter.clone());
        let (Some(initialized), Some(_)) = (initialized, body) else {
            return Err(format!(
                "value class {name}: a property {} with no getter body is not lowered yet (row 15u39e1a)",
                property.name
            ));
        };
        if initialized.initializer.is_some() {
            return Err(format!(
                "value class {name}: a property {} with a backing field is not lowered yet (row 15u39e1a)",
                property.name
            ));
        }
        let mut getter = crate::class::interface_getters(checked)
            .into_iter()
            .find(|function| {
                function.symbol.name == crate::mangle::getter_name(&property.name, &property.ty)
            })
            .ok_or_else(|| {
                format!(
                    "value class {name}: the getter of {} is unknown",
                    property.name
                )
            })?;
        getter.body.locals = initialized.locals.clone();
        computed_getters.push(getter);
    }
    let property = &underlying.name;
    let (descriptor, class_name) = match underlying_of(&underlying.ty) {
        Some((descriptor, class_name)) => (descriptor, class_name),
        None => {
            return Err(format!(
                "value class {name}: only public final classes over a non-null String, Long, Int, Double, Float, Char, Boolean, Short, Byte or IntArray are lowered yet (row 15u39e8a)"
            ));
        }
    };
    let companion_ok = companion.is_none_or(|companion| {
        companion.property_initializers.iter().all(|initialized| {
            initialized.getter.is_none()
                && !initialized.symbol.is_var
                && initialized.initializer.is_some()
                && matches!(&initialized.symbol.ty, Type::Class { id, nullable: false, .. } if code::value_class_underlying(id).is_some())
        })
    });
    if !companion_ok
        || (companion.is_some() && descriptor != STRING)
        || symbol.modality != Modality::Final
        || !symbol.type_params.is_empty()
        || symbol.nested.len() != usize::from(companion.is_some())
        || symbol.companion.is_some() != companion.is_some()
        || symbol.visibility != Visibility::Public
    {
        return Err(format!(
            "value class {name}: only public final classes over a non-null String, Long, Int or IntArray are lowered yet, and a companion only over a String (row 15u39e3)"
        ));
    }
    // A value class that implements an interface other than `Comparable` needs its members lowered as the
    // interface's (default methods, property getters), which is not lowered yet: refused (row 15u40d).
    // `Comparable<Self>` is lowered: the boxed class implements it, and its `compareTo` bridge unboxes the
    // argument (derived from kotlinc 2.4.21 output, fixture `comparable15u40d`: `compareTo(Object)I` calls `compareTo-90DV6F4(I)I`).
    if symbol.supertypes.iter().any(|supertype| {
        !matches!(supertype, Type::Class { id, .. } if matches!(id.internal_name().as_str(), "kotlin/Any" | "kotlin/Comparable"))
    }) {
        return Err(format!(
            "value class {name}: a value class that implements an interface other than Comparable is not lowered yet (row 15u40d)"
        ));
    }
    let (interfaces, interface_metadata) =
        crate::class::interface_supertypes_in(&symbol.supertypes, facades, &[], &[])?;
    let signature =
        crate::class::class_signature("java/lang/Object", &symbol.supertypes, facades, &[], &[])?;
    // An override of `equals` or `hashCode` is not lowered yet. An override of `toString` is the class's
    // static `toString-impl` in place of the synthesized one (derived from kotlinc output, `Heading` of
    // the sweep program `c35`: the user's body is `toString-impl(I)`, the instance `toString()` calls it).
    if let Some(function) = checked
        .functions
        .iter()
        .find(|function| matches!(function.symbol.name.as_str(), "equals" | "hashCode"))
    {
        return Err(format!(
            "value class {name}: an override of {} is not lowered yet (row 15u39e4)",
            function.symbol.name
        ));
    }
    let overrides_to_string = checked
        .functions
        .iter()
        .any(|function| function.symbol.name == "toString" && function.symbol.params.is_empty());
    let line = checked.line;
    let reference = is_reference(descriptor);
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
        descriptor: descriptor.to_owned(),
        signature: None,
        constant: None::<Constant>,
        visible_annotations: Vec::new(),
        invisible_annotations: if reference {
            vec![annotation(NOT_NULL)]
        } else {
            Vec::new()
        },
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

    // `getValue()`: the underlying value, checked as non-null when it is a reference.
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
        descriptor.to_owned(),
    ));
    c.return_value(descriptor);
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_FINAL,
        &getter,
        format!("(){descriptor}"),
        c,
        end,
        if reference {
            vec![annotation(NOT_NULL)]
        } else {
            Vec::new()
        },
        Vec::new(),
    ));

    // The computed properties' getters: static methods over the underlying value (`getVersion-impl(I)I`),
    // whose metadata is a property with the getter's name (kotlinc writes no descriptor for it).
    let mut computed_signatures = Vec::new();
    // The getters and member functions, each with its methods and the lambdas it made, in declaration order (kotlinc
    // writes `plusOne-impl`, `getLazyish-impl`, `doubled-impl` in source order; derived from kotlinc output, probe
    // `target/probe-15u39e7/p5`). The lambdas are static methods of the class, after its other methods.
    let mut member_groups: Vec<(u32, Vec<MethodNode>, Vec<MethodNode>)> = Vec::new();
    for getter in &computed_getters {
        let fields = code::Fields {
            value_underlying: Some(descriptor.to_owned()),
            ..code::Fields::default()
        };
        let (method, produced, _) =
            crate::facade::lower_function(getter, facades, Some(&name), &fields)?;
        let property = computed
            .iter()
            .find(|property| {
                crate::mangle::getter_name(&property.name, &property.ty) == getter.symbol.name
            })
            .ok_or_else(|| format!("value class {name}: a computed property is unknown"))?;
        computed_signatures.push(property_signature_of(
            property,
            &method.name,
            &method.descriptor,
        )?);
        let line = property
            .declaration
            .map_or(0, |declaration| declaration.line);
        member_groups.push((line, vec![method], produced));
    }

    // The class's own member functions: each is a static method over the underlying value, named by its
    // mangling (`plus-Xx5qc34`) or `-impl` (`isNegative-impl`), lowered as any member, with `this` as its
    // first parameter (`Code::value_this`).
    let mut signatures = Vec::new();
    for function in &checked.functions {
        // The override of `Any.toString` is a library override, whose metadata has the return value status.
        let fields = code::Fields {
            value_underlying: Some(descriptor.to_owned()),
            library_return_status: if function.symbol.name == "toString"
                && function.symbol.params.is_empty()
            {
                RETURN_VALUE_STATUS
            } else {
                0
            },
            ..code::Fields::default()
        };
        let (method, produced, signature) =
            crate::facade::lower_function(function, facades, Some(&name), &fields)?;
        let wrapper = overrides_comparable(checked, function).then(|| {
            let names: Vec<String> = function
                .symbol
                .params
                .iter()
                .map(|parameter| parameter.name.clone())
                .collect();
            let line = function
                .symbol
                .declaration
                .map_or(0, |declaration| declaration.line);
            instance_override(&name, property, descriptor, &method, &names, line)
        });
        let line = function
            .symbol
            .declaration
            .map_or(0, |declaration| declaration.line);
        let mut group = vec![method];
        if let Some(wrapper) = wrapper {
            group.push(wrapper?);
        }
        member_groups.push((line, group, produced));
        signatures.push(signature);
    }
    // Stable sort: the members keep their order within one line.
    member_groups.sort_by_key(|(line, _, _)| *line);
    let mut lambdas = Vec::new();
    for (_, group, produced) in member_groups {
        methods.extend(group);
        lambdas.extend(produced);
    }

    // `toString-impl(value)`: `Name(value=...)`, unless the class declares its own.
    if !overrides_to_string {
        let mut c = Code::default();
        let start = c.new_label();
        c.mark(start);
        let slot = c.anonymous_parameter("arg0", descriptor, start);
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
        c.load(descriptor, slot);
        append_value(&mut c, descriptor);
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
            format!("({descriptor}){STRING}"),
            c,
            end,
            Vec::new(),
            Vec::new(),
        ));
    }

    // `toString()`.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.this_local(&name, start);
    // The class's own `toString` is written on its line, and its result is not null (derived from kotlinc output,
    // `Heading.toString()` of an override: `line 4: 0` and `@NotNull`).
    let override_line = checked
        .functions
        .iter()
        .find(|function| function.symbol.name == "toString" && function.symbol.params.is_empty())
        .map(|function| {
            function
                .symbol
                .declaration
                .map_or(0, |declaration| declaration.line)
        });
    if let Some(line) = override_line {
        c.line(line);
    }
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Field(
        op::GETFIELD,
        name.clone(),
        property.clone(),
        descriptor.to_owned(),
    ));
    c.insn(Insn::Method(
        op::INVOKESTATIC,
        name.clone(),
        "toString-impl".to_owned(),
        format!("({descriptor}){STRING}"),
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
        if override_line.is_some() {
            vec![annotation(NOT_NULL)]
        } else {
            Vec::new()
        },
        Vec::new(),
    ));

    // `hashCode-impl(value)`.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    let slot = c.anonymous_parameter("arg0", descriptor, start);
    match descriptor {
        STRING => {
            c.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            c.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/String".to_owned(),
                "hashCode".to_owned(),
                "()I".to_owned(),
                false,
            ));
        }
        "J" | "I" | "D" | "F" | "C" | "Z" | "S" | "B" => {
            // Derived from kotlinc output: `Long.hashCode(J)I`, `Integer.hashCode(I)I`, `Double.hashCode(D)I`,
            // `Float.hashCode(F)I`, `Character.hashCode(C)I`, `Boolean.hashCode(Z)I`, `Short.hashCode(S)I`,
            // `Byte.hashCode(B)I` (fixture `vcprim15u39e8`).
            c.load(descriptor, slot);
            let owner = wrapper_class(descriptor);
            c.insn(Insn::Method(
                op::INVOKESTATIC,
                owner.to_owned(),
                "hashCode".to_owned(),
                format!("({descriptor})I"),
                false,
            ));
        }
        _ => {
            // Derived from kotlinc output (`Row3`): `Arrays.hashCode([I)I`.
            c.load(descriptor, slot);
            c.insn(Insn::Method(
                op::INVOKESTATIC,
                "java/util/Arrays".to_owned(),
                "hashCode".to_owned(),
                format!("({descriptor})I"),
                false,
            ));
        }
    }
    c.return_value("I");
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_STATIC,
        "hashCode-impl",
        format!("({descriptor})I"),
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
        descriptor.to_owned(),
    ));
    c.insn(Insn::Method(
        op::INVOKESTATIC,
        name.clone(),
        "hashCode-impl".to_owned(),
        format!("({descriptor})I"),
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
    let slot_value = c.anonymous_parameter("arg0", descriptor, start);
    let slot_other = c.anonymous_parameter("other", OBJECT, start);
    let is_instance = c.new_label();
    let unequal = c.new_label();
    c.insn(Insn::Var(op::ALOAD, i32::from(slot_other)));
    c.insn(Insn::Type(op::INSTANCEOF, name.clone()));
    c.insn(Insn::Jump(op::IFNE, is_instance));
    c.push_int(0);
    c.return_value("I");
    c.mark(is_instance);
    c.insn(Insn::Var(op::ALOAD, i32::from(slot_other)));
    c.insn(Insn::Type(op::CHECKCAST, name.clone()));
    c.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        name.clone(),
        "unbox-impl".to_owned(),
        format!("(){descriptor}"),
        false,
    ));
    if reference {
        c.insn(Insn::Var(op::ALOAD, i32::from(slot_value)));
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
    } else {
        // The other value is stored in a temporary, and compared with the value (derived from kotlinc
        // output: `lstore_3; lload_0; lload_3; lcmp; ifeq`, `istore_2; iload_0; iload_2; if_icmpeq`).
        let temporary = c.temporary(descriptor);
        c.store(descriptor, temporary);
        c.load(descriptor, slot_value);
        c.load(descriptor, temporary);
        let equal = c.new_label();
        if compare_primitives(&mut c, descriptor) {
            c.insn(Insn::Jump(op::IFEQ, equal));
        } else {
            c.insn(Insn::Jump(op::IF_ICMPEQ, equal));
        }
        c.push_int(0);
        c.return_value("I");
        c.mark(equal);
    }
    c.push_int(1);
    c.return_value("I");
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_STATIC,
        "equals-impl",
        format!("({descriptor}{OBJECT})Z"),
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
    c.anonymous_parameter("other", OBJECT, start);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Field(
        op::GETFIELD,
        name.clone(),
        property.clone(),
        descriptor.to_owned(),
    ));
    c.insn(Insn::Var(op::ALOAD, 1));
    c.insn(Insn::Method(
        op::INVOKESTATIC,
        name.clone(),
        "equals-impl".to_owned(),
        format!("({descriptor}{OBJECT})Z"),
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
    let slot = c.anonymous_parameter(property, descriptor, start);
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
    c.load(descriptor, slot);
    c.insn(Insn::Field(
        op::PUTFIELD,
        name.clone(),
        property.clone(),
        descriptor.to_owned(),
    ));
    c.op(op::RETURN);
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PRIVATE | op::ACC_SYNTHETIC,
        "<init>",
        format!("({descriptor})V"),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // `constructor-impl(value)`: the value, checked as non-null when it is a reference. Its `init` blocks run
    // first, on a copy of the value in the next slot, which their reads of the property take; the copy is
    // returned (derived from kotlinc output, probes p1 to p6 of row 15u39e10i10: `iload_0; istore_1`, the
    // `init` statements, `iload_1; ireturn`; a `String` copies after its `checkNotNullParameter`).
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    let slot = c.anonymous_parameter(property, descriptor, start);
    if reference {
        c.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        c.insn(Insn::Ldc(Constant::String(property.clone())));
        c.insn(Insn::Method(
            op::INVOKESTATIC,
            INTRINSICS.to_owned(),
            "checkNotNullParameter".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    if checked.init_blocks.is_empty() {
        c.load(descriptor, slot);
    } else {
        // The lambdas of the constructor are `constructor_impl$lambda$N`, and its markers are named by the class
        // alone (`$i$a$-check-Code$1`), as an `init` of a class is (derived from kotlinc output, probes p8 and p10).
        c.owner = name.clone();
        c.function_name = "constructor_impl".to_owned();
        c.accessor_marker = Some(String::new());
        let copy = c.temporary(descriptor);
        c.load(descriptor, slot);
        c.store(descriptor, copy);
        for (_, _, body) in &checked.init_blocks {
            value_init_block(&mut c, facades, body, &name, property, descriptor, copy)?;
        }
        c.load(descriptor, copy);
        // A lambda that captures a value of the `init` is refused: kotlinc names the captured copy `$tmp0`
        // (probe p8, `constructor_impl$lambda$0(I)` with `$tmp0`), which is not written yet (row 15u39e10i10a).
        if c.lambdas
            .iter()
            .any(|lambda| !lambda.descriptor.starts_with("()"))
        {
            return Err(format!(
                "value class {name}: a lambda of an `init` that captures a value is not lowered yet (row 15u39e10i10a)"
            ));
        }
        // The lambdas that the `init` blocks made are static methods of the class, after the members' (kotlinc
        // writes `constructor_impl$lambda$0` last).
        lambdas.append(&mut c.lambdas);
    }
    c.return_value(descriptor);
    let end = c.new_label();
    c.mark(end);
    let (visible, parameter_annotations) = if reference {
        (vec![annotation(NOT_NULL)], vec![vec![annotation(NOT_NULL)]])
    } else {
        (Vec::new(), Vec::new())
    };
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_STATIC,
        "constructor-impl",
        format!("({descriptor}){descriptor}"),
        c,
        end,
        visible,
        parameter_annotations,
    ));

    // `constructor-impl$default(value, mask, marker)`: the primary constructor's default of the value, when the
    // mask's bit is set, then `constructor-impl`. Public, static and synthetic, with the line of the class and no
    // local variable table (derived from kotlinc output, probe 15u40j3 `W(val x: Int = 5)`: `iload_1; iconst_1;
    // iand; ifeq; iconst_5; istore_0; iload_0; invokestatic constructor-impl; ireturn`).
    if let Some(Some(default)) = checked.constructor_defaults.first() {
        let mut c = Code::default();
        c.owner = name.clone();
        c.set_names(&checked.super_locals);
        let start = c.new_label();
        c.mark(start);
        c.line(line);
        let value = c.temporary(descriptor);
        let mask = c.temporary("I");
        c.temporary(MARKER);
        c.end_parameters();
        let unchanged = c.new_label();
        c.load("I", mask);
        c.push_int(1);
        c.op(op::IAND);
        c.insn(Insn::Jump(op::IFEQ, unchanged));
        c.line(default.line());
        let pushed = code::default_value(&mut c, facades, default, descriptor, true)?;
        if pushed != descriptor {
            return Err(format!(
                "value class {name}: the default of the value does not have its type"
            ));
        }
        c.store(descriptor, value);
        c.mark(unchanged);
        c.line_mark(line);
        c.load(descriptor, value);
        c.insn(Insn::Method(
            op::INVOKESTATIC,
            name.clone(),
            "constructor-impl".to_owned(),
            format!("({descriptor}){descriptor}"),
            false,
        ));
        c.return_value(descriptor);
        let end = c.new_label();
        c.mark(end);
        methods.push(method(
            op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_SYNTHETIC,
            "constructor-impl$default",
            format!("({descriptor}I{MARKER}){descriptor}"),
            c,
            end,
            Vec::new(),
            Vec::new(),
        ));
    }

    // `box-impl(v)`: the class over the value.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    let slot = c.anonymous_parameter("v", descriptor, start);
    c.insn(Insn::Type(op::NEW, name.clone()));
    c.op(op::DUP);
    c.load(descriptor, slot);
    c.insn(Insn::Method(
        op::INVOKESPECIAL,
        name.clone(),
        "<init>".to_owned(),
        format!("({descriptor})V"),
        false,
    ));
    c.return_value(&class_descriptor);
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_STATIC | op::ACC_SYNTHETIC,
        "box-impl",
        format!("({descriptor}){class_descriptor}"),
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
        descriptor.to_owned(),
    ));
    c.return_value(descriptor);
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SYNTHETIC,
        "unbox-impl",
        format!("(){descriptor}"),
        c,
        end,
        Vec::new(),
        Vec::new(),
    ));

    // `equals-impl0(p1, p2)`: the underlying values are equal.
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    let first = c.anonymous_parameter("p1", descriptor, start);
    let second = c.anonymous_parameter("p2", descriptor, start);
    if reference {
        c.insn(Insn::Var(op::ALOAD, i32::from(first)));
        c.insn(Insn::Var(op::ALOAD, i32::from(second)));
        c.insn(Insn::Method(
            op::INVOKESTATIC,
            INTRINSICS.to_owned(),
            "areEqual".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
            false,
        ));
        c.return_value("I");
    } else {
        // Derived from kotlinc output: `lcmp; ifne; iconst_1; goto; iconst_0; ireturn` (`if_icmpne` for `I`).
        let unequal = c.new_label();
        let end_label = c.new_label();
        c.load(descriptor, first);
        c.load(descriptor, second);
        if compare_primitives(&mut c, descriptor) {
            c.insn(Insn::Jump(op::IFNE, unequal));
        } else {
            c.insn(Insn::Jump(op::IF_ICMPNE, unequal));
        }
        c.push_int(1);
        c.insn(Insn::Jump(op::GOTO, end_label));
        c.mark(unequal);
        c.push_int(0);
        c.mark(end_label);
        c.return_value("I");
    }
    let end = c.new_label();
    c.mark(end);
    methods.push(method(
        op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_STATIC,
        "equals-impl0",
        format!("({descriptor}{descriptor})Z"),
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
        class_name: class_name.to_owned(),
        nullable: false,
        type_parameter: None,
        arguments: Vec::new(),
        // The primary constructor's parameter declares its default value, when it has one (derived from kotlinc
        // output, probe 15u40j3: the metadata's value parameter has flag `2`, declares-default).
        declares_default: checked
            .constructor_defaults
            .first()
            .is_some_and(Option::is_some),
    };
    let constructor = ConstructorSignature {
        parameters: vec![parameter],
        parameter_outer_arguments: Vec::new(),
        descriptor: format!("({descriptor}){descriptor}"),
        jvm_name: Some("constructor-impl".to_owned()),
        flags: DEFAULT_FLAGS,
        annotations: Vec::new(),
    };
    let property_signature = PropertySignature {
        receiver_outer_arguments: Vec::new(),
        outer_arguments: Vec::new(),
        delegate_method: None,
        type_parameter_offset: 0,
        type_parameters: Vec::new(),
        enum_constructor: false,
        enhanced: false,
        order: 0,
        declared: 0,
        has_field: true,
        receiver: None,
        field_name: None,
        explicit_accessor_flags: false,
        setter_flags: 0,
        setter_parameter: None,
        getter_flags: 0,
        arguments: Vec::new(),
        type_parameter: None,
        field_descriptor: None,
        flags: 0,
        name: property.clone(),
        class_name: class_name.to_owned(),
        nullable: false,
        alias: None,
        extension: false,
        flexible: None,
        backing_field_annotations: Vec::new(),
        jvm_flags: 0,
        getter_name: getter.clone(),
        getter_descriptor: format!("(){descriptor}"),
        setter_name: String::new(),
        setter_descriptor: String::new(),
        annotations: Vec::new(),
        synthetic_method: None,
    };
    let mut functions = signatures;
    functions.extend([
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
            format!("({descriptor}{OBJECT})Z"),
        ),
        mangled_function(
            "hashCode",
            Vec::new(),
            "kotlin/Int",
            0,
            "hashCode-impl",
            format!("({descriptor})I"),
        ),
    ]);
    if !overrides_to_string {
        functions.push(mangled_function(
            "toString",
            Vec::new(),
            "kotlin/String",
            0,
            "toString-impl",
            format!("({descriptor}){STRING}"),
        ));
    }
    let mut property_signatures = vec![property_signature];
    property_signatures.extend(computed_signatures);
    let (d1, d2) = encode_class(
        &name,
        DEFAULT_FLAGS + HAS_ANNOTATIONS + VALUE_CLASS,
        "kotlin/Any",
        &[],
        None,
        None,
        false,
        &interface_metadata,
        0,
        Some(&constructor),
        &[],
        &property_signatures,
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
        &[],
    );
    // The bridges of the overrides of the interfaces come last (`compareTo(Object)I` after the members, derived from
    // kotlinc output).
    crate::class::override_bridges(checked, &name, &mut methods, false)?;
    methods.extend(lambdas);
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER,
        name,
        signature,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces,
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

/// Whether a member of a value class overrides `Comparable.compareTo`, which the boxed class implements.
fn overrides_comparable(
    checked: &CheckedClass<'_>,
    function: &kt_front::check::CheckedFunction<'_>,
) -> bool {
    checked.overrides.iter().any(|(own, overridden)| {
        std::rc::Rc::ptr_eq(own, &function.symbol)
            && matches!(&overridden.owner, kt_front::symbols::Owner::Class(class) if class.internal_name() == "kotlin/Comparable")
    })
}

/// The instance method of a value class's override of an interface member, which calls the static `-impl` method with
/// the underlying value of `this` as its first argument. Derived from kotlinc 2.4.21 output (fixture `comparable15u40d`):
/// `compareTo-90DV6F4(I)I` is `aload_0; getfield raw; iload_1; invokestatic compareTo-90DV6F4(II)I; ireturn`, `public`,
/// on the first line of its body. A reference parameter is checked first, as the static method checks it
/// (`checkNotNullParameter(other, "other")`, derived from kotlinc output, fixture `comparable15u40d`). An array one is not lowered yet
/// (row 15u40d2).
fn instance_override(
    class: &str,
    property: &str,
    underlying: &str,
    method: &MethodNode,
    names: &[String],
    line: u32,
) -> Result<MethodNode, String> {
    let parameters = crate::class::descriptor_parameters(&method.descriptor);
    let (first, rest) = parameters.split_first().ok_or_else(|| {
        format!(
            "value class {class}: {} takes no underlying value",
            method.name
        )
    })?;
    if first != underlying || rest.iter().any(|parameter| parameter.starts_with('[')) {
        return Err(format!(
            "value class {class}: an override {} with an array parameter is not lowered yet (row 15u40d2)",
            method.name
        ));
    }
    let close = method.descriptor.rfind(')').unwrap_or(0);
    let result = method.descriptor[close + 1..].to_owned();
    let mut c = Code::default();
    let start = c.new_label();
    c.mark(start);
    c.this_local(class, start);
    let mut slots = Vec::new();
    for (index, parameter) in rest.iter().enumerate() {
        let fallback = format!("p{}", index + 2);
        let local_name = names.get(index).unwrap_or(&fallback);
        slots.push(c.anonymous_parameter(local_name, parameter, start));
    }
    for ((index, parameter), slot) in rest.iter().enumerate().zip(&slots) {
        if is_reference(parameter) {
            let fallback = format!("p{}", index + 2);
            let local_name = names.get(index).unwrap_or(&fallback);
            c.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
            c.insn(Insn::Ldc(Constant::String(local_name.clone())));
            c.insn(Insn::Method(
                op::INVOKESTATIC,
                INTRINSICS.to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    c.line(line);
    c.insn(Insn::Var(op::ALOAD, 0));
    c.insn(Insn::Field(
        op::GETFIELD,
        class.to_owned(),
        property.to_owned(),
        underlying.to_owned(),
    ));
    for (parameter, slot) in rest.iter().zip(&slots) {
        c.load(parameter, *slot);
    }
    c.insn(Insn::Method(
        op::INVOKESTATIC,
        class.to_owned(),
        method.name.clone(),
        method.descriptor.clone(),
        false,
    ));
    c.return_value(&result);
    let end = c.new_label();
    c.mark(end);
    // A reference parameter is `@NotNull`, as the static method's (derived from kotlinc output, fixture `comparable15u40d`).
    let parameter_annotations = rest
        .iter()
        .map(|parameter| {
            if is_reference(parameter) {
                vec![annotation(NOT_NULL)]
            } else {
                Vec::new()
            }
        })
        .collect();
    Ok(crate::data::method(
        op::ACC_PUBLIC,
        &method.name,
        format!("({}){result}", rest.concat()),
        c,
        end,
        Vec::new(),
        parameter_annotations,
    ))
}

/// A computed property of a value class: a property with no field, whose getter is the static `-impl`
/// method of the class (`version` with `getVersion-impl`). Derived from kotlinc output (fixture
/// `value15u39e1`: `getVersion-impl` with the descriptor `(I)I`, which the string table shares).
fn property_signature_of(
    property: &kt_front::symbols::PropertySymbol<'_>,
    getter_name: &str,
    getter_descriptor: &str,
) -> Result<PropertySignature, String> {
    Ok(PropertySignature {
        receiver_outer_arguments: Vec::new(),
        delegate_method: None,
        type_parameter_offset: 0,
        type_parameters: Vec::new(),
        enum_constructor: false,
        enhanced: false,
        order: property
            .declaration
            .map_or(0, |declaration| declaration.order),
        declared: property
            .declaration
            .map_or(0, |declaration| declaration.line),
        has_field: false,
        receiver: None,
        field_name: None,
        explicit_accessor_flags: false,
        setter_flags: 0,
        setter_parameter: None,
        getter_flags: 0x40 | (crate::class::visibility_bits(property.visibility) << 1),
        arguments: code::type_argument_refs(&[], &[], &property.ty)?,
        outer_arguments: code::outer_type_argument_refs(&[], &[], &property.ty)?,
        type_parameter: None,
        field_descriptor: None,
        flags: 0,
        name: property.name.clone(),
        class_name: code::metadata_class(&property.ty)?,
        nullable: code::is_marked_nullable(&property.ty),
        alias: code::type_alias_ref(&[], &[], &property.ty)?,
        extension: property.ty.is_extension_function(),
        flexible: code::flexible_type_ref(&[], &[], &property.ty)?,
        backing_field_annotations: Vec::new(),
        jvm_flags: 0,
        getter_name: getter_name.to_owned(),
        getter_descriptor: getter_descriptor.to_owned(),
        setter_name: String::new(),
        setter_descriptor: String::new(),
        annotations: Vec::new(),
        synthetic_method: None,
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

/// Appends the value on the stack. An array is appended as `Arrays.toString` of it (derived from kotlinc
/// output: `Row3.toString-impl`).
fn append_value(code: &mut Code<'_>, descriptor: &str) {
    if descriptor.starts_with('[') {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "java/util/Arrays".to_owned(),
            "toString".to_owned(),
            format!("({descriptor}){STRING}"),
            false,
        ));
        append(code, STRING);
    } else if matches!(descriptor, "S" | "B") {
        // `StringBuilder` has no `append(S)` or `append(B)`: kotlinc appends them as `int` (fixture `vcprim15u39e8`).
        append(code, "I");
    } else {
        append(code, descriptor);
    }
}

/// The wrapper class of a primitive underlying value, the owner of its static `hashCode` (`Integer.hashCode(I)I`).
fn wrapper_class(descriptor: &str) -> &'static str {
    match descriptor {
        "J" => "java/lang/Long",
        "D" => "java/lang/Double",
        "F" => "java/lang/Float",
        "C" => "java/lang/Character",
        "Z" => "java/lang/Boolean",
        "S" => "java/lang/Short",
        "B" => "java/lang/Byte",
        _ => "java/lang/Integer",
    }
}

/// The comparison of two primitive values for `equals`, as the jump that is taken when they differ, or `None`
/// for a comparison of `int`s (`if_icmpne`/`if_icmpeq`). Derived from kotlinc output: `lcmp`, and
/// `Double.compare`/`Float.compare` (`ifeq`/`ifne` on the result).
fn compare_primitives(code: &mut Code<'_>, descriptor: &str) -> bool {
    match descriptor {
        "J" => {
            code.op(op::LCMP);
            true
        }
        "D" | "F" => {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                wrapper_class(descriptor).to_owned(),
                "compare".to_owned(),
                format!("({descriptor}{descriptor})I"),
                false,
            ));
            true
        }
        _ => false,
    }
}

/// Runs one `init` block of a value class inside `constructor-impl`: its statements, with the constructor's
/// parameter (the body's local of the property's name) read from `copy`. No line of the block, no `nop` and no
/// line at its end (derived from kotlinc output, probe p1 of row 15u39e10i10: `line 4` is the `require` line and
/// the method has no entry before it).
fn value_init_block<'a>(
    c: &mut Code<'a>,
    facades: &Module<'a>,
    body: &kt_front::fir::Body<'a>,
    class: &str,
    property: &str,
    descriptor: &str,
    copy: u16,
) -> Result<(), String> {
    c.set_names(&body.locals);
    if let Some(id) = body.locals.iter().position(|local| {
        local.name == property && local.kind == kt_front::fir::LocalKind::Parameter
    }) {
        c.alias(id as kt_front::fir::LocalId, copy, descriptor);
    }
    // The block's locals are not closed at its end: they last to the end of `constructor-impl`, which returns the
    // copy after them (derived from kotlinc output, probe p8: `show` in slot 2 runs from 9 to the method's end).
    // A statement that is not lowered (`this` of the class, which the static `constructor-impl` has not) is refused
    // with this row (row 15u39e10i10b), never dropped.
    let result = match &body.body {
        Some(kt_front::fir::Expr::Block { statements, .. }) => statements
            .iter()
            .try_for_each(|statement| code::statement(c, facades, statement)),
        Some(other) => code::statement(c, facades, &kt_front::fir::Statement::Expr(other.clone())),
        None => Ok(()),
    };
    result.map_err(|error| {
        format!("value class {class}: an `init` statement is not lowered yet (row 15u39e10i10b): {error}")
    })?;
    Ok(())
}

fn capitalize(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
