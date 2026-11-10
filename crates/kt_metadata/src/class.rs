use crate::bit_encoding::encode_bytes;
use crate::package::FunctionSignature;
use crate::proto::Message;
use crate::string_table::StringTable;

// Kotlin: compiler/serialization (ProtoBuf.Class of a class, written by JvmSerializerExtension)

const FIELD_CLASS_FQ_NAME: u32 = 3;
const FIELD_CLASS_SUPERTYPE: u32 = 6;
const FIELD_CLASS_CONSTRUCTOR: u32 = 8;
const FIELD_CLASS_FUNCTION: u32 = 9;
const FIELD_CONSTRUCTOR_SIGNATURE: u32 = 100;
const FIELD_METHOD_SIGNATURE_NAME: u32 = 1;
const FIELD_METHOD_SIGNATURE_DESC: u32 = 2;
const FIELD_FUNCTION_NAME: u32 = 2;
const FIELD_FUNCTION_RETURN_TYPE: u32 = 3;
const FIELD_TYPE_CLASS_NAME: u32 = 6;

/// Encodes the `Class` message of a class with a no-argument primary constructor, extending
/// `kotlin.Any`, and the given member functions. Returns the `d1` and `d2` strings of
/// `kotlin.Metadata`.
pub fn encode_class(
    internal_name: &str,
    functions: &[FunctionSignature],
) -> (Vec<String>, Vec<String>) {
    let mut strings = StringTable::default();
    let mut class = Message::new();
    class.int32(FIELD_CLASS_FQ_NAME, strings.class_name_index(internal_name));
    let mut supertype = Message::new();
    supertype.int32(
        FIELD_TYPE_CLASS_NAME,
        strings.class_name_index("kotlin/Any"),
    );
    class.message(FIELD_CLASS_SUPERTYPE, supertype);
    let mut signature = Message::new();
    signature.int32(FIELD_METHOD_SIGNATURE_NAME, strings.string_index("<init>"));
    signature.int32(FIELD_METHOD_SIGNATURE_DESC, strings.string_index("()V"));
    let mut constructor = Message::new();
    constructor.message(FIELD_CONSTRUCTOR_SIGNATURE, signature);
    class.message(FIELD_CLASS_CONSTRUCTOR, constructor);
    for function in functions {
        let mut message = Message::new();
        message.int32(FIELD_FUNCTION_NAME, strings.string_index(&function.name));
        let mut return_type = Message::new();
        return_type.int32(
            FIELD_TYPE_CLASS_NAME,
            strings.class_name_index(&function.return_type),
        );
        message.message(FIELD_FUNCTION_RETURN_TYPE, return_type);
        class.message(FIELD_CLASS_FUNCTION, message);
    }
    let mut data = strings.serialize_records();
    data.extend(class.into_bytes());
    (encode_bytes(&data), strings.into_strings())
}
