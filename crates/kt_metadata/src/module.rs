use crate::package::METADATA_VERSION;
use crate::proto::Message;

// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/deserialization/ModuleMapping.kt:serializeToByteArray
// Kotlin: core/metadata.jvm/src/jvm_module.proto

const FIELD_PACKAGE_PARTS: u32 = 1;
const FIELD_PART_PACKAGE_NAME: u32 = 1;
const FIELD_PART_SHORT_CLASS_NAME: u32 = 2;
const FIELD_PART_MULTIFILE_FACADE_ID: u32 = 3;
const FIELD_PART_MULTIFILE_FACADE_NAME: u32 = 4;
const FIELD_STRING_TABLE: u32 = 4;
const FIELD_QUALIFIED_NAME_TABLE: u32 = 5;

/// A part of a package in a `.kotlin_module` file: its short class name, and the short name of the
/// multifile facade it is a part of.
pub struct ModulePart {
    pub short_name: String,
    pub facade: Option<String>,
}

/// Serializes a `META-INF/<module>.kotlin_module` file. Each part lists a package, by its dotted
/// name, and the parts in it: the multifile parts first, grouped by their facade, then the others,
/// as kotlinc writes them. A multifile part names its facade by an id into the package's facade names.
// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/deserialization/ModuleMapping.kt:PackageParts.addTo
// (`writePartsWithinPackage` and `writeMultifileFacadeNames`: facades numbered in first-use order, from 1).
pub fn serialize_module(parts: &[(String, Vec<ModulePart>)]) -> Vec<u8> {
    let mut module = Message::new();
    for (package_fq_name, members) in parts {
        let mut part = Message::new();
        part.bytes(FIELD_PART_PACKAGE_NAME, package_fq_name.as_bytes());
        let mut ordered: Vec<&ModulePart> = members.iter().collect();
        // Facades sort by name, parts without a facade last, then by short name.
        ordered.sort_by(|a, b| {
            (
                a.facade.is_none(),
                a.facade.as_deref(),
                a.short_name.as_str(),
            )
                .cmp(&(
                    b.facade.is_none(),
                    b.facade.as_deref(),
                    b.short_name.as_str(),
                ))
        });
        let mut facades: Vec<&str> = Vec::new();
        let mut ids = Vec::new();
        for member in &ordered {
            part.bytes(FIELD_PART_SHORT_CLASS_NAME, member.short_name.as_bytes());
            if let Some(facade) = &member.facade {
                let index = match facades.iter().position(|name| name == facade) {
                    Some(index) => index,
                    None => {
                        facades.push(facade);
                        facades.len() - 1
                    }
                };
                ids.push(i32::try_from(index + 1).expect("too many facades"));
            }
        }
        if !ids.is_empty() {
            part.packed_int32s(FIELD_PART_MULTIFILE_FACADE_ID, &ids);
            for facade in facades {
                part.bytes(FIELD_PART_MULTIFILE_FACADE_NAME, facade.as_bytes());
            }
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
