use std::collections::HashMap;

const TAG_UTF8: u8 = 1;
const TAG_INTEGER: u8 = 3;
const TAG_CLASS: u8 = 7;
const TAG_STRING: u8 = 8;
const TAG_FIELD_REF: u8 = 9;
const TAG_METHOD_REF: u8 = 10;
const TAG_INTERFACE_METHOD_REF: u8 = 11;
const TAG_NAME_AND_TYPE: u8 = 12;
const TAG_METHOD_HANDLE: u8 = 15;
const TAG_METHOD_TYPE: u8 = 16;
const TAG_INVOKE_DYNAMIC: u8 = 18;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    Utf8(String),
    Integer(i32),
    Class(u16),
    String(u16),
    NameAndType(u16, u16),
    FieldRef(u16, u16),
    MethodRef(u16, u16),
    InterfaceMethodRef(u16, u16),
    MethodHandle(u8, u16),
    MethodType(u16),
    InvokeDynamic(u16, u16),
}

/// A constant that a bootstrap method takes as an argument.
pub enum BootstrapArgument<'a> {
    MethodType(&'a str),
    MethodHandle {
        kind: u8,
        owner: &'a str,
        name: &'a str,
        descriptor: &'a str,
    },
}

/// A bootstrap method of an `invokedynamic` call: the method that links the call site, and the
/// constants it takes.
pub struct Bootstrap<'a> {
    pub kind: u8,
    pub owner: &'a str,
    pub name: &'a str,
    pub descriptor: &'a str,
    pub arguments: Vec<BootstrapArgument<'a>>,
}

/// Constant pool entries get their index the first time they are requested. Requesting an entry
/// requests the entries it refers to first, so the order matches ASM.
#[derive(Default)]
pub struct ConstantPool {
    entries: Vec<Vec<u8>>,
    indices: HashMap<Key, u16>,
    /// The bootstrap methods, each with its method handle and arguments, in the order of the
    /// `BootstrapMethods` attribute.
    pub(crate) bootstrap_methods: Vec<(u16, Vec<u16>)>,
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

    pub fn interface_method_ref(&mut self, owner: &str, name: &str, descriptor: &str) -> u16 {
        let class = self.class(owner);
        let name_and_type = self.name_and_type(name, descriptor);
        self.add(Key::InterfaceMethodRef(class, name_and_type), || {
            indexed(TAG_INTERFACE_METHOD_REF, &[class, name_and_type])
        })
    }

    pub fn method_handle(&mut self, kind: u8, reference: u16) -> u16 {
        self.add(Key::MethodHandle(kind, reference), || {
            let mut entry = vec![TAG_METHOD_HANDLE, kind];
            entry.extend_from_slice(&reference.to_be_bytes());
            entry
        })
    }

    pub fn method_type(&mut self, descriptor: &str) -> u16 {
        let descriptor = self.utf8(descriptor);
        self.add(Key::MethodType(descriptor), || {
            indexed(TAG_METHOD_TYPE, &[descriptor])
        })
    }

    /// Returns the index of the bootstrap method, adding it if needed. Its arguments are added
    /// first, then its method handle, as ASM does.
    pub fn bootstrap_method(&mut self, bootstrap: &Bootstrap) -> u16 {
        let arguments: Vec<u16> = bootstrap
            .arguments
            .iter()
            .map(|argument| match argument {
                BootstrapArgument::MethodType(descriptor) => self.method_type(descriptor),
                BootstrapArgument::MethodHandle {
                    kind,
                    owner,
                    name,
                    descriptor,
                } => {
                    let reference = self.method_ref(owner, name, descriptor);
                    self.method_handle(*kind, reference)
                }
            })
            .collect();
        let reference = self.method_ref(bootstrap.owner, bootstrap.name, bootstrap.descriptor);
        let handle = self.method_handle(bootstrap.kind, reference);
        match self
            .bootstrap_methods
            .iter()
            .position(|(known, known_arguments)| *known == handle && *known_arguments == arguments)
        {
            Some(index) => index as u16,
            None => {
                self.bootstrap_methods.push((handle, arguments));
                (self.bootstrap_methods.len() - 1) as u16
            }
        }
    }

    pub fn invoke_dynamic(&mut self, bootstrap: u16, name: &str, descriptor: &str) -> u16 {
        let name_and_type = self.name_and_type(name, descriptor);
        self.add(Key::InvokeDynamic(bootstrap, name_and_type), || {
            indexed(TAG_INVOKE_DYNAMIC, &[bootstrap, name_and_type])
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
pub(crate) fn modified_utf8(value: &str) -> Vec<u8> {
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
