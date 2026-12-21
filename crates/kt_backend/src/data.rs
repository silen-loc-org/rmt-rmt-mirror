//! The members that kotlinc generates for a `data class`: the `componentN` functions, `copy` with its
//! synthetic `copy$default`, `toString`, `hashCode` and `equals`, and the metadata of those members.
//! The properties are non-null: a primitive, a `String`, another class, or a type parameter.

use std::rc::Rc;

use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{AnnotationNode, Insn, MethodNode};
use kt_front::symbols::{PropertySymbol, Visibility};
use kt_front::types::Type;
use kt_metadata::{
    DATA_CLASS, DEFAULT_FLAGS, FunctionSignature, OPEN_MODALITY, OPERATOR_FUNCTION,
    PRIVATE_VISIBILITY, RETURN_VALUE_STATUS, SYNTHESIZED_MEMBER, TypeArgRef, TypeParamRef,
    ValueParameter,
};

use crate::code::{self, Code, TypeScope};
use crate::facade::{annotation, nullability};
use crate::module::Module;

const NOT_NULL: &str = "Lorg/jetbrains/annotations/NotNull;";
const NULLABLE: &str = "Lorg/jetbrains/annotations/Nullable;";
const STRING: &str = "Ljava/lang/String;";
const STRING_BUILDER: &str = "java/lang/StringBuilder";
/// The largest number of values kotlinc appends to one `StringBuilder` chain.
const MAX_STRING_CONCAT_DEPTH: usize = 23;

/// The class flag of a data class, which kotlinc records in the metadata.
pub const CLASS_FLAG: i32 = DATA_CLASS;

/// The descriptor of a property of a data class: `I`, `Ljava/lang/Long;` for a nullable `Long`, or a
/// reference. Other types are not lowered yet.
fn property_descriptor<'a>(property: &PropertySymbol<'a>) -> Result<String, String> {
    let descriptor = code::descriptor(&property.ty)?;
    if matches!(&property.ty, Type::Class { nullable: true, .. })
        && crate::mangle::is_value(&property.ty)
    {
        return Err(format!(
            "data class property {}: a nullable value class is not lowered yet",
            property.name
        ));
    }
    let supported = matches!(&property.ty, Type::Class { .. } | Type::Param { .. });
    if supported {
        Ok(descriptor)
    } else {
        Err(format!(
            "data class property {}: only class and type parameter properties are lowered yet",
            property.name
        ))
    }
}

/// The value class of a non-null property that is a value class (of the module or of a library): the
/// data class members call its `-impl` statics with the underlying value, as kotlinc does
/// (`EventId.toString-impl(J)`, `EventId.hashCode-impl(J)`, `EventId.equals-impl0(JJ)`; derived from
/// kotlinc output, probe `p8` of row 15u39e10a2b1).
fn value_owner(ty: &Type) -> Option<String> {
    match ty {
        Type::Class {
            id,
            nullable: false,
            ..
        } if crate::mangle::is_value(ty) => Some(id.internal_name()),
        _ => None,
    }
}

/// The mangling suffix of `componentN` (its result is mangled: `component1-qtbdKIM`) and of `copy` and
/// `copy$default` (over the parameters: `copy-1oXl--0`). Derived from kotlinc output (probe `p8`).
fn component_suffix(ty: &Type) -> Option<String> {
    crate::mangle::suffix(std::iter::empty::<&Type>(), ty)
}

fn copy_suffix<'a>(properties: &[Rc<PropertySymbol<'a>>]) -> Option<String> {
    crate::mangle::suffix(
        properties.iter().map(|property| &property.ty),
        &Type::unit(),
    )
}

/// Whether a value of the type is a non-null reference, which kotlinc checks and annotates.
// Derived from kotlinc 2.4.21 output, sweep `d22` (upstream source not fetched): `Labeled<T : Comparable<T>>.copy`
// checks `value`, a type parameter whose bound is not null, as a non-null reference.
fn non_null_reference(ty: &Type) -> bool {
    let non_null = match ty {
        Type::Class { nullable, .. } => !*nullable,
        Type::Param { .. } => !code::is_nullable(ty),
        _ => false,
    };
    non_null && code::descriptor(ty).is_ok_and(|descriptor| descriptor.starts_with('L'))
}

/// Whether a property's value may be null (a nullable type or a type parameter whose bounds admit
/// `null`), which `hashCode` checks. A type parameter with a non-null bound is hashed directly
/// (derived from kotlinc output, sweep `d22`: `Labeled.hashCode` has no null check on `value`).
fn may_be_null(ty: &Type) -> bool {
    match ty {
        Type::Param { .. } => code::is_nullable(ty),
        Type::Class { nullable, .. } => *nullable,
        _ => false,
    }
}

