//! The constant pool, the bootstrap methods and the type table of the frames of a class being
//! written. Entries get their index when they are first requested, which is what decides the
//! order of a constant pool.
//!
//! ASM: org/objectweb/asm/SymbolTable.java and Symbol.java (ASM 9.6). ASM's hash table only
//! finds existing entries; a map does the same here.

use std::collections::HashMap;

use crate::bytes::ByteVector;
use crate::descriptor::arguments_and_return_sizes;

pub const CONSTANT_CLASS_TAG: i32 = 7;
pub const CONSTANT_FIELDREF_TAG: i32 = 9;
pub const CONSTANT_METHODREF_TAG: i32 = 10;
pub const CONSTANT_INTERFACE_METHODREF_TAG: i32 = 11;
pub const CONSTANT_STRING_TAG: i32 = 8;
pub const CONSTANT_INTEGER_TAG: i32 = 3;
pub const CONSTANT_FLOAT_TAG: i32 = 4;
pub const CONSTANT_LONG_TAG: i32 = 5;
pub const CONSTANT_DOUBLE_TAG: i32 = 6;
pub const CONSTANT_NAME_AND_TYPE_TAG: i32 = 12;
pub const CONSTANT_UTF8_TAG: i32 = 1;
pub const CONSTANT_METHOD_HANDLE_TAG: i32 = 15;
pub const CONSTANT_METHOD_TYPE_TAG: i32 = 16;
pub const CONSTANT_DYNAMIC_TAG: i32 = 17;
pub const CONSTANT_INVOKE_DYNAMIC_TAG: i32 = 18;
pub const CONSTANT_MODULE_TAG: i32 = 19;
pub const CONSTANT_PACKAGE_TAG: i32 = 20;

/// A constant pool entry as the writers use it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub index: i32,
    pub tag: i32,
    pub owner: String,
    pub name: String,
    pub value: String,
    pub data: i64,
}

impl Symbol {
    pub fn arguments_and_return_sizes(&self) -> i32 {
        arguments_and_return_sizes(&self.value)
    }
}

/// A constant that `ldc`, a field's `ConstantValue` or a bootstrap argument can hold.
#[derive(Debug, Clone, PartialEq)]
pub enum Constant {
    Int(i32),
    Float(f32),
    Long(i64),
    Double(f64),
    String(String),
    /// A class by internal name, or an array or primitive by descriptor.
    Class(String),
    MethodType(String),
    Handle(Handle),
}

/// A method handle constant (`Handle`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Handle {
    pub tag: i32,
    pub owner: String,
    pub name: String,
    pub descriptor: String,
    pub is_interface: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key {
    Utf8(String),
    Utf8Reference(i32, String),
    Member(i32, String, String, String),
    Bits32(i32, i32),
    Bits64(i32, i64),
    NameAndType(String, String),
    MethodHandle(i32, String, String, String),
    Dynamic(i32, String, String, i32),
}

/// What the type table of the frames holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeEntry {
    /// A class by internal name (or an array descriptor).
    Type(String),
    /// The type `new` makes at a bytecode offset, before its constructor runs.
    Uninitialized(String, i32),
}

pub struct SymbolTable {
    class_name: String,
    major_version: i32,
    entries: HashMap<Key, usize>,
    symbols: Vec<Symbol>,
    /// The `info` field of the class symbols: the index in `InnerClasses` plus one.
    class_info: HashMap<i32, i32>,
    constant_pool_count: i32,
    constant_pool: ByteVector,
    bootstrap_method_count: i32,
    bootstrap_methods: Option<ByteVector>,
    bootstrap_entries: HashMap<Vec<u8>, i32>,
    types: Vec<TypeEntry>,
    type_index: HashMap<String, i32>,
    uninitialized_index: HashMap<(String, i32), i32>,
    merged: HashMap<(i32, i32), i32>,
    /// `ClassWriter.getCommonSuperClass`: kotlinc's always answers `java/lang/Object`.
    common_super_class: fn(&str, &str) -> String,
    /// The first size this class cannot hold (row 15r44c7d): a count or a string that does not
    /// fit its field. The writer keeps going with a placeholder value, and `ClassWriter::to_bytes`
    /// returns this error instead of the bytes.
    error: Option<String>,
}

