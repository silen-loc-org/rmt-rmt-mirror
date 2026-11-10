use crate::bit_encoding::encode_bytes;
use crate::package::{DECLARES_DEFAULT_VALUE, DEFAULT_FLAGS, FunctionSignature, ValueParameter};
use crate::proto::Message;
use crate::string_table::StringTable;

// Kotlin: compiler/serialization (ProtoBuf.Class of a class, written by JvmSerializerExtension)

const FIELD_CLASS_FLAGS: u32 = 1;
const FIELD_CLASS_FQ_NAME: u32 = 3;
const FIELD_CLASS_SUPERTYPE: u32 = 6;
const FIELD_CLASS_CONSTRUCTOR: u32 = 8;
const FIELD_CLASS_FUNCTION: u32 = 9;
const FIELD_CLASS_PROPERTY: u32 = 10;
const FIELD_CONSTRUCTOR_FLAGS: u32 = 1;
const FIELD_CONSTRUCTOR_VALUE_PARAMETER: u32 = 2;
const FIELD_CLASS_SEALED_SUBCLASS: u32 = 16;
const FIELD_CONSTRUCTOR_SIGNATURE: u32 = 100;
/// The module name, written only when it is not the default `main`.
const FIELD_MODULE_NAME: u32 = 101;
const FIELD_METHOD_SIGNATURE_NAME: u32 = 1;
const FIELD_METHOD_SIGNATURE_DESC: u32 = 2;
const FIELD_FUNCTION_NAME: u32 = 2;
const FIELD_FUNCTION_RETURN_TYPE: u32 = 3;
const FIELD_FUNCTION_VALUE_PARAMETER: u32 = 6;
const FIELD_FUNCTION_FLAGS: u32 = 9;
const FIELD_VALUE_PARAMETER_FLAGS: u32 = 1;
const FIELD_PROPERTY_NAME: u32 = 2;
const FIELD_PROPERTY_RETURN_TYPE: u32 = 3;
const FIELD_PROPERTY_SIGNATURE: u32 = 100;
const FIELD_PROPERTY_SIGNATURE_FIELD: u32 = 1;
const FIELD_PROPERTY_SIGNATURE_GETTER: u32 = 3;
const FIELD_TYPE_CLASS_NAME: u32 = 6;
const FIELD_TYPE_NULLABLE: u32 = 3;
const FIELD_VALUE_PARAMETER_NAME: u32 = 2;
const FIELD_VALUE_PARAMETER_TYPE: u32 = 3;

/// The modality of a sealed class, which the class flags record.
pub const SEALED_MODALITY: i32 = 3 << 4;
/// The visibility of a protected constructor, which a sealed class's constructor is in the metadata.
pub const PROTECTED_VISIBILITY: i32 = 2 << 1;

/// The primary constructor of a class: its value parameters and its JVM descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructorSignature {
    pub parameters: Vec<ValueParameter>,
    pub descriptor: String,
    /// The flags of the constructor: its visibility. kotlinc leaves out the default.
    pub flags: i32,
}

/// A property with a backing field and a getter, as the metadata describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertySignature {
    pub name: String,
    /// JVM internal name of the property type, such as `kotlin/String`.
    pub class_name: String,
    pub nullable: bool,
    pub getter_name: String,
    pub getter_descriptor: String,
}

