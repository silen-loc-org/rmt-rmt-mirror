//! Descriptor arithmetic.
//!
//! ASM: org/objectweb/asm/Type.java (`getArgumentsAndReturnSizes`, `getReturnTypeOffset`,
//! `getArgumentCount`, `getArgumentTypes`).

/// `(size of arguments + 1) << 2 | size of the return value`: the `+ 1` is the implicit `this`.
pub fn arguments_and_return_sizes(descriptor: &str) -> i32 {
    let bytes = descriptor.as_bytes();
    let mut arguments_size = 1;
    let mut offset = 1;
    while bytes[offset] != b')' {
        let current = bytes[offset];
        if current == b'J' || current == b'D' {
            offset += 1;
            arguments_size += 2;
        } else {
            while bytes[offset] == b'[' {
                offset += 1;
            }
            let kind = bytes[offset];
            offset += 1;
            if kind == b'L' {
                offset = skip_class_name(bytes, offset);
            }
            arguments_size += 1;
        }
    }
    let return_char = bytes[offset + 1];
    if return_char == b'V' {
        arguments_size << 2
    } else {
        let return_size = if return_char == b'J' || return_char == b'D' {
            2
        } else {
            1
        };
        (arguments_size << 2) | return_size
    }
}

fn skip_class_name(bytes: &[u8], from: usize) -> usize {
    let mut offset = from;
    while bytes[offset] != b';' {
        offset += 1;
    }
    offset + 1
}

/// The offset of the return type in a method descriptor.
pub fn return_type_offset(descriptor: &str) -> usize {
    let bytes = descriptor.as_bytes();
    let mut offset = 1;
    while bytes[offset] != b')' {
        while bytes[offset] == b'[' {
            offset += 1;
        }
        let kind = bytes[offset];
        offset += 1;
        if kind == b'L' {
            offset = skip_class_name(bytes, offset);
        }
    }
    offset + 1
}

/// The descriptors of the arguments of a method descriptor.
pub fn argument_types(descriptor: &str) -> Vec<&str> {
    let bytes = descriptor.as_bytes();
    let mut out = Vec::new();
    let mut offset = 1;
    while bytes[offset] != b')' {
        let start = offset;
        while bytes[offset] == b'[' {
            offset += 1;
        }
        let kind = bytes[offset];
        offset += 1;
        if kind == b'L' {
            offset = skip_class_name(bytes, offset);
        }
        out.push(&descriptor[start..offset]);
    }
    out
}

pub fn argument_count(descriptor: &str) -> usize {
    argument_types(descriptor).len()
}

/// The descriptor of an internal name (`java/lang/String` to `Ljava/lang/String;`), keeping
/// array descriptors as they are (`Type.getObjectType(...).getDescriptor()`).
pub fn object_descriptor(internal_name: &str) -> String {
    if internal_name.starts_with('[') {
        internal_name.to_owned()
    } else {
        format!("L{internal_name};")
    }
}