/// The owner of the `hashCode` that a property's value is hashed with, as kotlinc picks it: a
/// `String` is a `String`, a boxed primitive, an interface or `Any` is an `Object`, and another class
/// is its own (`Tag.hashCode`).
fn hash_owner<'a>(module: &Module<'a>, ty: &Type, descriptor: &str) -> Result<String, String> {
    const BOXED: [&str; 8] = [
        "Ljava/lang/Integer;",
        "Ljava/lang/Long;",
        "Ljava/lang/Double;",
        "Ljava/lang/Float;",
        "Ljava/lang/Boolean;",
        "Ljava/lang/Character;",
        "Ljava/lang/Short;",
        "Ljava/lang/Byte;",
    ];
    if descriptor == STRING {
        return Ok("java/lang/String".to_owned());
    }
    match ty {
        Type::Class { id, .. }
            if id.internal_name() != "kotlin/Any"
                && !BOXED.contains(&descriptor)
                && !code::owner_is_interface(module, id) =>
        {
            Ok(code::jvm_name(&id.internal_name()))
        }
        _ => Ok("java/lang/Object".to_owned()),
    }
}

/// The `Signature` of a member's type that is generic (a class with type arguments, or a type
/// parameter), in the scope of the class.
fn generic_member_signature(ty: &Type, scope: &TypeScope) -> Result<Option<String>, String> {
    let generic = code::has_type_arguments(ty) || code::scoped_type_parameter(ty, scope).is_some();
    if generic {
        code::generic_descriptor(ty, scope).map(Some)
    } else {
        Ok(None)
    }
}

pub(crate) fn method(
    access: i32,
    name: &str,
    descriptor: String,
    code: Code,
    end: usize,
    invisible_annotations: Vec<AnnotationNode>,
    invisible_parameter_annotations: Vec<Vec<AnnotationNode>>,
) -> MethodNode {
    let invisible_parameter_annotations = if invisible_parameter_annotations
        .iter()
        .any(|annotations| !annotations.is_empty())
    {
        invisible_parameter_annotations
    } else {
        Vec::new()
    };
    MethodNode {
        access,
        name: name.to_owned(),
        descriptor,
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations,
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations,
        code: Some(code.finish(end)),
    }
}

/// The members of a data class, in kotlinc's order: `componentN` for each property, `copy`,
/// `copy$default`, `toString`, `hashCode` and `equals` (skipping any of the last three already
/// declared on the class).
pub fn members<'a>(
    class: &str,
    properties: &[Rc<PropertySymbol<'a>>],
    declared: &[kt_front::check::CheckedFunction<'a>],
    scope: &TypeScope,
    module: &Module<'a>,
) -> Result<Vec<MethodNode>, String> {
    let has_to_string = declared
        .iter()
        .any(|f| f.symbol.name == "toString" && f.symbol.params.is_empty());
    let has_hash_code = declared
        .iter()
        .any(|f| f.symbol.name == "hashCode" && f.symbol.params.is_empty());
    let has_equals = declared
        .iter()
        .any(|f| f.symbol.name == "equals" && f.symbol.params.len() == 1);
    let descriptors = properties
        .iter()
        .map(|property| property_descriptor(property))
        .collect::<Result<Vec<_>, _>>()?;
    let mut methods = Vec::new();
    for (index, (property, descriptor)) in properties.iter().zip(&descriptors).enumerate() {
        let signature = generic_member_signature(&property.ty, scope)?;
        let mut method = component(
            class,
            index,
            &property.name,
            &property.ty,
            descriptor,
            signature,
        );
        // A `componentN` of a private property is private and has no nullability annotation;
        // an internal property's `componentN` is mangled with the module suffix.
        if let Some(suffix) = component_suffix(&property.ty) {
            method.name = format!("{}-{suffix}", method.name);
        }
        if property.visibility == Visibility::Private {
            method.access = op::ACC_PRIVATE | op::ACC_FINAL;
            method.invisible_annotations.clear();
        } else if property.visibility == Visibility::Internal {
            method.name = format!("{}${}", method.name, module.module_suffix());
        }
        methods.push(method);
    }
    let copy_name = match copy_suffix(properties) {
        Some(suffix) => format!("copy-{suffix}"),
        None => "copy".to_owned(),
    };
    methods.push(copy(
        class,
        properties,
        &descriptors,
        scope,
        module,
        &copy_name,
    )?);
    methods.push(copy_default(class, properties, &descriptors, &copy_name));
    if !has_to_string {
        methods.push(to_string(class, properties, &descriptors));
    }
    if !has_hash_code {
        methods.push(hash_code(class, properties, &descriptors, module)?);
    }
    if !has_equals {
        methods.push(equals(class, properties, &descriptors, module));
    }
    Ok(methods)
}

/// `public final T componentN() { return this.name; }`, without line numbers.
fn component(
    class: &str,
    index: usize,
    name: &str,
    ty: &Type,
    descriptor: &str,
    signature: Option<String>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::GETFIELD,
        class.to_owned(),
        name.to_owned(),
        descriptor.to_owned(),
    ));
    code.return_value(descriptor);
    let end = code.new_label();
    code.mark(end);
    let annotations = nullability(ty).map(annotation).into_iter().collect();
    let mut method = method(
        op::ACC_PUBLIC | op::ACC_FINAL,
        &format!("component{}", index + 1),
        format!("(){descriptor}"),
        code,
        end,
        annotations,
        Vec::new(),
    );
    method.signature = signature.map(|signature| format!("(){signature}"));
    method
}