/// kotlinc's `BinaryClassWriter.getCommonSuperClass`.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/ClassBuilderFactories.java:BinaryClassWriter
pub fn kotlin_common_super_class(_type1: &str, _type2: &str) -> String {
    "java/lang/Object".to_owned()
}

impl Default for SymbolTable {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolTable {
    pub fn new() -> Self {
        SymbolTable {
            class_name: String::new(),
            major_version: 0,
            entries: HashMap::new(),
            symbols: Vec::new(),
            class_info: HashMap::new(),
            constant_pool_count: 1,
            constant_pool: ByteVector::new(),
            bootstrap_method_count: 0,
            bootstrap_methods: None,
            bootstrap_entries: HashMap::new(),
            types: Vec::new(),
            type_index: HashMap::new(),
            uninitialized_index: HashMap::new(),
            merged: HashMap::new(),
            common_super_class: kotlin_common_super_class,
            error: None,
        }
    }

    /// Latches `reason` as the class's error; the first one wins.
    pub fn fail(&mut self, reason: String) {
        self.error.get_or_insert(reason);
    }

    /// The class's error, if one was latched.
    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }

    /// A count or index that a class file writes as `u2`: the value, or 0 with the error latched
    /// when it does not fit (row 15r44c7d).
    pub fn short_value(&mut self, value: usize, what: &str) -> i32 {
        match u16::try_from(value) {
            Ok(value) => i32::from(value),
            Err(_) => {
                self.fail(format!("{what} is {value}, the limit is 65535"));
                0
            }
        }
    }

    /// A length that a class file writes as `u4`: the value, or 0 with the error latched when it
    /// does not fit an `int` (row 15r44c7d).
    pub fn int_value(&mut self, value: usize, what: &str) -> i32 {
        match i32::try_from(value) {
            Ok(value) => value,
            Err(_) => {
                self.fail(format!("{what} is {value} bytes, the limit is 2147483647"));
                0
            }
        }
    }

    pub fn major_version(&self) -> i32 {
        self.major_version
    }

    pub fn class_name(&self) -> &str {
        &self.class_name
    }

    pub fn set_major_version_and_class_name(
        &mut self,
        major_version: i32,
        class_name: &str,
    ) -> i32 {
        self.major_version = major_version;
        self.class_name = class_name.to_owned();
        self.add_constant_class(class_name).index
    }

    pub fn constant_pool_count(&self) -> i32 {
        self.constant_pool_count
    }

    pub fn constant_pool_length(&self) -> usize {
        self.constant_pool.len()
    }

    pub fn put_constant_pool(&self, output: &mut ByteVector) {
        output
            .put_short(self.constant_pool_count)
            .put_bytes(&self.constant_pool.data);
    }

    pub fn compute_bootstrap_methods_size(&mut self) -> usize {
        match &self.bootstrap_methods {
            Some(methods) => {
                let length = methods.len();
                self.add_constant_utf8("BootstrapMethods");
                8 + length
            }
            None => 0,
        }
    }

    pub fn has_bootstrap_methods(&self) -> bool {
        self.bootstrap_methods.is_some()
    }

    pub fn put_bootstrap_methods(&mut self, output: &mut ByteVector) {
        if self.bootstrap_methods.is_some() {
            let name = self.add_constant_utf8("BootstrapMethods");
            let size = self
                .bootstrap_methods
                .as_ref()
                .map_or(0, |methods| methods.len());
            let length = self.int_value(size + 2, "BootstrapMethods attribute");
            let count = self.short_value(self.bootstrap_method_count as usize, "bootstrap methods");
            output.put_short(name).put_int(length).put_short(count);
            if let Some(methods) = &self.bootstrap_methods {
                output.put_bytes(&methods.data);
            }
        }
    }

    fn existing(&self, key: &Key) -> Option<Symbol> {
        self.entries.get(key).map(|&at| self.symbols[at].clone())
    }

    fn insert(&mut self, key: Key, symbol: Symbol) -> Symbol {
        self.entries.insert(key, self.symbols.len());
        self.symbols.push(symbol.clone());
        symbol
    }

