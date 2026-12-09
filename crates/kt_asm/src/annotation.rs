//! Annotation values, encoded when they are visited, so that their constants enter the pool in
//! visit order.
//!
//! ASM: org/objectweb/asm/AnnotationWriter.java (ASM 9.6), for element values without nested
//! annotations.

use crate::bytes::ByteVector;
use crate::symbols::SymbolTable;

#[derive(Debug, Clone, PartialEq)]
pub enum AnnotationValue {
    String(String),
    Int(i32),
    Boolean(bool),
    /// An enum constant: its type descriptor and its name.
    Enum(String, String),
    /// A class literal by descriptor (`Ljava/lang/String;`, `I`).
    Class(String),
    Array(Vec<AnnotationValue>),
    /// A nested annotation: its descriptor and its element values.
    Annotation(String, Vec<(String, AnnotationValue)>),
}

/// Encodes one annotation: its type's descriptor and its named element values.
pub fn encode_annotation(
    symbols: &mut SymbolTable,
    descriptor: &str,
    values: &[(&str, AnnotationValue)],
) -> ByteVector {
    let mut out = ByteVector::new();
    out.put_short(symbols.add_constant_utf8(descriptor));
    let count = symbols.short_value(values.len(), "annotation element values");
    out.put_short(count);
    for (name, value) in values {
        out.put_short(symbols.add_constant_utf8(name));
        encode_value(symbols, value, &mut out);
    }
    out
}

fn encode_value(symbols: &mut SymbolTable, value: &AnnotationValue, out: &mut ByteVector) {
    match value {
        AnnotationValue::String(text) => {
            let index = symbols.add_constant_utf8(text);
            out.put12(i32::from(b's'), index);
        }
        AnnotationValue::Int(number) => {
            let index = symbols.add_constant_integer(*number).index;
            out.put12(i32::from(b'I'), index);
        }
        AnnotationValue::Boolean(flag) => {
            let index = symbols.add_constant_integer(i32::from(*flag)).index;
            out.put12(i32::from(b'Z'), index);
        }
        AnnotationValue::Enum(descriptor, name) => {
            let type_index = symbols.add_constant_utf8(descriptor);
            out.put12(i32::from(b'e'), type_index);
            out.put_short(symbols.add_constant_utf8(name));
        }
        AnnotationValue::Class(descriptor) => {
            let index = symbols.add_constant_utf8(descriptor);
            out.put12(i32::from(b'c'), index);
        }
        AnnotationValue::Annotation(descriptor, values) => {
            out.put_byte(i32::from(b'@'));
            let refs: Vec<(&str, AnnotationValue)> = values
                .iter()
                .map(|(name, value)| (name.as_str(), value.clone()))
                .collect();
            let nested = encode_annotation(symbols, descriptor, &refs);
            out.put_bytes(&nested.data);
        }
        AnnotationValue::Array(items) => {
            out.put12(i32::from(b'['), 0);
            let count_at = out.len() - 2;
            for item in items {
                encode_value(symbols, item, out);
            }
            let count = symbols.short_value(items.len(), "annotation array elements");
            out.data[count_at] = (count >> 8) as u8;
            out.data[count_at + 1] = count as u8;
        }
    }
}

/// The attribute of a list of annotations: its name, then the count and the annotations.
pub fn put_annotations(
    symbols: &mut SymbolTable,
    attribute: &str,
    annotations: &[ByteVector],
    output: &mut ByteVector,
) {
    let name = symbols.add_constant_utf8(attribute);
    let length: usize = 2 + annotations.iter().map(ByteVector::len).sum::<usize>();
    output.put_short(name);
    let length = symbols.int_value(length, "annotation attribute");
    output.put_int(length);
    let count = symbols.short_value(annotations.len(), "annotations");
    output.put_short(count);
    for annotation in annotations {
        output.put_bytes(&annotation.data);
    }
}