fn parameters_descriptor(descriptors: &[String]) -> String {
    descriptors.concat()
}

/// `public final C copy(T1 a, ...)`: a `String` parameter is null-checked, and the class is built
/// from the parameters.
fn copy<'a>(
    class: &str,
    properties: &[Rc<PropertySymbol<'a>>],
    descriptors: &[String],
    scope: &TypeScope,
    module: &Module<'a>,
    copy_name: &str,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let mut slots = Vec::new();
    let mut parameter_annotations = Vec::new();
    for (property, descriptor) in properties.iter().zip(descriptors) {
        slots.push(code.anonymous_parameter(&property.name, descriptor, start));
        parameter_annotations.push(
            nullability(&property.ty)
                .map(annotation)
                .into_iter()
                .collect(),
        );
    }
    for ((property, _), slot) in properties.iter().zip(descriptors).zip(&slots) {
        if non_null_reference(&property.ty) {
            code.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
            code.insn(Insn::Ldc(Constant::String(property.name.clone())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    code.insn(Insn::Type(op::NEW, class.to_owned()));
    code.op(op::DUP);
    for (descriptor, slot) in descriptors.iter().zip(&slots) {
        code.load(descriptor, *slot);
    }
    // A value class parameter marks the constructor: the call goes to the synthetic constructor with a
    // `null` marker, as kotlinc writes it (derived from kotlinc output, probe `p8`).
    let marked = crate::mangle::constructor_marked(properties.iter().map(|property| &property.ty));
    if marked {
        code.op(op::ACONST_NULL);
    }
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        class.to_owned(),
        "<init>".to_owned(),
        if marked {
            format!(
                "({}Lkotlin/jvm/internal/DefaultConstructorMarker;)V",
                parameters_descriptor(descriptors)
            )
        } else {
            format!("({})V", parameters_descriptor(descriptors))
        },
        false,
    ));
    code.return_value(&format!("L{class};"));
    let end = code.new_label();
    code.mark(end);
    let mut method = method(
        op::ACC_PUBLIC | op::ACC_FINAL,
        copy_name,
        format!("({})L{class};", parameters_descriptor(descriptors)),
        code,
        end,
        vec![annotation(NOT_NULL)],
        parameter_annotations,
    );
    method.signature = copy_signature(class, properties, scope, module)?;
    Ok(method)
}

/// The `Signature` of `copy` when a parameter is generic or the class has type parameters: its
/// parameters in their generic form, and the class with its own type parameters as arguments.
fn copy_signature<'a>(
    class: &str,
    properties: &[Rc<PropertySymbol<'a>>],
    scope: &TypeScope,
    module: &Module<'a>,
) -> Result<Option<String>, String> {
    let generic = !scope.is_empty()
        || properties
            .iter()
            .any(|property| matches!(generic_member_signature(&property.ty, scope), Ok(Some(_))));
    if !generic {
        return Ok(None);
    }
    let mut text = String::from("(");
    for property in properties {
        text.push_str(&code::parameter_generic_descriptor(
            &property.ty,
            scope,
            module,
        )?);
    }
    text.push_str(&format!(")L{class}"));
    if !scope.is_empty() {
        text.push('<');
        for (_, name) in scope {
            text.push_str(&format!("T{name};"));
        }
        text.push('>');
    }
    text.push(';');
    Ok(Some(text))
}

/// `public static synthetic C copy$default(C self, T1 a, ..., int mask, Object marker)`: each
/// property the mask leaves unchanged is read from `self`, then `copy` is called. The parameters
/// have no names in the table, as kotlinc writes them.
fn copy_default<'a>(
    class: &str,
    properties: &[Rc<PropertySymbol<'a>>],
    descriptors: &[String],
    copy_name: &str,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    let this = code.temporary(&format!("L{class};"));
    let slots: Vec<u16> = descriptors
        .iter()
        .map(|descriptor| code.temporary(descriptor))
        .collect();
    let mask = code.temporary("I");
    let _marker = code.temporary("Ljava/lang/Object;");
    for (index, (property, descriptor)) in properties.iter().zip(descriptors).enumerate() {
        let unchanged = code.new_label();
        code.load("I", mask);
        code.push_int(1 << index);
        code.op(op::IAND);
        code.insn(Insn::Jump(op::IFEQ, unchanged));
        code.load(&format!("L{class};"), this);
        code.insn(Insn::Field(
            op::GETFIELD,
            class.to_owned(),
            property.name.clone(),
            descriptor.clone(),
        ));
        code.store(descriptor, slots[index]);
        code.mark(unchanged);
    }
    code.load(&format!("L{class};"), this);
    for (descriptor, slot) in descriptors.iter().zip(&slots) {
        code.load(descriptor, *slot);
    }
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        class.to_owned(),
        copy_name.to_owned(),
        format!("({})L{class};", parameters_descriptor(descriptors)),
        false,
    ));
    code.return_value(&format!("L{class};"));
    let end = code.new_label();
    code.mark(end);
    let mut descriptor_all = format!("(L{class};");
    descriptor_all.push_str(&parameters_descriptor(descriptors));
    descriptor_all.push_str("ILjava/lang/Object;)");
    descriptor_all.push_str(&format!("L{class};"));
    method(
        op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_SYNTHETIC,
        &format!("{copy_name}$default"),
        descriptor_all,
        code,
        end,
        Vec::new(),
        Vec::new(),
    )
}

