use std::collections::HashMap;

const TAG_UTF8: u8 = 1;
const TAG_INTEGER: u8 = 3;
const TAG_CLASS: u8 = 7;
const TAG_STRING: u8 = 8;
const TAG_FIELD_REF: u8 = 9;
const TAG_METHOD_REF: u8 = 10;
const TAG_NAME_AND_TYPE: u8 = 12;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    Utf8(String),
    Integer(i32),
    Class(u16),
    String(u16),
    NameAndType(u16, u16),
    FieldRef(u16, u16),
    MethodRef(u16, u16),
}

/// Constant pool entries get their index the first time they are requested. Requesting an entry
/// requests the entries it refers to first, so the order matches ASM.
#[derive(Default)]
pub struct ConstantPool {
    entries: Vec<Vec<u8>>,
    indices: HashMap<Key, u16>,
}

impl ConstantPool {
    pub fn utf8(&mut self, value: &str) -> u16 {
        self.add(Key::Utf8(value.to_owned()), || {
            let bytes = modified_utf8(value);
            let length = u16::try_from(bytes.len()).expect("UTF-8 constant exceeds 65535 bytes");
            let mut entry = vec![TAG_UTF8];
            entry.extend_from_slice(&length.to_be_bytes());
            entry.extend_from_slice(&bytes);
            entry
        })
    }

    pub fn integer(&mut self, value: i32) -> u16 {
        self.add(Key::Integer(value), || {
            let mut entry = vec![TAG_INTEGER];
            entry.extend_from_slice(&value.to_be_bytes());
            entry
        })
    }

    pub fn class(&mut self, internal_name: &str) -> u16 {
        let name = self.utf8(internal_name);
        self.add(Key::Class(name), || indexed(TAG_CLASS, &[name]))
    }

    pub fn string(&mut self, value: &str) -> u16 {
        let text = self.utf8(value);
        self.add(Key::String(text), || indexed(TAG_STRING, &[text]))
    }

    pub fn name_and_type(&mut self, name: &str, descriptor: &str) -> u16 {
        let name = self.utf8(name);
        let descriptor = self.utf8(descriptor);
        self.add(Key::NameAndType(name, descriptor), || {
            indexed(TAG_NAME_AND_TYPE, &[name, descriptor])
        })
    }

    pub fn field_ref(&mut self, owner: &str, name: &str, descriptor: &str) -> u16 {
        let class = self.class(owner);
        let name_and_type = self.name_and_type(name, descriptor);
        self.add(Key::FieldRef(class, name_and_type), || {
            indexed(TAG_FIELD_REF, &[class, name_and_type])
        })
    }

    pub fn method_ref(&mut self, owner: &str, name: &str, descriptor: &str) -> u16 {
        let class = self.class(owner);
        let name_and_type = self.name_and_type(name, descriptor);
        self.add(Key::MethodRef(class, name_and_type), || {
            indexed(TAG_METHOD_REF, &[class, name_and_type])
        })
    }

    pub(crate) fn write_to(&self, out: &mut Vec<u8>) {
        let count = u16::try_from(self.entries.len() + 1).expect("constant pool overflow");
        out.extend_from_slice(&count.to_be_bytes());
        for entry in &self.entries {
            out.extend_from_slice(entry);
        }
    }

    fn add(&mut self, key: Key, encode: impl FnOnce() -> Vec<u8>) -> u16 {
        if let Some(&index) = self.indices.get(&key) {
            return index;
        }
        let index = u16::try_from(self.entries.len() + 1).expect("constant pool overflow");
        self.entries.push(encode());
        self.indices.insert(key, index);
        index
    }
}

fn indexed(tag: u8, indices: &[u16]) -> Vec<u8> {
    let mut entry = vec![tag];
    for index in indices {
        entry.extend_from_slice(&index.to_be_bytes());
    }
    entry
}

/// Modified UTF-8 as stored in class files: NUL is 0xC0 0x80 and supplementary characters are
/// surrogate pairs, each encoded in three bytes.
fn modified_utf8(value: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    for unit in value.encode_utf16() {
        match unit {
            0x0001..=0x007F => out.push(unit as u8),
            0x0000..=0x07FF => {
                out.push(0xC0 | (unit >> 6) as u8);
                out.push(0x80 | (unit & 0x3F) as u8);
            }
            _ => {
                out.push(0xE0 | (unit >> 12) as u8);
                out.push(0x80 | ((unit >> 6) & 0x3F) as u8);
                out.push(0x80 | (unit & 0x3F) as u8);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nul_and_non_ascii_use_modified_utf8() {
        assert_eq!(modified_utf8("\0"), vec![0xC0, 0x80]);
        assert_eq!(modified_utf8("\u{e9}"), vec![0xC3, 0xA9]);
        assert_eq!(modified_utf8("\u{1F600}").len(), 6);
    }

    #[test]
    fn entries_are_numbered_in_request_order() {
        let mut pool = ConstantPool::default();
        assert_eq!(pool.class("MainKt"), 2);
        assert_eq!(pool.class("java/lang/Object"), 4);
        assert_eq!(pool.utf8("MainKt"), 1);
    }
}
