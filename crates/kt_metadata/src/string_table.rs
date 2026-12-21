use std::collections::HashMap;

use crate::proto::{Message, delimited};

// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/serialization/JvmStringTable.kt
// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/deserialization/JvmNameResolverBase.kt:PREDEFINED_STRINGS

const FIELD_LOCAL_NAME: u32 = 5;

pub(crate) const PREDEFINED_STRINGS: &[&str] = &[
    "kotlin/Any",
    "kotlin/Nothing",
    "kotlin/Unit",
    "kotlin/Throwable",
    "kotlin/Number",
    "kotlin/Byte",
    "kotlin/Double",
    "kotlin/Float",
    "kotlin/Int",
    "kotlin/Long",
    "kotlin/Short",
    "kotlin/Boolean",
    "kotlin/Char",
    "kotlin/CharSequence",
    "kotlin/String",
    "kotlin/Comparable",
    "kotlin/Enum",
    "kotlin/Array",
    "kotlin/ByteArray",
    "kotlin/DoubleArray",
    "kotlin/FloatArray",
    "kotlin/IntArray",
    "kotlin/LongArray",
    "kotlin/ShortArray",
    "kotlin/BooleanArray",
    "kotlin/CharArray",
    "kotlin/Cloneable",
    "kotlin/Annotation",
    "kotlin/collections/Iterable",
    "kotlin/collections/MutableIterable",
    "kotlin/collections/Collection",
    "kotlin/collections/MutableCollection",
    "kotlin/collections/List",
    "kotlin/collections/MutableList",
    "kotlin/collections/Set",
    "kotlin/collections/MutableSet",
    "kotlin/collections/Map",
    "kotlin/collections/MutableMap",
    "kotlin/collections/Map.Entry",
    "kotlin/collections/MutableMap.MutableEntry",
    "kotlin/collections/Iterator",
    "kotlin/collections/MutableIterator",
    "kotlin/collections/ListIterator",
    "kotlin/collections/MutableListIterator",
];

const FIELD_RANGE: u32 = 1;
const FIELD_PREDEFINED_INDEX: u32 = 2;
const FIELD_OPERATION: u32 = 3;
const FIELD_RECORD: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    DescToClassId = 2,
}

#[derive(Clone, Copy, Default)]
struct Record {
    range: Option<i32>,
    predefined_index: Option<i32>,
    operation: Option<Operation>,
}

impl Record {
    fn is_trivial(&self) -> bool {
        self.predefined_index.is_none() && self.operation.is_none()
    }

    fn to_message(self) -> Message {
        let mut message = Message::new();
        if let Some(range) = self.range {
            message.int32(FIELD_RANGE, range);
        }
        if let Some(index) = self.predefined_index {
            message.int32(FIELD_PREDEFINED_INDEX, index);
        }
        if let Some(operation) = self.operation {
            message.int32(FIELD_OPERATION, operation as i32);
        }
        message
    }
}

/// The string table of a file facade. Strings are numbered in the order they are first used, and
/// well-known class names are stored as predefined indices.
#[derive(Default)]
pub(crate) struct StringTable {
    /// The string indices of the local class names (`StringTableTypes.local_name`).
    pub local_names: Vec<i32>,
    strings: Vec<String>,
    records: Vec<Record>,
    indices: HashMap<String, i32>,
    /// The outer class (JVM internal name) of each inner class of the module: a type of an inner class
    /// is written with its outer type.
    outers: HashMap<String, String>,
}

impl StringTable {
    /// A string table for a file or a class of a module whose inner classes have these outer classes.
    pub fn with_outers(outers: &HashMap<String, String>) -> Self {
        Self {
            outers: outers.clone(),
            ..Self::default()
        }
    }

    /// The outer class of an inner class, as its JVM internal name (`Outer` for `Outer$In`).
    pub fn outer_of(&self, class: &str) -> Option<&str> {
        self.outers.get(class).map(String::as_str)
    }

    pub fn string_index(&mut self, value: &str) -> i32 {
        if let Some(&index) = self.indices.get(value) {
            return index;
        }
        let index = self.push_string(value.to_owned());
        match self.records.last_mut() {
            Some(last) if last.is_trivial() => {
                last.range = Some(last.range.unwrap_or(1) + 1);
            }
            _ => self.records.push(Record::default()),
        }
        self.indices.insert(value.to_owned(), index);
        index
    }