/// `public String toString()`: `C(a=1, b=x)`, each property with its name, then the `)`.
fn to_string<'a>(
    class: &str,
    properties: &[Rc<PropertySymbol<'a>>],
    descriptors: &[String],
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    // The simple name of a nested class follows its `$`.
    let simple = class.rsplit(['/', '$']).next().unwrap_or(class);
    code.insn(Insn::Type(op::NEW, STRING_BUILDER.to_owned()));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        STRING_BUILDER.to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    // The appended values: the label and value of each property, then `)`.
    enum Unit<'p> {
        Label(String),
        Value(&'p str, &'p String, Option<String>),
        Close,
    }
    let mut units: Vec<Unit<'_>> = Vec::new();
    for (index, (property, descriptor)) in properties.iter().zip(descriptors).enumerate() {
        units.push(Unit::Label(if index == 0 {
            format!("{simple}({}=", property.name)
        } else {
            format!(", {}=", property.name)
        }));
        units.push(Unit::Value(
            &property.name,
            descriptor,
            value_owner(&property.ty),
        ));
    }
    units.push(Unit::Close);
    // 23 values or more are appended to a temporary builder, 23 at a time, as kotlinc splits them.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmStringConcatenationLowering.kt:lowerConcatenationPlain
    let windowed = units.len() >= MAX_STRING_CONCAT_DEPTH;
    if windowed {
        code.insn(Insn::Var(op::ASTORE, 1));
    }
    let count = units.len();
    for (index, unit) in units.into_iter().enumerate() {
        if windowed && index.is_multiple_of(MAX_STRING_CONCAT_DEPTH) {
            code.insn(Insn::Var(op::ALOAD, 1));
        }
        match unit {
            Unit::Label(label) => {
                code.insn(Insn::Ldc(Constant::String(label)));
                append(&mut code, STRING);
            }
            Unit::Value(name, descriptor, owner) => {
                code.insn(Insn::Var(op::ALOAD, 0));
                code.insn(Insn::Field(
                    op::GETFIELD,
                    class.to_owned(),
                    name.to_owned(),
                    descriptor.clone(),
                ));
                if let Some(owner) = owner {
                    code.insn(Insn::Method(
                        op::INVOKESTATIC,
                        owner,
                        "toString-impl".to_owned(),
                        format!("({descriptor})Ljava/lang/String;"),
                        false,
                    ));
                    append(&mut code, "Ljava/lang/Object;");
                } else {
                    append(&mut code, descriptor);
                }
            }
            Unit::Close => {
                code.push_int(i32::from(b')'));
                append(&mut code, "C");
            }
        }
        if windowed
            && (index % MAX_STRING_CONCAT_DEPTH == MAX_STRING_CONCAT_DEPTH - 1
                || index + 1 == count)
        {
            code.op(op::POP);
        }
    }
    if windowed {
        code.insn(Insn::Var(op::ALOAD, 1));
    }
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        STRING_BUILDER.to_owned(),
        "toString".to_owned(),
        "()Ljava/lang/String;".to_owned(),
        false,
    ));
    code.return_value(STRING);
    let end = code.new_label();
    code.mark(end);
    method(
        op::ACC_PUBLIC,
        "toString",
        "()Ljava/lang/String;".to_owned(),
        code,
        end,
        vec![annotation(NOT_NULL)],
        Vec::new(),
    )
}