/// Encodes the `Class` message of a class with the given superclass, which is `kotlin/Any` for a
/// class that extends nothing. Returns the `d1` and `d2` strings of `kotlin.Metadata`.
///
/// Strings are numbered in the order kotlinc requests them: the constructor, then the properties,
/// then the functions. The messages themselves are written in field-number order.
#[allow(clippy::too_many_arguments)]
pub fn encode_class(
    internal_name: &str,
    class_flags: i32,
    superclass: &str,
    constructor: &ConstructorSignature,
    properties: &[PropertySignature],
    functions: &[FunctionSignature],
    sealed_subclasses: &[String],
    module_name: Option<&str>,
) -> (Vec<String>, Vec<String>) {
    let mut strings = StringTable::default();
    let mut class = Message::new();
    if class_flags != DEFAULT_FLAGS {
        class.int32(FIELD_CLASS_FLAGS, class_flags);
    }
    class.int32(FIELD_CLASS_FQ_NAME, strings.class_name_index(internal_name));
    let mut supertype = Message::new();
    supertype.int32(FIELD_TYPE_CLASS_NAME, strings.class_name_index(superclass));
    class.message(FIELD_CLASS_SUPERTYPE, supertype);

    let mut constructor_message = Message::new();
    if constructor.flags != DEFAULT_FLAGS {
        constructor_message.int32(FIELD_CONSTRUCTOR_FLAGS, constructor.flags);
    }
    for parameter in &constructor.parameters {
        let value = value_parameter(&mut strings, parameter);
        constructor_message.message(FIELD_CONSTRUCTOR_VALUE_PARAMETER, value);
    }
    let signature = method_signature(&mut strings, "<init>", &constructor.descriptor);
    constructor_message.message(FIELD_CONSTRUCTOR_SIGNATURE, signature);

    let mut property_messages = Vec::with_capacity(properties.len());
    for property in properties {
        let mut message = Message::new();
        message.int32(FIELD_PROPERTY_NAME, strings.string_index(&property.name));
        message.message(
            FIELD_PROPERTY_RETURN_TYPE,
            type_message(&mut strings, property.nullable, &property.class_name),
        );
        let getter = method_signature(
            &mut strings,
            &property.getter_name,
            &property.getter_descriptor,
        );
        let mut jvm = Message::new();
        jvm.message(FIELD_PROPERTY_SIGNATURE_FIELD, Message::new());
        jvm.message(FIELD_PROPERTY_SIGNATURE_GETTER, getter);
        message.message(FIELD_PROPERTY_SIGNATURE, jvm);
        property_messages.push(message);
    }

    let mut function_messages = Vec::with_capacity(functions.len());
    for function in functions {
        let mut message = Message::new();
        message.int32(FIELD_FUNCTION_NAME, strings.string_index(&function.name));
        message.message(
            FIELD_FUNCTION_RETURN_TYPE,
            type_message(
                &mut strings,
                function.return_nullable,
                &function.return_type,
            ),
        );
        for parameter in &function.parameters {
            let value = value_parameter(&mut strings, parameter);
            message.message(FIELD_FUNCTION_VALUE_PARAMETER, value);
        }
        if function.flags != DEFAULT_FLAGS {
            message.int32(FIELD_FUNCTION_FLAGS, function.flags);
        }
        function_messages.push(message);
    }

    class.message(FIELD_CLASS_CONSTRUCTOR, constructor_message);
    for message in function_messages {
        class.message(FIELD_CLASS_FUNCTION, message);
    }
    for message in property_messages {
        class.message(FIELD_CLASS_PROPERTY, message);
    }
    if !sealed_subclasses.is_empty() {
        let indices: Vec<i32> = sealed_subclasses
            .iter()
            .map(|name| strings.class_name_index(name))
            .collect();
        class.packed_int32s(FIELD_CLASS_SEALED_SUBCLASS, &indices);
    }
    if let Some(module) = module_name {
        class.int32(FIELD_MODULE_NAME, strings.string_index(module));
    }
    let mut data = strings.serialize_records();
    data.extend(class.into_bytes());
    (encode_bytes(&data), strings.into_strings())
}

fn value_parameter(strings: &mut StringTable, parameter: &ValueParameter) -> Message {
    let mut value = Message::new();
    if parameter.declares_default {
        value.int32(FIELD_VALUE_PARAMETER_FLAGS, DECLARES_DEFAULT_VALUE);
    }
    value.int32(
        FIELD_VALUE_PARAMETER_NAME,
        strings.string_index(&parameter.name),
    );
    let parameter_type = type_message(strings, parameter.nullable, &parameter.class_name);
    value.message(FIELD_VALUE_PARAMETER_TYPE, parameter_type);
    value
}

fn type_message(strings: &mut StringTable, nullable: bool, class_name: &str) -> Message {
    let mut message = Message::new();
    if nullable {
        message.int32(FIELD_TYPE_NULLABLE, 1);
    }
    message.int32(FIELD_TYPE_CLASS_NAME, strings.class_name_index(class_name));
    message
}

fn method_signature(strings: &mut StringTable, name: &str, descriptor: &str) -> Message {
    let mut signature = Message::new();
    signature.int32(FIELD_METHOD_SIGNATURE_NAME, strings.string_index(name));
    signature.int32(
        FIELD_METHOD_SIGNATURE_DESC,
        strings.string_index(descriptor),
    );
    signature
}
