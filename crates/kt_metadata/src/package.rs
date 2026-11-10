use crate::bit_encoding::encode_bytes;
use crate::proto::Message;
use crate::string_table::StringTable;

// Kotlin: compiler/serialization (ProtoBuf.Package of a file facade, written by JvmSerializerExtension)

/// Metadata version of the pinned compiler, 2.4.0. Written as `mv` in `kotlin.Metadata` and as the
/// version header of `.kotlin_module` files.
pub const METADATA_VERSION: [i32; 3] = [2, 4, 0];

const FIELD_PACKAGE_FUNCTION: u32 = 3;
const FIELD_FUNCTION_NAME: u32 = 2;
const FIELD_FUNCTION_RETURN_TYPE: u32 = 3;
const FIELD_FUNCTION_VALUE_PARAMETER: u32 = 6;
const FIELD_VALUE_PARAMETER_NAME: u32 = 2;
const FIELD_VALUE_PARAMETER_TYPE: u32 = 3;
const FIELD_TYPE_CLASS_NAME: u32 = 6;
const FIELD_TYPE_NULLABLE: u32 = 3;
const FIELD_FUNCTION_FLAGS: u32 = 9;

/// Default flags of a declaration: public, final, not annotated. kotlinc leaves them out.
pub(crate) const DEFAULT_FLAGS: i32 = 6;
/// The modality bit of an open declaration, which adds to the default flags.
pub(crate) const OPEN_MODALITY: i32 = 16;

/// A top-level function of a file facade, as the metadata describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionSignature {
    pub name: String,
    pub parameters: Vec<ValueParameter>,
    /// JVM internal name of the return type, such as `kotlin/Unit` or `kotlin/Int`.
    pub return_type: String,
    pub return_nullable: bool,
    /// Declared open, or overriding a member that is open.
    pub open: bool,
}

/// A value parameter: its name and the JVM internal name of its class, such as `kotlin/String`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueParameter {
    pub name: String,
    pub class_name: String,
    pub nullable: bool,
}

/// Encodes the `Package` message of a file facade. Returns the `d1` and `d2` strings of
/// `kotlin.Metadata`.
pub fn encode_file_facade(functions: &[FunctionSignature]) -> (Vec<String>, Vec<String>) {
    let mut strings = StringTable::default();
    let mut package = Message::new();
    for function in functions {
        let mut message = Message::new();
        message.int32(FIELD_FUNCTION_NAME, strings.string_index(&function.name));
        let mut return_type = Message::new();
        if function.return_nullable {
            return_type.int32(FIELD_TYPE_NULLABLE, 1);
        }
        return_type.int32(
            FIELD_TYPE_CLASS_NAME,
            strings.class_name_index(&function.return_type),
        );
        message.message(FIELD_FUNCTION_RETURN_TYPE, return_type);
        for parameter in &function.parameters {
            let mut value = Message::new();
            value.int32(
                FIELD_VALUE_PARAMETER_NAME,
                strings.string_index(&parameter.name),
            );
            let mut parameter_type = Message::new();
            if parameter.nullable {
                parameter_type.int32(FIELD_TYPE_NULLABLE, 1);
            }
            parameter_type.int32(
                FIELD_TYPE_CLASS_NAME,
                strings.class_name_index(&parameter.class_name),
            );
            value.message(FIELD_VALUE_PARAMETER_TYPE, parameter_type);
            message.message(FIELD_FUNCTION_VALUE_PARAMETER, value);
        }
        if function.open {
            message.int32(FIELD_FUNCTION_FLAGS, DEFAULT_FLAGS + OPEN_MODALITY);
        }
        package.message(FIELD_PACKAGE_FUNCTION, message);
    }
    let mut data = strings.serialize_records();
    data.extend(package.into_bytes());
    (encode_bytes(&data), strings.into_strings())
}

#[cfg(test)]
mod tests {
    use super::{FunctionSignature, encode_file_facade};

    fn unit_function(name: &str) -> FunctionSignature {
        FunctionSignature {
            name: name.to_owned(),
            parameters: Vec::new(),
            return_type: "kotlin/Unit".to_owned(),
            return_nullable: false,
            open: false,
        }
    }

    #[test]
    fn single_unit_function_matches_kotlinc() {
        let (d1, d2) = encode_file_facade(&[unit_function("main")]);
        assert_eq!(d2, vec!["main".to_owned(), String::new()]);
        assert_eq!(d1.len(), 1);
        let bytes: Vec<u32> = d1[0].chars().map(u32::from).collect();
        assert_eq!(
            bytes,
            vec![0, 6, 10, 0, 10, 2, 16, 2, 26, 6, 16, 0, 26, 2, 48, 1]
        );
    }
}