/// `StringBuilder.append` of a value of the descriptor: a primitive has its own overload, a `String`
/// is appended as one, and any other reference as an `Object`.
fn append<'a>(code: &mut Code<'a>, descriptor: &str) {
    let parameter = match descriptor {
        "I" | "C" | "J" | "D" | "F" | "Z" => descriptor,
        STRING => STRING,
        _ => "Ljava/lang/Object;",
    };
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        STRING_BUILDER.to_owned(),
        "append".to_owned(),
        format!("({parameter})Ljava/lang/StringBuilder;"),
        false,
    ));
}

/// `public int hashCode()`: `31 * h + hash(property)` over the properties, from the first one's
/// hash, which is kept in `result`.
fn hash_code<'a>(
    class: &str,
    properties: &[Rc<PropertySymbol<'a>>],
    descriptors: &[String],
    module: &Module<'a>,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    // The hash of the properties is kept in a local only when there are several, as kotlinc returns the
    // hash of one property directly.
    let result = (properties.len() > 1).then(|| code.temporary("I"));
    for (index, (property, descriptor)) in properties.iter().zip(descriptors).enumerate() {
        if index > 0 {
            if let Some(result) = result {
                code.load("I", result);
            }
            code.push_int(31);
            code.op(op::IMUL);
        }
        let nullable = may_be_null(&property.ty);
        let owner = hash_owner(module, &property.ty, descriptor)?;
        let nonnull = code.new_label();
        let done = code.new_label();
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Field(
            op::GETFIELD,
            class.to_owned(),
            property.name.clone(),
            descriptor.clone(),
        ));
        if nullable {
            // A null value hashes to 0, as kotlinc writes it.
            code.insn(Insn::Jump(op::IFNONNULL, nonnull));
            code.push_int(0);
            code.insn(Insn::Jump(op::GOTO, done));
            code.mark(nonnull);
            code.insn(Insn::Var(op::ALOAD, 0));
            code.insn(Insn::Field(
                op::GETFIELD,
                class.to_owned(),
                property.name.clone(),
                descriptor.clone(),
            ));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                owner,
                "hashCode".to_owned(),
                "()I".to_owned(),
                false,
            ));
            code.mark(done);
        } else if let Some(value) = value_owner(&property.ty) {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                value,
                "hashCode-impl".to_owned(),
                format!("({descriptor})I"),
                false,
            ));
        } else {
            hash_of_value(&mut code, descriptor, &owner);
        }
        if index > 0 {
            code.op(op::IADD);
        }
        let Some(result) = result else {
            continue;
        };
        code.store("I", result);
        if index == 0 {
            let after_first = code.here();
            code.name_local("result", "I", result, after_first);
        }
    }
    if let Some(result) = result {
        code.load("I", result);
    }
    code.return_value("I");
    let end = code.new_label();
    code.mark(end);
    Ok(method(
        op::ACC_PUBLIC,
        "hashCode",
        "()I".to_owned(),
        code,
        end,
        Vec::new(),
        Vec::new(),
    ))
}

/// The `hashCode` of the value on the stack, as its wrapper class computes it for a primitive.
fn hash_of_value<'a>(code: &mut Code<'a>, descriptor: &str, owner: &str) {
    let (owner, method, parameter) = match descriptor {
        "I" => ("java/lang/Integer", "hashCode", "I"),
        "J" => ("java/lang/Long", "hashCode", "J"),
        "D" => ("java/lang/Double", "hashCode", "D"),
        "F" => ("java/lang/Float", "hashCode", "F"),
        "Z" => ("java/lang/Boolean", "hashCode", "Z"),
        "C" => ("java/lang/Character", "hashCode", "C"),
        _ => (owner, "hashCode", ""),
    };
    if parameter.is_empty() {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            owner.to_owned(),
            method.to_owned(),
            "()I".to_owned(),
            false,
        ));
    } else {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.to_owned(),
            method.to_owned(),
            format!("({parameter})I"),
            false,
        ));
    }
}

