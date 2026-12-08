//! Reads the class files of a JDK from its module image, `lib/modules` (the jimage format that the
//! JDK's `jrt` file system uses). The index tables are read into memory and searched through the
//! image's own perfect hash table, as the JDK's `BasicImageReader.findLocation` does, so opening the
//! image does not decode its ~30k locations; class bytes are read on demand.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;

const MAGIC: u32 = 0xCAFE_DADA;
const HEADER_SIZE: u64 = 28;

/// `ImageStringsReader.HASH_MULTIPLIER`, the FNV prime the image's hash table is built with.
const HASH_MULTIPLIER: u32 = 0x0100_0193;

/// Attribute kinds of an image location (`ImageLocation` in the JDK).
const ATTRIBUTE_END: u8 = 0;
const ATTRIBUTE_MODULE: u8 = 1;
const ATTRIBUTE_PARENT: u8 = 2;
const ATTRIBUTE_BASE: u8 = 3;
const ATTRIBUTE_EXTENSION: u8 = 4;
const ATTRIBUTE_OFFSET: u8 = 5;
const ATTRIBUTE_COMPRESSED: u8 = 6;
const ATTRIBUTE_UNCOMPRESSED: u8 = 7;

/// The flag of a `/packages/<package>` entry for a module that has resources in the package.
const PACKAGE_HAS_RESOURCES: u32 = 4;

/// The attributes of one location, indexed by kind (absent ones are 0, as the JDK reads them).
type Attributes = [u64; 8];

