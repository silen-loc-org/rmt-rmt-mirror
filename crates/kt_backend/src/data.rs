//! The members that kotlinc generates for a `data class` over `Int` and `String` properties: the
//! `componentN` functions, `copy` with its synthetic `copy$default`, `toString`, `hashCode` and
//! `equals`, and the metadata of those members.

use std::rc::Rc;

use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{AnnotationNode, Insn, MethodNode};
use kt_front::symbols::PropertySymbol;
use kt_front::types::Type;
use kt_metadata::{
    DATA_CLASS, DEFAULT_FLAGS, FunctionSignature, OPEN_MODALITY, OPERATOR_FUNCTION,
    RETURN_VALUE_STATUS, SYNTHESIZED_MEMBER, ValueParameter,
};

use crate::code::{self, Code};
use crate::facade::annotation;

const NOT_NULL: &str = "Lorg/jetbrains/annotations/NotNull;";
const NULLABLE: &str = "Lorg/jetbrains/annotations/Nullable;";
const STRING: &str = "Ljava/lang/String;";
const STRING_BUILDER: &str = "java/lang/StringBuilder";

/// The class flag of a data class, which kotlinc records in the metadata.
pub const CLASS_FLAG: i32 = DATA_CLASS;

/// The descriptor of a property of a data class: `I` or `Ljava/lang/String;`. Other types, and
/// nullable properties, are not lowered yet.
fn property_descriptor<'a>(property: &PropertySymbol<'a>) -> Result<String, String> {
    let descriptor = code::descriptor(&property.ty)?;
    let supported = match &property.ty {
        Type::Class { nullable, .. } => !nullable,
        _ => false,
    };
    if supported && (descriptor == "I" || descriptor == STRING) {
        Ok(descriptor)
    } else {
        Err(format!(
            "data class property {}: only non-null Int and String properties are lowered yet",
            property.name
        ))
    }
}

fn method(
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
        invisible_parameter_annotations,
        code: Some(code.finish(end)),
    }
}

/// The members of a data class, in kotlinc's order: `componentN` for each property, `copy`,
/// `copy$default`, `toString`, `hashCode` and `equals`.
pub fn members<'a>(
    class: &str,
    properties: &[Rc<PropertySymbol<'a>>],
) -> Result<Vec<MethodNode>, String> {
    let descriptors = properties
        .iter()
        .map(|property| property_descriptor(property))
        .collect::<Result<Vec<_>, _>>()?;
    let mut methods = Vec::new();
    for (index, (property, descriptor)) in properties.iter().zip(&descriptors).enumerate() {
        methods.push(component(class, index, &property.name, descriptor));
    }
    methods.push(copy(class, properties, &descriptors));
    methods.push(copy_default(class, properties, &descriptors));
    methods.push(to_string(class, properties, &descriptors));
    methods.push(hash_code(class, properties, &descriptors));
    methods.push(equals(class, properties, &descriptors));
    Ok(methods)
}

/// `public final T componentN() { return this.name; }`, without line numbers.
fn component(class: &str, index: usize, name: &str, descriptor: &str) -> MethodNode {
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
    let annotations = if descriptor == STRING {
        vec![annotation(NOT_NULL)]
    } else {
        Vec::new()
    };
    method(
        op::ACC_PUBLIC | op::ACC_FINAL,
        &format!("component{}", index + 1),
        format!("(){descriptor}"),
        code,
        end,
        annotations,
        Vec::new(),
    )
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
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let mut slots = Vec::new();
    let mut parameter_annotations = Vec::new();
    for (property, descriptor) in properties.iter().zip(descriptors) {
        slots.push(code.anonymous_parameter(&property.name, descriptor, start));
        parameter_annotations.push(if descriptor == STRING {
            vec![annotation(NOT_NULL)]
        } else {
            Vec::new()
        });
    }
    for ((property, descriptor), slot) in properties.iter().zip(descriptors).zip(&slots) {
        if descriptor == STRING {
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
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        class.to_owned(),
        "<init>".to_owned(),
        format!("({})V", parameters_descriptor(descriptors)),
        false,
    ));
    code.return_value(&format!("L{class};"));
    let end = code.new_label();
    code.mark(end);
    method(
        op::ACC_PUBLIC | op::ACC_FINAL,
        "copy",
        format!("({})L{class};", parameters_descriptor(descriptors)),
        code,
        end,
        vec![annotation(NOT_NULL)],
        parameter_annotations,
    )
}