/// `public boolean equals(Object other)`: identity, then the class, then each property in turn.
fn equals<'a>(
    class: &str,
    properties: &[Rc<PropertySymbol<'a>>],
    descriptors: &[String],
    module: &Module<'a>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let _other = code.anonymous_parameter("other", "Ljava/lang/Object;", start);
    let this_descriptor = format!("L{class};");
    let different = code.new_label();
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Var(op::ALOAD, 1));
    code.insn(Insn::Jump(op::IF_ACMPNE, different));
    code.push_int(1);
    code.return_value("I");
    code.mark(different);
    let other_class = code.new_label();
    code.insn(Insn::Var(op::ALOAD, 1));
    code.insn(Insn::Type(op::INSTANCEOF, class.to_owned()));
    code.insn(Insn::Jump(op::IFNE, other_class));
    code.push_int(0);
    code.return_value("I");
    code.mark(other_class);
    code.insn(Insn::Var(op::ALOAD, 1));
    code.insn(Insn::Type(op::CHECKCAST, class.to_owned()));
    let typed = code.temporary(&this_descriptor);
    code.store(&this_descriptor, typed);
    for (property, descriptor) in properties.iter().zip(descriptors) {
        let next = code.new_label();
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Field(
            op::GETFIELD,
            class.to_owned(),
            property.name.clone(),
            descriptor.clone(),
        ));
        code.load(&this_descriptor, typed);
        code.insn(Insn::Field(
            op::GETFIELD,
            class.to_owned(),
            property.name.clone(),
            descriptor.clone(),
        ));
        if let Some(value) = value_owner(&property.ty) {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                value,
                "equals-impl0".to_owned(),
                format!("({descriptor}{descriptor})Z"),
                false,
            ));
            code.insn(Insn::Jump(op::IFNE, next));
        } else {
            match descriptor.as_str() {
                "I" | "Z" | "C" => code.insn(Insn::Jump(op::IF_ICMPEQ, next)),
                "J" => {
                    code.op(op::LCMP);
                    code.insn(Insn::Jump(op::IFEQ, next));
                }
                "D" | "F" => {
                    let (owner, parameter) = if descriptor == "D" {
                        ("java/lang/Double", "DD")
                    } else {
                        ("java/lang/Float", "FF")
                    };
                    code.insn(Insn::Method(
                        op::INVOKESTATIC,
                        owner.to_owned(),
                        "compare".to_owned(),
                        format!("({parameter})I"),
                        false,
                    ));
                    code.insn(Insn::Jump(op::IFEQ, next));
                }
                _ if matches!(&property.ty, Type::Class { id, .. } if module.is_enum(&id.internal_name())) =>
                {
                    code.insn(Insn::Jump(op::IF_ACMPEQ, next));
                }
                _ => {
                    code.insn(Insn::Method(
                        op::INVOKESTATIC,
                        "kotlin/jvm/internal/Intrinsics".to_owned(),
                        "areEqual".to_owned(),
                        "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
                        false,
                    ));
                    code.insn(Insn::Jump(op::IFNE, next));
                }
            }
        }
        code.push_int(0);
        code.return_value("I");
        code.mark(next);
    }
    code.push_int(1);
    code.return_value("I");
    let end = code.new_label();
    code.mark(end);
    method(
        op::ACC_PUBLIC,
        "equals",
        "(Ljava/lang/Object;)Z".to_owned(),
        code,
        end,
        Vec::new(),
        vec![vec![annotation(NULLABLE)]],
    )
}

