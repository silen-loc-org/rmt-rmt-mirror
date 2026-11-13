//! Reads the class files of a JDK from its module image, `lib/modules` (the jimage format that the
//! JDK's `jrt` file system uses). The index is read into memory; class bytes are read on demand.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;

const MAGIC: u32 = 0xCAFE_DADA;
const HEADER_SIZE: u64 = 28;

/// Attribute kinds of an image location (`ImageLocation` in the JDK).
const ATTRIBUTE_END: u8 = 0;
const ATTRIBUTE_MODULE: u8 = 1;
const ATTRIBUTE_PARENT: u8 = 2;
const ATTRIBUTE_BASE: u8 = 3;
const ATTRIBUTE_EXTENSION: u8 = 4;
const ATTRIBUTE_OFFSET: u8 = 5;
const ATTRIBUTE_COMPRESSED: u8 = 6;
const ATTRIBUTE_UNCOMPRESSED: u8 = 7;

/// Where a class file is in the image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Location {
    offset: u64,
    size: u64,
}

pub struct JImage {
    file: File,
    index_size: u64,
    /// Internal class name, such as `java/lang/Math`, to the location of its class file.
    classes: HashMap<String, Location>,
    /// The packages that hold classes, such as `java/util`.
    packages: HashSet<String>,
}

impl JImage {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut header = [0u8; HEADER_SIZE as usize];
        file.read_exact_at(&mut header, 0)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let word = |i: usize| {
            u32::from_le_bytes([
                header[i * 4],
                header[i * 4 + 1],
                header[i * 4 + 2],
                header[i * 4 + 3],
            ])
        };
        if word(0) != MAGIC {
            return Err(format!("{}: not a jimage file", path.display()));
        }
        let table_length = u64::from(word(4));
        let locations_size = u64::from(word(5));
        let strings_size = u64::from(word(6));
        let index_size = HEADER_SIZE + table_length * 8 + locations_size + strings_size;
        let tables_start = HEADER_SIZE + table_length * 8;
        let mut offsets = vec![0u8; (table_length * 4) as usize];
        file.read_exact_at(&mut offsets, HEADER_SIZE + table_length * 4)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let mut locations = vec![0u8; locations_size as usize];
        file.read_exact_at(&mut locations, tables_start)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let mut strings = vec![0u8; strings_size as usize];
        file.read_exact_at(&mut strings, tables_start + locations_size)
            .map_err(|e| format!("{}: {e}", path.display()))?;

        let mut classes = HashMap::new();
        let mut packages = HashSet::new();
        for chunk in offsets.as_chunks::<4>().0 {
            let position = u32::from_le_bytes(*chunk) as usize;
            let attributes = decode_attributes(&locations, position)?;
            if string_attribute(&strings, &attributes, ATTRIBUTE_EXTENSION)? != "class" {
                continue;
            }
            let module = string_attribute(&strings, &attributes, ATTRIBUTE_MODULE)?;
            if module == "modules" || module == "packages" || module.is_empty() {
                continue;
            }
            let parent = string_attribute(&strings, &attributes, ATTRIBUTE_PARENT)?;
            let base = string_attribute(&strings, &attributes, ATTRIBUTE_BASE)?;
            let name = if parent.is_empty() {
                base.to_owned()
            } else {
                format!("{parent}/{base}")
            };
            let compressed = attributes.get(&ATTRIBUTE_COMPRESSED).copied().unwrap_or(0);
            if compressed != 0 {
                return Err(format!("{name}: compressed entries are not supported"));
            }
            let location = Location {
                offset: attributes.get(&ATTRIBUTE_OFFSET).copied().unwrap_or(0),
                size: attributes
                    .get(&ATTRIBUTE_UNCOMPRESSED)
                    .copied()
                    .unwrap_or(0),
            };
            packages.insert(parent.to_owned());
            classes.insert(name, location);
        }
        Ok(Self {
            file,
            index_size,
            classes,
            packages,
        })
    }

    /// Whether the image has a class in this package, such as `java/util`.
    pub fn has_package(&self, package: &str) -> bool {
        self.packages.contains(package)
    }

    /// Whether the image has a class with this internal name, such as `java/lang/Math`.
    pub fn contains(&self, internal_name: &str) -> bool {
        self.classes.contains_key(internal_name)
    }

    /// The bytes of the class file for `internal_name`, or `None` if the image has no such class.
    pub fn read_class(&self, internal_name: &str) -> Result<Option<Vec<u8>>, String> {
        let Some(location) = self.classes.get(internal_name) else {
            return Ok(None);
        };
        let mut bytes = vec![0u8; location.size as usize];
        self.file
            .read_exact_at(&mut bytes, self.index_size + location.offset)
            .map_err(|e| format!("{internal_name}: {e}"))?;
        Ok(Some(bytes))
    }
}

/// Decodes the attributes of the location at `position` in the location table. Each attribute is a
/// byte holding its kind and length, followed by its value in big-endian order.
fn decode_attributes(locations: &[u8], position: usize) -> Result<HashMap<u8, u64>, String> {
    let mut attributes = HashMap::new();
    let mut at = position;
    loop {
        let byte = *locations.get(at).ok_or("truncated location")?;
        at += 1;
        let kind = byte >> 3;
        if kind == ATTRIBUTE_END {
            return Ok(attributes);
        }
        let length = usize::from(byte & 7) + 1;
        let mut value = 0u64;
        for _ in 0..length {
            value = (value << 8) | u64::from(*locations.get(at).ok_or("truncated location")?);
            at += 1;
        }
        attributes.insert(kind, value);
    }
}

/// The NUL-terminated string an attribute refers to, or `""` when the attribute is absent.
fn string_attribute<'a>(
    strings: &'a [u8],
    attributes: &HashMap<u8, u64>,
    kind: u8,
) -> Result<&'a str, String> {
    let Some(&offset) = attributes.get(&kind) else {
        return Ok("");
    };
    let start = offset as usize;
    let end = strings[start..]
        .iter()
        .position(|&byte| byte == 0)
        .map(|length| start + length)
        .ok_or("unterminated string in the image")?;
    std::str::from_utf8(&strings[start..end]).map_err(|_| "image string is not UTF-8".to_owned())
}

#[cfg(test)]
mod tests {
    use super::JImage;
    use std::path::PathBuf;

    /// The `lib/modules` of the JDK in `JAVA_HOME`, when the test runs under `mise`.
    fn modules() -> Option<PathBuf> {
        let home = std::env::var_os("JAVA_HOME")?;
        let path = PathBuf::from(home).join("lib/modules");
        path.is_file().then_some(path)
    }

    #[test]
    fn reads_a_jdk_class_file() {
        let Some(path) = modules() else {
            eprintln!("JAVA_HOME not set; skipping");
            return;
        };
        let image = JImage::open(&path).unwrap();
        assert!(image.contains("java/lang/Math"));
        let bytes = image.read_class("java/lang/Math").unwrap().unwrap();
        assert_eq!(&bytes[..4], &[0xca, 0xfe, 0xba, 0xbe]);
        assert_eq!(image.read_class("no/such/Class").unwrap(), None);
    }
}