    fn next_index(&mut self) -> i32 {
        let index = self.constant_pool_count;
        self.constant_pool_count += 1;
        index
    }

    pub fn add_constant(&mut self, value: &Constant) -> Symbol {
        match value {
            Constant::Int(value) => self.add_constant_integer(*value),
            Constant::Float(value) => self.add_constant_float(*value),
            Constant::Long(value) => self.add_constant_long(*value),
            Constant::Double(value) => self.add_constant_double(*value),
            Constant::String(value) => self.add_constant_string(value),
            Constant::Class(value) => self.add_constant_class(value),
            Constant::MethodType(value) => self.add_constant_method_type(value),
            Constant::Handle(handle) => self.add_constant_method_handle(handle),
        }
    }

    pub fn add_constant_class(&mut self, value: &str) -> Symbol {
        self.add_constant_utf8_reference(CONSTANT_CLASS_TAG, value)
    }

    /// The `info` of a class symbol (`Symbol.info`), which `visitInnerClass` uses.
    pub fn class_info(&self, index: i32) -> i32 {
        self.class_info.get(&index).copied().unwrap_or(0)
    }

    pub fn set_class_info(&mut self, index: i32, info: i32) {
        self.class_info.insert(index, info);
    }

    pub fn add_constant_fieldref(&mut self, owner: &str, name: &str, descriptor: &str) -> Symbol {
        self.add_constant_member_reference(CONSTANT_FIELDREF_TAG, owner, name, descriptor)
    }

    pub fn add_constant_methodref(
        &mut self,
        owner: &str,
        name: &str,
        descriptor: &str,
        is_interface: bool,
    ) -> Symbol {
        let tag = if is_interface {
            CONSTANT_INTERFACE_METHODREF_TAG
        } else {
            CONSTANT_METHODREF_TAG
        };
        self.add_constant_member_reference(tag, owner, name, descriptor)
    }

    fn add_constant_member_reference(
        &mut self,
        tag: i32,
        owner: &str,
        name: &str,
        descriptor: &str,
    ) -> Symbol {
        let key = Key::Member(
            tag,
            owner.to_owned(),
            name.to_owned(),
            descriptor.to_owned(),
        );
        if let Some(found) = self.existing(&key) {
            return found;
        }
        let class = self.add_constant_class(owner).index;
        let name_and_type = self.add_constant_name_and_type(name, descriptor);
        self.constant_pool.put122(tag, class, name_and_type);
        let index = self.next_index();
        self.insert(
            key,
            Symbol {
                index,
                tag,
                owner: owner.to_owned(),
                name: name.to_owned(),
                value: descriptor.to_owned(),
                data: 0,
            },
        )
    }

    pub fn add_constant_string(&mut self, value: &str) -> Symbol {
        self.add_constant_utf8_reference(CONSTANT_STRING_TAG, value)
    }

    pub fn add_constant_integer(&mut self, value: i32) -> Symbol {
        self.add_constant_integer_or_float(CONSTANT_INTEGER_TAG, value)
    }

    pub fn add_constant_float(&mut self, value: f32) -> Symbol {
        self.add_constant_integer_or_float(CONSTANT_FLOAT_TAG, value.to_bits() as i32)
    }

    fn add_constant_integer_or_float(&mut self, tag: i32, value: i32) -> Symbol {
        let key = Key::Bits32(tag, value);
        if let Some(found) = self.existing(&key) {
            return found;
        }
        self.constant_pool.put_byte(tag).put_int(value);
        let index = self.next_index();
        self.insert(
            key,
            Symbol {
                index,
                tag,
                owner: String::new(),
                name: String::new(),
                value: String::new(),
                data: i64::from(value),
            },
        )
    }

    pub fn add_constant_long(&mut self, value: i64) -> Symbol {
        self.add_constant_long_or_double(CONSTANT_LONG_TAG, value)
    }

    pub fn add_constant_double(&mut self, value: f64) -> Symbol {
        self.add_constant_long_or_double(CONSTANT_DOUBLE_TAG, value.to_bits() as i64)
    }