pub struct JImage {
    file: File,
    index_size: u64,
    /// The hash table's redirect entries (`ImageHeader.getTableLength()` of them).
    redirect: Vec<i32>,
    /// The offset of each location in `locations`, in hash table order.
    offsets: Vec<u32>,
    locations: Vec<u8>,
    strings: Vec<u8>,
    /// The modules that hold classes of a package (slash-separated), read from the image's
    /// `/packages/<package>` resource the first time the package is asked for.
    modules: RefCell<HashMap<String, Vec<String>>>,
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
        let mut tables = vec![0u8; (table_length * 8) as usize];
        file.read_exact_at(&mut tables, HEADER_SIZE)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let (redirect, offsets) = tables.split_at(table_length as usize * 4);
        let redirect = redirect
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| i32::from_le_bytes(*chunk))
            .collect();
        let offsets = offsets
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| u32::from_le_bytes(*chunk))
            .collect();
        let mut locations = vec![0u8; locations_size as usize];
        file.read_exact_at(&mut locations, tables_start)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let mut strings = vec![0u8; strings_size as usize];
        file.read_exact_at(&mut strings, tables_start + locations_size)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Self {
            file,
            index_size,
            redirect,
            offsets,
            locations,
            strings,
            modules: RefCell::new(HashMap::new()),
        })
    }

    /// Whether the image has a class in this package, such as `java/util`.
    pub fn has_package(&self, package: &str) -> bool {
        self.with_modules(package, |modules| !modules.is_empty())
    }

    /// Whether the image has a class with this internal name, such as `java/lang/Math`.
    pub fn contains(&self, internal_name: &str) -> bool {
        self.class_location(internal_name).is_some()
    }

    /// The bytes of the class file for `internal_name`, or `None` if the image has no such class.
    pub fn read_class(&self, internal_name: &str) -> Result<Option<Vec<u8>>, String> {
        let Some(attributes) = self.class_location(internal_name) else {
            return Ok(None);
        };
        self.resource(&attributes, internal_name).map(Some)
    }

    /// The location of a class file: `/<module>/<internal name>.class` in each module that holds
    /// classes of its package.
    fn class_location(&self, internal_name: &str) -> Option<Attributes> {
        let package = internal_name
            .rsplit_once('/')
            .map_or("", |(package, _)| package);
        self.with_modules(package, |modules| {
            modules
                .iter()
                .find_map(|module| self.find_location(&format!("/{module}/{internal_name}.class")))
        })
    }

    /// Runs `f` on the modules that hold resources of `package`, reading them from the image's
    /// `/packages/<dotted package>` resource on first use: one pair of little-endian `int`s per
    /// module, flags and the module name's offset in the strings. Derived from the JDK 27 image
    /// (`mise` java 27), not from the JDK source: flag 4 is set exactly when the module has
    /// resources in the package (911 entries, 867 of them with classes), and it is clear for a
    /// module that only has subpackages of it (323 entries, flags 2). A package whose resources
    /// are not classes (44 entries) counts as a package, which the old full scan did not.
    fn with_modules<R>(&self, package: &str, f: impl FnOnce(&[String]) -> R) -> R {
        if let Some(modules) = self.modules.borrow().get(package) {
            return f(modules);
        }
        let mut modules = Vec::new();
        let name = format!("/packages/{}", package.replace('/', "."));
        if !package.is_empty()
            && let Some(attributes) = self.find_location(&name)
            && let Ok(bytes) = self.resource(&attributes, &name)
        {
            for pair in bytes.as_chunks::<8>().0 {
                let flags = u32::from_le_bytes([pair[0], pair[1], pair[2], pair[3]]);
                let offset = u32::from_le_bytes([pair[4], pair[5], pair[6], pair[7]]);
                if flags & PACKAGE_HAS_RESOURCES != 0
                    && let Ok(module) = self.string(u64::from(offset))
                {
                    modules.push(module.to_owned());
                }
            }
        }
        let result = f(&modules);
        self.modules
            .borrow_mut()
            .insert(package.to_owned(), modules);
        result
    }

    /// The bytes of an uncompressed resource.
    fn resource(&self, attributes: &Attributes, name: &str) -> Result<Vec<u8>, String> {
        if attributes[usize::from(ATTRIBUTE_COMPRESSED)] != 0 {
            return Err(format!("{name}: compressed entries are not supported"));
        }
        let mut bytes = vec![0u8; attributes[usize::from(ATTRIBUTE_UNCOMPRESSED)] as usize];
        self.file
            .read_exact_at(
                &mut bytes,
                self.index_size + attributes[usize::from(ATTRIBUTE_OFFSET)],
            )
            .map_err(|e| format!("{name}: {e}"))?;
        Ok(bytes)
    }

    /// The location of a full image name such as `/java.base/java/lang/Math.class`, found through
    /// the hash table and checked against the name (`BasicImageReader.findLocation`).
    fn find_location(&self, name: &str) -> Option<Attributes> {
        let count = self.redirect.len() as u32;
        if count == 0 {
            return None;
        }
        let value = self.redirect[(hash(name, HASH_MULTIPLIER) % count) as usize];
        let index = match value {
            0 => return None,
            value if value < 0 => (-1 - value) as u32,
            seed => hash(name, seed as u32) % count,
        };
        let offset = *self.offsets.get(index as usize)?;
        let attributes = decode_attributes(&self.locations, offset as usize).ok()?;
        self.verify(name, &attributes).then_some(attributes)
    }

    /// Whether the location's module, parent, base and extension spell `name`
    /// (`ImageLocation.verify`): `/module/` when there is a module, `parent/` when there is a
    /// parent, the base, and `.extension` when there is an extension.
    fn verify(&self, name: &str, attributes: &Attributes) -> bool {
        // An absent attribute is the empty string; an unreadable one matches nothing.
        let part = |kind: u8| match attributes[usize::from(kind)] {
            0 => "",
            offset => self.string(offset).unwrap_or("\0"),
        };
        let mut rest = name;
        let module = part(ATTRIBUTE_MODULE);
        if !module.is_empty() {
            let Some(after) = rest
                .strip_prefix('/')
                .and_then(|r| r.strip_prefix(module))
                .and_then(|r| r.strip_prefix('/'))
            else {
                return false;
            };
            rest = after;
        }
        let parent = part(ATTRIBUTE_PARENT);
        if !parent.is_empty() {
            let Some(after) = rest.strip_prefix(parent).and_then(|r| r.strip_prefix('/')) else {
                return false;
            };
            rest = after;
        }
        let Some(after) = rest.strip_prefix(part(ATTRIBUTE_BASE)) else {
            return false;
        };
        rest = after;
        let extension = part(ATTRIBUTE_EXTENSION);
        if !extension.is_empty() {
            let Some(after) = rest
                .strip_prefix('.')
                .and_then(|r| r.strip_prefix(extension))
            else {
                return false;
            };
            rest = after;
        }
        rest.is_empty()
    }

    /// The NUL-terminated string at `offset` in the strings table (offset 0 is the empty string).
    fn string(&self, offset: u64) -> Result<&str, String> {
        let start = offset as usize;
        let tail = self
            .strings
            .get(start..)
            .ok_or("string offset beyond the image")?;
        let end = tail
            .iter()
            .position(|&byte| byte == 0)
            .ok_or("unterminated string in the image")?;
        std::str::from_utf8(&tail[..end]).map_err(|_| "image string is not UTF-8".to_owned())
    }
}

/// `ImageStringsReader.hashCode(name, seed)`: FNV-1 over the name's bytes, masked to a positive
/// `int`. Image names are ASCII here (class and package names of the JDK).
fn hash(name: &str, seed: u32) -> u32 {
    let mut hash = seed;
    for &byte in name.as_bytes() {
        hash = hash.wrapping_mul(HASH_MULTIPLIER) ^ u32::from(byte);
    }
    hash & 0x7FFF_FFFF
}

/// Decodes the attributes of the location at `position` in the location table. Each attribute is a
/// byte holding its kind and length, followed by its value in big-endian order.
fn decode_attributes(locations: &[u8], position: usize) -> Result<Attributes, String> {
    let mut attributes = [0u64; 8];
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
        // Kinds are 0..=7 in the JDK; a larger one would be a newer format, which is ignored.
        if let Some(slot) = attributes.get_mut(usize::from(kind)) {
            *slot = value;
        }
    }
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
        assert!(!image.contains("java/lang/NoSuchClass"));
        assert!(image.contains("java/sql/Connection"));
        assert!(image.contains("java/util/Map$Entry"));
        assert!(image.has_package("java/util"));
        assert!(image.has_package("java/util/concurrent"));
        assert!(!image.has_package("java"));
        assert!(!image.has_package("no/such"));
    }
}