/// The metadata of the members of a data class that a call can name: `componentN`, `copy`,
/// `equals`, `hashCode` and `toString`, in kotlinc's order.
pub fn metadata<'a>(
    class: &str,
    properties: &[Rc<PropertySymbol<'a>>],
    declared: &[kt_front::check::CheckedFunction<'a>],
    scope: &TypeScope,
    module: &Module<'a>,
) -> Result<Vec<FunctionSignature>, String> {
    let has_to_string = declared
        .iter()
        .any(|f| f.symbol.name == "toString" && f.symbol.params.is_empty());
    let has_hash_code = declared
        .iter()
        .any(|f| f.symbol.name == "hashCode" && f.symbol.params.is_empty());
    let has_equals = declared
        .iter()
        .any(|f| f.symbol.name == "equals" && f.symbol.params.len() == 1);
    let member = DEFAULT_FLAGS + SYNTHESIZED_MEMBER;
    let overriding = member + OPEN_MODALITY + RETURN_VALUE_STATUS;
    let mut functions = Vec::new();
    for (index, property) in properties.iter().enumerate() {
        // A private property's `componentN` is private: its visibility replaces the public one.
        let flags = if property.visibility == Visibility::Private {
            member - DEFAULT_FLAGS + PRIVATE_VISIBILITY + OPERATOR_FUNCTION
        } else if property.visibility == Visibility::Internal {
            member - DEFAULT_FLAGS + OPERATOR_FUNCTION
        } else {
            member + OPERATOR_FUNCTION
        };
        let mut component = function(
            &format!("component{}", index + 1),
            Vec::new(),
            &property.ty,
            flags,
        )?;
        if let Some(suffix) = component_suffix(&property.ty) {
            component.jvm_name = Some(format!("component{}-{suffix}", index + 1));
        }
        if property.visibility == Visibility::Internal {
            component.jvm_name = Some(format!("component{}${}", index + 1, module.module_suffix()));
        }
        component.return_arguments = code::type_argument_refs(scope, scope, &property.ty)?;
        component.return_alias = code::type_alias_ref(scope, scope, &property.ty)?;
        component.return_extension = property.ty.is_extension_function();
        component.return_type_parameter =
            code::type_parameter_reference(scope, scope, &property.ty);
        if component.return_type_parameter.is_some()
            || crate::facade::nullable_primitive(&property.ty)
            || component_suffix(&property.ty).is_some()
        {
            component.jvm_descriptor = Some(format!("(){}", code::descriptor(&property.ty)?));
        }
        functions.push(component);
    }
    let parameters = properties
        .iter()
        .map(|property| {
            let mut parameter = value_parameter(&property.name, &property.ty, scope)?;
            parameter.declares_default = true;
            Ok(parameter)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut copy = function_named("copy", parameters, class, member);
    copy.jvm_name = copy_suffix(properties).map(|suffix| format!("copy-{suffix}"));
    // A local data class's `copy` writes its JVM descriptor, `(II)LDataKt$main$Pt;`: the metadata names the
    // local class by its JVM name, which the reader does not map back (derived from kotlinc output, probe `data`).
    if copy.jvm_name.is_some() || module.is_declared_local(class) {
        let descriptors = properties
            .iter()
            .map(|property| code::descriptor(&property.ty))
            .collect::<Result<String, _>>()?;
        copy.jvm_descriptor = Some(format!("({descriptors})L{class};"));
    }
    copy.return_arguments = (0..scope.len())
        .map(|index| TypeArgRef::Param {
            reference: TypeParamRef::Class(crate::code::metadata_type_param_base() + index as i32),
            nullable: false,
            parameter_name: None,
            definitely_not_null: false,
        })
        .collect();
    // A type parameter's erasure, and a nullable primitive's box, are written as the JVM descriptor of `copy`.
    // A nullable primitive is boxed in `copy`, which the metadata's own types do not say.
    if properties.iter().any(|property| {
        code::scoped_type_parameter(&property.ty, scope).is_some()
            || crate::facade::nullable_primitive(&property.ty)
    }) {
        let parameters = properties
            .iter()
            .map(|property| code::descriptor(&property.ty))
            .collect::<Result<String, _>>()?;
        copy.jvm_descriptor = Some(format!("({parameters})L{class};"));
    }
    functions.push(copy);
    if !has_equals {
        functions.push(function_named(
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
            overriding + OPERATOR_FUNCTION,
        ));
    }
    if !has_hash_code {
        functions.push(function_named(
            "hashCode",
            Vec::new(),
            "kotlin/Int",
            overriding,
        ));
    }
    if !has_to_string {
        functions.push(function_named(
            "toString",
            Vec::new(),
            "kotlin/String",
            overriding,
        ));
    }
    Ok(functions)
}

fn value_parameter(name: &str, ty: &Type, scope: &TypeScope) -> Result<ValueParameter, String> {
    Ok(ValueParameter {
        noinline: false,
        crossinline: false,
        alias: code::type_alias_ref(scope, scope, ty)?,
        extension: ty.is_extension_function(),
        vararg_element: None,
        flexible: None,
        name: name.to_owned(),
        class_name: code::metadata_class(ty)?,
        nullable: code::is_marked_nullable(ty),
        type_parameter: code::type_parameter_reference(scope, scope, ty),
        arguments: code::type_argument_refs(scope, scope, ty)?,
        declares_default: false,
    })
}

fn function(
    name: &str,
    parameters: Vec<ValueParameter>,
    return_type: &Type,
    flags: i32,
) -> Result<FunctionSignature, String> {
    Ok(FunctionSignature {
        type_parameter_offset: 0,
        annotations: Vec::new(),
        order: 0,
        declared: u32::MAX,
        jvm_name: None,
        receiver: None,
        return_nullable: code::is_marked_nullable(return_type),
        ..function_named(name, parameters, &code::metadata_class(return_type)?, flags)
    })
}

/// A non-null member with the given parameters that returns a value of the named class.
pub(crate) fn function_named(
    name: &str,
    parameters: Vec<ValueParameter>,
    return_type: &str,
    flags: i32,
) -> FunctionSignature {
    FunctionSignature {
        type_parameter_offset: 0,
        annotations: Vec::new(),
        order: 0,
        declared: u32::MAX,
        jvm_name: None,
        receiver: None,
        receiver_outer_arguments: Vec::new(),
        return_alias: None,
        return_extension: false,
        return_flexible: None,
        type_parameters: Vec::new(),
        name: name.to_owned(),
        parameters,
        return_type: return_type.to_owned(),
        return_nullable: false,
        return_arguments: Vec::new(),
        return_outer_arguments: Vec::new(),
        parameter_outer_arguments: Vec::new(),
        return_type_parameter: None,
        jvm_descriptor: None,
        version_requirement: false,
        definitely_not_null: false,
        flags,
    }
}

/// The functions of a `data object`'s metadata: `equals`, `hashCode` and `toString`, which override
/// `Any`'s and are synthesized.
pub fn object_metadata() -> Vec<FunctionSignature> {
    let overriding = DEFAULT_FLAGS + SYNTHESIZED_MEMBER + OPEN_MODALITY + RETURN_VALUE_STATUS;
    vec![
        function_named(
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
            overriding + OPERATOR_FUNCTION,
        ),
        function_named("hashCode", Vec::new(), "kotlin/Int", overriding),
        function_named("toString", Vec::new(), "kotlin/String", overriding),
    ]
}

/// The members that kotlinc gives a `data object`: no `copy` or `componentN`, a `toString` that is
/// the simple name, a `hashCode` that is the hash of the dotted class name, and an `equals` that is
/// true for the same object and for any other object of the class.
pub fn object_members(class: &str, simple: &str, dotted: &str) -> Vec<MethodNode> {
    let mut to_string = Code::default();
    let start = to_string.new_label();
    to_string.mark(start);
    to_string.this_local(class, start);
    to_string.insn(Insn::Ldc(Constant::String(simple.to_owned())));
    to_string.return_value(STRING);
    let end = to_string.new_label();
    to_string.mark(end);
    let to_string = method(
        op::ACC_PUBLIC,
        "toString",
        "()Ljava/lang/String;".to_owned(),
        to_string,
        end,
        vec![annotation(NOT_NULL)],
        Vec::new(),
    );

    let mut hash = Code::default();
    let start = hash.new_label();
    hash.mark(start);
    hash.this_local(class, start);
    let value = dotted.encode_utf16().fold(0i32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(i32::from(unit))
    });
    hash.insn(Insn::Ldc(Constant::Int(value)));
    hash.return_value("I");
    let end = hash.new_label();
    hash.mark(end);
    let hash_code = method(
        op::ACC_PUBLIC,
        "hashCode",
        "()I".to_owned(),
        hash,
        end,
        Vec::new(),
        Vec::new(),
    );

    let mut equals = Code::default();
    let start = equals.new_label();
    equals.mark(start);
    equals.this_local(class, start);
    let _other = equals.anonymous_parameter("other", "Ljava/lang/Object;", start);
    let different = equals.new_label();
    equals.insn(Insn::Var(op::ALOAD, 0));
    equals.insn(Insn::Var(op::ALOAD, 1));
    equals.insn(Insn::Jump(op::IF_ACMPNE, different));
    equals.push_int(1);
    equals.return_value("I");
    equals.mark(different);
    let other_class = equals.new_label();
    equals.insn(Insn::Var(op::ALOAD, 1));
    equals.insn(Insn::Type(op::INSTANCEOF, class.to_owned()));
    equals.insn(Insn::Jump(op::IFNE, other_class));
    equals.push_int(0);
    equals.return_value("I");
    equals.mark(other_class);
    equals.insn(Insn::Var(op::ALOAD, 1));
    equals.insn(Insn::Type(op::CHECKCAST, class.to_owned()));
    equals.op(op::POP);
    equals.push_int(1);
    equals.return_value("I");
    let end = equals.new_label();
    equals.mark(end);
    let equals = method(
        op::ACC_PUBLIC,
        "equals",
        "(Ljava/lang/Object;)Z".to_owned(),
        equals,
        end,
        Vec::new(),
        vec![vec![annotation(NULLABLE)]],
    );

    vec![to_string, hash_code, equals]
}