    fn add_constant_long_or_double(&mut self, tag: i32, value: i64) -> Symbol {
        let key = Key::Bits64(tag, value);
        if let Some(found) = self.existing(&key) {
            return found;
        }
        let index = self.constant_pool_count;
        self.constant_pool.put_byte(tag).put_long(value);
        self.constant_pool_count += 2;
        self.insert(
            key,
            Symbol {
                index,
                tag,
                owner: String::new(),
                name: String::new(),
                value: String::new(),
                data: value,
            },
        )
    }

    pub fn add_constant_name_and_type(&mut self, name: &str, descriptor: &str) -> i32 {
        let key = Key::NameAndType(name.to_owned(), descriptor.to_owned());
        if let Some(found) = self.existing(&key) {
            return found.index;
        }
        let name_index = self.add_constant_utf8(name);
        let descriptor_index = self.add_constant_utf8(descriptor);
        self.constant_pool
            .put122(CONSTANT_NAME_AND_TYPE_TAG, name_index, descriptor_index);
        let index = self.next_index();
        self.insert(
            key,
            Symbol {
                index,
                tag: CONSTANT_NAME_AND_TYPE_TAG,
                owner: String::new(),
                name: name.to_owned(),
                value: descriptor.to_owned(),
                data: 0,
            },
        )
        .index
    }

    pub fn add_constant_utf8(&mut self, value: &str) -> i32 {
        let key = Key::Utf8(value.to_owned());
        if let Some(found) = self.existing(&key) {
            return found.index;
        }
        if let Err(reason) = self
            .constant_pool
            .put_byte(CONSTANT_UTF8_TAG)
            .put_utf8(value)
        {
            self.fail(reason);
        }
        let index = self.next_index();
        self.insert(
            key,
            Symbol {
                index,
                tag: CONSTANT_UTF8_TAG,
                owner: String::new(),
                name: String::new(),
                value: value.to_owned(),
                data: 0,
            },
        )
        .index
    }

    pub fn add_constant_method_handle(&mut self, handle: &Handle) -> Symbol {
        let key = Key::MethodHandle(
            handle.tag,
            handle.owner.clone(),
            handle.name.clone(),
            handle.descriptor.clone(),
        );
        if let Some(found) = self.existing(&key) {
            return found;
        }
        const H_PUTSTATIC: i32 = 4;
        let reference = if handle.tag <= H_PUTSTATIC {
            self.add_constant_fieldref(&handle.owner, &handle.name, &handle.descriptor)
                .index
        } else {
            self.add_constant_methodref(
                &handle.owner,
                &handle.name,
                &handle.descriptor,
                handle.is_interface,
            )
            .index
        };
        self.constant_pool
            .put112(CONSTANT_METHOD_HANDLE_TAG, handle.tag, reference);
        let index = self.next_index();
        self.insert(
            key,
            Symbol {
                index,
                tag: CONSTANT_METHOD_HANDLE_TAG,
                owner: handle.owner.clone(),
                name: handle.name.clone(),
                value: handle.descriptor.clone(),
                data: i64::from(handle.tag),
            },
        )
    }

    pub fn add_constant_method_type(&mut self, descriptor: &str) -> Symbol {
        self.add_constant_utf8_reference(CONSTANT_METHOD_TYPE_TAG, descriptor)
    }

    pub fn add_constant_invoke_dynamic(
        &mut self,
        name: &str,
        descriptor: &str,
        bootstrap: &Handle,
        arguments: &[Constant],
    ) -> Symbol {
        let bootstrap_index = self.add_bootstrap_method(bootstrap, arguments);
        let tag = CONSTANT_INVOKE_DYNAMIC_TAG;
        let key = Key::Dynamic(tag, name.to_owned(), descriptor.to_owned(), bootstrap_index);
        if let Some(found) = self.existing(&key) {
            return found;
        }
        let name_and_type = self.add_constant_name_and_type(name, descriptor);
        self.constant_pool
            .put122(tag, bootstrap_index, name_and_type);
        let index = self.next_index();
        self.insert(
            key,
            Symbol {
                index,
                tag,
                owner: String::new(),
                name: name.to_owned(),
                value: descriptor.to_owned(),
                data: i64::from(bootstrap_index),
            },
        )
    }