    /// Index of a nested class's name in JVM internal form, such as `Mode$Memory`: a descriptor
    /// that the class id operation reads (`LMode$Memory;`), as kotlinc writes it.
    pub fn nested_class_index(&mut self, class_name: &str) -> i32 {
        if let Some(&index) = self.indices.get(class_name) {
            return index;
        }
        self.push_string(format!("L{};", class_name.replace('.', "$")));
        self.records.push(Record {
            operation: Some(Operation::DescToClassId),
            ..Record::default()
        });
        let index = i32::try_from(self.strings.len() - 1).expect("string table overflow");
        self.indices.insert(class_name.to_owned(), index);
        // A nested class is also named by its JVM name (`C$Companion`, the form a type's class has), which is
        // the same string: a function returning its own companion writes no second `LC$Companion;` (fixture
        // `r15r44a5g2_comp_self`, derived from kotlinc output).
        self.indices
            .entry(class_name.replace('.', "$"))
            .or_insert(index);
        index
    }

    /// Index of the name of a local class declared in a function body (`MainKt$countDown$Tick`): a
    /// plain string, with no class id operation, as kotlinc writes it. An anonymous class keeps the
    /// `class_name_index` form. Derived from kotlinc output (probe `lc1`).
    pub fn local_class_name_index(&mut self, class_name: &str) -> i32 {
        let anonymous = class_name.rsplit('$').next().is_some_and(|last| {
            class_name.contains('$') && last.starts_with(|c: char| c.is_ascii_digit())
        });
        if anonymous {
            return self.class_name_index(class_name);
        }
        if let Some(&index) = self.indices.get(class_name) {
            return index;
        }
        self.push_string(class_name.to_owned());
        self.records.push(Record::default());
        let index = i32::try_from(self.strings.len() - 1).expect("string table overflow");
        self.indices.insert(class_name.to_owned(), index);
        index
    }

    /// Index of the superclass of an anonymous object that is a local class (`MainKt$main$O`): the plain
    /// name, which is also a local name, as kotlinc writes it (derived from kotlinc output, probe
    /// `openobj`: `local_name` is `[0, 1]`, the anonymous object's name and `O`; rmt wrote `LMainKt$main$O;`).
    pub fn local_superclass_name_index(&mut self, class_name: &str) -> i32 {
        let index = self.local_class_name_index(class_name);
        if !self.local_names.contains(&index) {
            self.local_names.push(index);
        }
        index
    }

    /// Index of a class name in JVM internal form, such as `kotlin/Unit`.
    pub fn class_name_index(&mut self, class_name: &str) -> i32 {
        if let Some(&index) = self.indices.get(class_name) {
            return index;
        }
        // A local or anonymous class (its last name after `$` is a number) keeps its plain name; a
        // nested class is a descriptor that the class id operation reads.
        // A dotted name is an enum entry's subclass (`Op.PLUS`), written plain as kotlinc does.
        let anonymous = class_name.rsplit('$').next().is_some_and(|last| {
            class_name.contains('$') && last.starts_with(|c: char| c.is_ascii_digit())
        });
        let local = class_name.contains('.') || anonymous;
        // An anonymous class's name is also listed as a local name when it is recorded.
        // Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/serialization/JvmStringTable.kt:getQualifiedClassNameIndex
        if anonymous {
            self.local_names
                .push(i32::try_from(self.strings.len()).expect("string table overflow"));
        }
        let record = if local {
            self.push_string(class_name.to_owned());
            Record::default()
        } else if let Some(predefined) = predefined_index(class_name) {
            self.push_string(String::new());
            Record {
                predefined_index: Some(predefined),
                ..Record::default()
            }
        } else {
            let descriptor = format!("L{};", class_name.replace('.', "$"));
            self.push_string(descriptor);
            Record {
                operation: Some(Operation::DescToClassId),
                ..Record::default()
            }
        };
        let index = i32::try_from(self.strings.len() - 1).expect("string table overflow");
        self.records.push(record);
        self.indices.insert(class_name.to_owned(), index);
        index
    }

    /// The record list, written as the start of the metadata payload.
    pub fn serialize_records(&self) -> Vec<u8> {
        let mut table = Message::new();
        for record in &self.records {
            table.message(FIELD_RECORD, record.to_message());
        }
        if !self.local_names.is_empty() {
            table.packed_int32s(FIELD_LOCAL_NAME, &self.local_names);
        }
        delimited(&table.into_bytes())
    }

    pub fn into_strings(self) -> Vec<String> {
        self.strings
    }

    fn push_string(&mut self, value: String) -> i32 {
        let index = i32::try_from(self.strings.len()).expect("string table overflow");
        self.strings.push(value);
        index
    }
}

fn predefined_index(class_name: &str) -> Option<i32> {
    // A nested predefined class is listed with a dot (`kotlin/collections/Map.Entry`); the JVM
    // internal form has `$` (`kotlin/collections/Map$Entry`).
    let class_name = class_name.replace('$', ".");
    PREDEFINED_STRINGS
        .iter()
        .position(|name| *name == class_name)
        .map(|index| i32::try_from(index).expect("predefined table is small"))
}
