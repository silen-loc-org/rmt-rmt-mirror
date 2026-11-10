use crate::package::METADATA_VERSION;
use crate::proto::Message;

// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/deserialization/ModuleMapping.kt:serializeToByteArray
// Kotlin: core/metadata.jvm/src/jvm_module.proto

const FIELD_PACKAGE_PARTS: u32 = 1;
const FIELD_PART_PACKAGE_NAME: u32 = 1;
const FIELD_PART_SHORT_CLASS_NAME: u32 = 2;
const FIELD_STRING_TABLE: u32 = 4;
const FIELD_QUALIFIED_NAME_TABLE: u32 = 5;

/// Serializes a `META-INF/<module>.kotlin_module` file. Each part lists a package, by its dotted
/// name, and the short names of the file facades in it.
pub fn serialize_module(parts: &[(String, Vec<String>)]) -> Vec<u8> {
    let mut module = Message::new();
    for (package_fq_name, short_class_names) in parts {
        let mut part = Message::new();
        part.bytes(FIELD_PART_PACKAGE_NAME, package_fq_name.as_bytes());
        for name in short_class_names {
            part.bytes(FIELD_PART_SHORT_CLASS_NAME, name.as_bytes());
        }
        module.message(FIELD_PACKAGE_PARTS, part);
    }
    module.message(FIELD_STRING_TABLE, Message::new());
    module.message(FIELD_QUALIFIED_NAME_TABLE, Message::new());

    let mut out = Vec::new();
    let version_length = i32::try_from(METADATA_VERSION.len()).expect("version too long");
    out.extend_from_slice(&version_length.to_be_bytes());
    for number in METADATA_VERSION {
        out.extend_from_slice(&number.to_be_bytes());
    }
    out.extend_from_slice(&0_i32.to_be_bytes());
    out.extend(module.into_bytes());
    out
}
