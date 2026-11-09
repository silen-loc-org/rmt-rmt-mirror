use crate::package::METADATA_VERSION;
use crate::proto::Message;

// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/deserialization/ModuleMapping.kt:serializeToByteArray
// Kotlin: core/metadata.jvm/src/jvm_module.proto

const FIELD_PACKAGE_PARTS: u32 = 1;
const FIELD_PART_PACKAGE_NAME: u32 = 1;
const FIELD_PART_SHORT_CLASS_NAME: u32 = 2;
const FIELD_STRING_TABLE: u32 = 4;
const FIELD_QUALIFIED_NAME_TABLE: u32 = 5;

/// Serializes a `META-INF/<module>.kotlin_module` file for one package.
pub fn serialize_module(package_fq_name: &str, short_class_names: &[&str]) -> Vec<u8> {
    let mut parts = Message::new();
    parts.bytes(FIELD_PART_PACKAGE_NAME, package_fq_name.as_bytes());
    for name in short_class_names {
        parts.bytes(FIELD_PART_SHORT_CLASS_NAME, name.as_bytes());
    }
    let mut module = Message::new();
    module.message(FIELD_PACKAGE_PARTS, parts);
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