    fn add_constant_utf8_reference(&mut self, tag: i32, value: &str) -> Symbol {
        let key = Key::Utf8Reference(tag, value.to_owned());
        if let Some(found) = self.existing(&key) {
            return found;
        }
        let utf8 = self.add_constant_utf8(value);
        self.constant_pool.put12(tag, utf8);
        let index = self.next_index();
        self.insert(
            key,
            Symbol {
                index,
                tag,
                owner: String::new(),
                name: String::new(),
                value: value.to_owned(),
                data: 0,
            },
        )
    }

    /// Adds a bootstrap method; an identical one already present is reused (its arguments'
    /// constants stay in the pool, as in ASM).
    pub fn add_bootstrap_method(&mut self, handle: &Handle, arguments: &[Constant]) -> i32 {
        let argument_indexes: Vec<i32> = arguments
            .iter()
            .map(|argument| self.add_constant(argument).index)
            .collect();
        let handle_index = self.add_constant_method_handle(handle).index;
        let mut entry = ByteVector::new();
        entry.put_short(handle_index);
        let argument_count = self.short_value(argument_indexes.len(), "bootstrap method arguments");
        entry.put_short(argument_count);
        for index in argument_indexes {
            entry.put_short(index);
        }
        if let Some(&found) = self.bootstrap_entries.get(&entry.data) {
            return found;
        }
        let methods = self.bootstrap_methods.get_or_insert_with(ByteVector::new);
        methods.put_bytes(&entry.data);
        let index = self.bootstrap_method_count;
        self.bootstrap_method_count += 1;
        self.bootstrap_entries.insert(entry.data, index);
        index
    }

    // ---- the type table of frames ----

    pub fn type_entry(&self, index: i32) -> &TypeEntry {
        &self.types[usize::try_from(index).expect("a type index")]
    }

    /// The type at `index`, if the table has one there.
    pub fn try_type_entry(&self, index: i32) -> Option<&TypeEntry> {
        usize::try_from(index)
            .ok()
            .and_then(|index| self.types.get(index))
    }

    pub fn add_type(&mut self, value: &str) -> i32 {
        if let Some(&found) = self.type_index.get(value) {
            return found;
        }
        let index = self.next_type_index();
        self.types.push(TypeEntry::Type(value.to_owned()));
        self.type_index.insert(value.to_owned(), index);
        index
    }

    /// The index of the next type entry; past `i32::MAX` it is an error, not a panic.
    fn next_type_index(&mut self) -> i32 {
        match i32::try_from(self.types.len()) {
            Ok(index) => index,
            Err(_) => {
                self.fail(format!(
                    "{} frame types, the limit is 2147483647",
                    self.types.len()
                ));
                0
            }
        }
    }

    pub fn add_uninitialized_type(&mut self, value: &str, bytecode_offset: i32) -> i32 {
        let key = (value.to_owned(), bytecode_offset);
        if let Some(&found) = self.uninitialized_index.get(&key) {
            return found;
        }
        let index = self.next_type_index();
        self.types
            .push(TypeEntry::Uninitialized(value.to_owned(), bytecode_offset));
        self.uninitialized_index.insert(key, index);
        index
    }

    pub fn add_merged_type(&mut self, type1: i32, type2: i32) -> i32 {
        let key = if type1 < type2 {
            (type1, type2)
        } else {
            (type2, type1)
        };
        if let Some(&found) = self.merged.get(&key) {
            return found;
        }
        let name = |index: i32, table: &Self| match table.type_entry(index) {
            TypeEntry::Type(value) | TypeEntry::Uninitialized(value, _) => value.clone(),
        };
        let common = (self.common_super_class)(&name(type1, self), &name(type2, self));
        let index = self.add_type(&common);
        self.merged.insert(key, index);
        index
    }

    /// The internal name of a type table entry.
    pub fn type_value(&self, index: i32) -> &str {
        match self.type_entry(index) {
            TypeEntry::Type(value) | TypeEntry::Uninitialized(value, _) => value,
        }
    }
}