/// `public static synthetic C copy$default(C self, T1 a, ..., int mask, Object marker)`: each
/// property the mask leaves unchanged is read from `self`, then `copy` is called. The parameters
/// have no names in the table, as kotlinc writes them.
fn copy_default<'a>(
    class: &str,
    properties: &[Rc<PropertySymbol<'a>>],
    descriptors: &[String],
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
        "copy".to_owned(),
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
        "copy$default",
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
    let simple = class.rsplit('/').next().unwrap_or(class);
    code.insn(Insn::Type(op::NEW, STRING_BUILDER.to_owned()));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        STRING_BUILDER.to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    for (index, (property, descriptor)) in properties.iter().zip(descriptors).enumerate() {
        let label = if index == 0 {
            format!("{simple}({}=", property.name)
        } else {
            format!(", {}=", property.name)
        };
        code.insn(Insn::Ldc(Constant::String(label)));
        append(&mut code, STRING);
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Field(
            op::GETFIELD,
            class.to_owned(),
            property.name.clone(),
            descriptor.clone(),
        ));
        append(&mut code, descriptor);
    }
    code.push_int(i32::from(b')'));
    append(&mut code, "C");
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

/// `StringBuilder.append` of a value of the descriptor: `I` and `C` have their own overloads.
fn append<'a>(code: &mut Code<'a>, descriptor: &str) {
    let parameter = match descriptor {
        "I" => "I",
        "C" => "C",
        _ => STRING,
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
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let result = code.temporary("I");
    for (index, (property, descriptor)) in properties.iter().zip(descriptors).enumerate() {
        if index > 0 {
            code.load("I", result);
            code.push_int(31);
            code.op(op::IMUL);
        }
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Field(
            op::GETFIELD,
            class.to_owned(),
            property.name.clone(),
            descriptor.clone(),
        ));
        if descriptor == "I" {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "java/lang/Integer".to_owned(),
                "hashCode".to_owned(),
                "(I)I".to_owned(),
                false,
            ));
        } else {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/String".to_owned(),
                "hashCode".to_owned(),
                "()I".to_owned(),
                false,
            ));
        }
        if index > 0 {
            code.op(op::IADD);
        }
        code.store("I", result);
        if index == 0 {
            let after_first = code.here();
            code.name_local("result", "I", result, after_first);
        }
    }
    code.load("I", result);
    code.return_value("I");
    let end = code.new_label();
    code.mark(end);
    method(
        op::ACC_PUBLIC,
        "hashCode",
        "()I".to_owned(),
        code,
        end,
        Vec::new(),
        Vec::new(),
    )
}

/// `public boolean equals(Object other)`: identity, then the class, then each property in turn.
fn equals<'a>(
    class: &str,
    properties: &[Rc<PropertySymbol<'a>>],
    descriptors: &[String],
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
        if descriptor == "I" {
            code.insn(Insn::Jump(op::IF_ICMPEQ, next));
        } else {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "areEqual".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
                false,
            ));
            code.insn(Insn::Jump(op::IFNE, next));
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
) -> Result<Vec<FunctionSignature>, String> {
    let member = DEFAULT_FLAGS + SYNTHESIZED_MEMBER;
    let overriding = member + OPEN_MODALITY + RETURN_VALUE_STATUS;
    let mut functions = Vec::new();
    for (index, property) in properties.iter().enumerate() {
        functions.push(function(
            &format!("component{}", index + 1),
            Vec::new(),
            &property.ty,
            member + OPERATOR_FUNCTION,
        )?);
    }
    let parameters = properties
        .iter()
        .map(|property| {
            let mut parameter = value_parameter(&property.name, &property.ty)?;
            parameter.declares_default = true;
            Ok(parameter)
        })
        .collect::<Result<Vec<_>, String>>()?;
    functions.push(function_named("copy", parameters, class, member));
    functions.push(function_named(
        "equals",
        vec![ValueParameter {
            alias: None,
            vararg_element: None,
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
    functions.push(function_named(
        "hashCode",
        Vec::new(),
        "kotlin/Int",
        overriding,
    ));
    functions.push(function_named(
        "toString",
        Vec::new(),
        "kotlin/String",
        overriding,
    ));
    Ok(functions)
}

fn value_parameter(name: &str, ty: &Type) -> Result<ValueParameter, String> {
    Ok(ValueParameter {
        alias: None,
        vararg_element: None,
        name: name.to_owned(),
        class_name: code::metadata_class(ty)?,
        nullable: code::is_nullable(ty),
        type_parameter: None,
        arguments: Vec::new(),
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
        receiver: None,
        return_nullable: code::is_nullable(return_type),
        ..function_named(name, parameters, &code::metadata_class(return_type)?, flags)
    })
}

/// A non-null member with the given parameters that returns a value of the named class.
fn function_named(
    name: &str,
    parameters: Vec<ValueParameter>,
    return_type: &str,
    flags: i32,
) -> FunctionSignature {
    FunctionSignature {
        receiver: None,
        return_alias: None,
        type_parameters: Vec::new(),
        name: name.to_owned(),
        parameters,
        return_type: return_type.to_owned(),
        return_nullable: false,
        return_arguments: Vec::new(),
        return_type_parameter: None,
        jvm_descriptor: None,
        version_requirement: false,
        flags,
    }
}
