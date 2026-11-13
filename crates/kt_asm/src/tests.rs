//! Round trip of kotlinc's class files through the writer: the class is parsed, then visited again
//! in the order kotlinc visits it, and the bytes are written out for comparison with `javap`.
//!
//! The reader covers the attributes of kotlinc's output; `StackMapTable` is not read, because the
//! writer computes it. Anything else panics.

use crate::annotation::AnnotationValue;
use crate::class::ClassWriter;
use crate::method::{LocalVariable, MethodWriter};
use crate::opcodes as op;
use crate::symbols::{Constant, Handle};

#[derive(Debug, Clone)]
enum Entry {
    None,
    Utf8(String),
    Integer(i32),
    Float(f32),
    Long(i64),
    Double(f64),
    Class(u16),
    Str(u16),
    /// A field, method or interface method reference: its tag, class and name-and-type.
    Member(u8, u16, u16),
    NameAndType(u16, u16),
    MethodType(u16),
    /// A method handle: its reference kind and reference.
    Handle(u8, u16),
    InvokeDynamic(u16, u16),
    Other,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn u1(&mut self) -> u8 {
        let value = self.bytes[self.at];
        self.at += 1;
        value
    }

    fn u2(&mut self) -> u16 {
        let value = u16::from_be_bytes([self.bytes[self.at], self.bytes[self.at + 1]]);
        self.at += 2;
        value
    }

    fn u4(&mut self) -> u32 {
        let value = u32::from_be_bytes(
            self.bytes[self.at..self.at + 4]
                .try_into()
                .expect("4 bytes"),
        );
        self.at += 4;
        value
    }

    fn take(&mut self, length: usize) -> &[u8] {
        let slice = &self.bytes[self.at..self.at + length];
        self.at += length;
        slice
    }
}

struct Pool(Vec<Entry>);

impl Pool {
    fn utf8(&self, index: u16) -> String {
        match &self.0[index as usize] {
            Entry::Utf8(text) => text.clone(),
            other => panic!("entry {index} is not utf8: {other:?}"),
        }
    }

    fn class_name(&self, index: u16) -> String {
        match &self.0[index as usize] {
            Entry::Class(name) => self.utf8(*name),
            other => panic!("entry {index} is not a class: {other:?}"),
        }
    }

    fn name_and_type(&self, index: u16) -> (String, String) {
        match &self.0[index as usize] {
            Entry::NameAndType(name, descriptor) => (self.utf8(*name), self.utf8(*descriptor)),
            other => panic!("entry {index} is not a name and type: {other:?}"),
        }
    }

    fn member(&self, index: u16) -> (String, String, String) {
        let (owner, name, descriptor, _) = self.member_with_tag(index);
        (owner, name, descriptor)
    }

    fn member_with_tag(&self, index: u16) -> (String, String, String, u8) {
        match &self.0[index as usize] {
            Entry::Member(tag, class, name_and_type) => {
                let (name, descriptor) = self.name_and_type(*name_and_type);
                (self.class_name(*class), name, descriptor, *tag)
            }
            other => panic!("entry {index} is not a member: {other:?}"),
        }
    }

    fn handle(&self, index: u16) -> Handle {
        match &self.0[index as usize] {
            Entry::Handle(kind, reference) => {
                let (owner, name, descriptor, tag) = self.member_with_tag(*reference);
                Handle {
                    tag: i32::from(*kind),
                    owner,
                    name,
                    descriptor,
                    is_interface: tag == 11,
                }
            }
            other => panic!("entry {index} is not a method handle: {other:?}"),
        }
    }

    fn constant(&self, index: u16) -> Constant {
        match &self.0[index as usize] {
            Entry::Integer(value) => Constant::Int(*value),
            Entry::Float(value) => Constant::Float(*value),
            Entry::Long(value) => Constant::Long(*value),
            Entry::Double(value) => Constant::Double(*value),
            Entry::Str(text) => Constant::String(self.utf8(*text)),
            Entry::Class(name) => Constant::Class(self.utf8(*name)),
            Entry::MethodType(descriptor) => Constant::MethodType(self.utf8(*descriptor)),
            Entry::Handle(..) => Constant::Handle(self.handle(index)),
            other => panic!("unsupported constant {other:?}"),
        }
    }
}

fn parse_pool(reader: &mut Reader<'_>) -> Pool {
    let count = reader.u2() as usize;
    let mut entries = vec![Entry::None];
    while entries.len() < count {
        let tag = reader.u1();
        let entry = match tag {
            1 => {
                let length = reader.u2() as usize;
                Entry::Utf8(decode_modified_utf8(reader.take(length)))
            }
            3 => Entry::Integer(reader.u4() as i32),
            4 => Entry::Float(f32::from_bits(reader.u4())),
            5 => {
                let high = u64::from(reader.u4());
                let low = u64::from(reader.u4());
                Entry::Long(((high << 32) | low) as i64)
            }
            6 => {
                let high = u64::from(reader.u4());
                let low = u64::from(reader.u4());
                Entry::Double(f64::from_bits((high << 32) | low))
            }
            7 => Entry::Class(reader.u2()),
            8 => Entry::Str(reader.u2()),
            9..=11 => {
                let class = reader.u2();
                let name_and_type = reader.u2();
                Entry::Member(tag, class, name_and_type)
            }
            12 => {
                let name = reader.u2();
                let descriptor = reader.u2();
                Entry::NameAndType(name, descriptor)
            }
            15 => {
                let kind = reader.u1();
                let reference = reader.u2();
                Entry::Handle(kind, reference)
            }
            16 => Entry::MethodType(reader.u2()),
            17 => {
                reader.u2();
                reader.u2();
                Entry::Other
            }
            18 => {
                let bootstrap = reader.u2();
                let name_and_type = reader.u2();
                Entry::InvokeDynamic(bootstrap, name_and_type)
            }
            19 | 20 => {
                reader.u2();
                Entry::Other
            }
            other => panic!("unknown constant tag {other}"),
        };
        let wide = matches!(entry, Entry::Long(_) | Entry::Double(_));
        entries.push(entry);
        if wide {
            entries.push(Entry::None);
        }
    }
    Pool(entries)
}

fn decode_modified_utf8(raw: &[u8]) -> String {
    let mut units = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let byte = raw[i];
        if byte & 0x80 == 0 {
            units.push(u16::from(byte));
            i += 1;
        } else if byte & 0xE0 == 0xC0 {
            units.push((u16::from(byte & 0x1F) << 6) | u16::from(raw[i + 1] & 0x3F));
            i += 2;
        } else {
            units.push(
                (u16::from(byte & 0x0F) << 12)
                    | (u16::from(raw[i + 1] & 0x3F) << 6)
                    | u16::from(raw[i + 2] & 0x3F),
            );
            i += 3;
        }
    }
    String::from_utf16(&units).expect("valid UTF-16")
}

/// A local variable entry: start, length, name, descriptor or signature, and slot.
type LocalEntry = (u16, u16, u16, u16, u16);

struct Code {
    code: Vec<u8>,
    handlers: Vec<(u16, u16, u16, u16)>,
    lines: Vec<(u16, u16)>,
    locals: Vec<LocalEntry>,
    local_types: Vec<LocalEntry>,
}

/// One annotation as read: its descriptor and its element values.
type RawAnnotation = (String, Vec<(String, AnnotationValue)>);

struct RawMethod {
    access: u16,
    name: String,
    descriptor: String,
    signature: Option<String>,
    exceptions: Vec<String>,
    deprecated: bool,
    code: Option<Code>,
    visible: Vec<RawAnnotation>,
    invisible: Vec<RawAnnotation>,
    visible_parameters: Vec<Vec<RawAnnotation>>,
    invisible_parameters: Vec<Vec<RawAnnotation>>,
}

struct RawField {
    access: u16,
    name: String,
    descriptor: String,
    signature: Option<String>,
    constant: Option<Constant>,
    deprecated: bool,
    visible: Vec<RawAnnotation>,
    invisible: Vec<RawAnnotation>,
}

/// An entry of `InnerClasses`: the inner class, its outer class, its simple name and its flags.
struct RawInnerClass {
    inner: Option<String>,
    outer: Option<String>,
    name: Option<String>,
    access: u16,
}

/// An entry of `BootstrapMethods`: the bootstrap method and its static arguments.
type Bootstrap = (Handle, Vec<Constant>);

fn read_code(pool: &Pool, bytes: &[u8]) -> Code {
    let mut reader = Reader { bytes, at: 0 };
    let _max_stack = reader.u2();
    let _max_locals = reader.u2();
    let length = reader.u4() as usize;
    let code = reader.take(length).to_vec();
    let handler_count = reader.u2();
    let handlers = (0..handler_count)
        .map(|_| (reader.u2(), reader.u2(), reader.u2(), reader.u2()))
        .collect();
    let mut lines = Vec::new();
    let mut locals = Vec::new();
    let mut local_types = Vec::new();
    let attributes = reader.u2();
    for _ in 0..attributes {
        let name = pool.utf8(reader.u2());
        let length = reader.u4() as usize;
        let mut inner = Reader {
            bytes: reader.take(length),
            at: 0,
        };
        match name.as_str() {
            "LineNumberTable" => {
                let count = inner.u2();
                for _ in 0..count {
                    lines.push((inner.u2(), inner.u2()));
                }
            }
            "LocalVariableTable" => {
                let count = inner.u2();
                for _ in 0..count {
                    locals.push((inner.u2(), inner.u2(), inner.u2(), inner.u2(), inner.u2()));
                }
            }
            "LocalVariableTypeTable" => {
                let count = inner.u2();
                for _ in 0..count {
                    local_types.push((inner.u2(), inner.u2(), inner.u2(), inner.u2(), inner.u2()));
                }
            }
            "StackMapTable" => {}
            other => panic!("unsupported Code attribute {other}"),
        }
    }
    Code {
        code,
        handlers,
        lines,
        locals,
        local_types,
    }
}

fn read_value(pool: &Pool, reader: &mut Reader<'_>) -> AnnotationValue {
    let tag = reader.u1();
    match tag {
        b's' => AnnotationValue::String(pool.utf8(reader.u2())),
        b'I' => match pool.0[reader.u2() as usize] {
            Entry::Integer(value) => AnnotationValue::Int(value),
            ref other => panic!("an int element is {other:?}"),
        },
        b'Z' => match pool.0[reader.u2() as usize] {
            Entry::Integer(value) => AnnotationValue::Boolean(value != 0),
            ref other => panic!("a boolean element is {other:?}"),
        },
        b'e' => {
            let descriptor = pool.utf8(reader.u2());
            let name = pool.utf8(reader.u2());
            AnnotationValue::Enum(descriptor, name)
        }
        b'c' => AnnotationValue::Class(pool.utf8(reader.u2())),
        b'[' => {
            let count = reader.u2();
            AnnotationValue::Array((0..count).map(|_| read_value(pool, reader)).collect())
        }
        b'@' => {
            let (descriptor, values) = read_annotation(pool, reader);
            AnnotationValue::Annotation(descriptor, values)
        }
        other => panic!("unsupported element tag {}", other as char),
    }
}

fn read_annotation(pool: &Pool, reader: &mut Reader<'_>) -> RawAnnotation {
    let descriptor = pool.utf8(reader.u2());
    let count = reader.u2();
    let values = (0..count)
        .map(|_| {
            let name = pool.utf8(reader.u2());
            (name, read_value(pool, reader))
        })
        .collect();
    (descriptor, values)
}

fn read_annotations(pool: &Pool, body: &[u8]) -> Vec<RawAnnotation> {
    let mut reader = Reader { bytes: body, at: 0 };
    let count = reader.u2();
    (0..count)
        .map(|_| read_annotation(pool, &mut reader))
        .collect()
}

fn read_parameter_annotations(pool: &Pool, body: &[u8]) -> Vec<Vec<RawAnnotation>> {
    let mut reader = Reader { bytes: body, at: 0 };
    let parameters = reader.u1();
    (0..parameters)
        .map(|_| {
            let count = reader.u2();
            (0..count)
                .map(|_| read_annotation(pool, &mut reader))
                .collect()
        })
        .collect()
}

/// The labels a `tableswitch` (`0xaa`) or `lookupswitch` (`0xab`) jumps to: the default first.
fn switch_targets(code: &[u8], pc: usize) -> Vec<usize> {
    let mut at = (pc + 4) & !3;
    let read = |at: usize| i32::from_be_bytes(code[at..at + 4].try_into().expect("4 bytes"));
    let mut out = vec![(pc as i64 + i64::from(read(at))) as usize];
    if code[pc] == 0xaa {
        let low = read(at + 4);
        let high = read(at + 8);
        at += 12;
        for _ in low..=high {
            out.push((pc as i64 + i64::from(read(at))) as usize);
            at += 4;
        }
    } else {
        let count = read(at + 4);
        at += 8;
        for _ in 0..count {
            out.push((pc as i64 + i64::from(read(at + 4))) as usize);
            at += 8;
        }
    }
    out
}

fn instruction_length(code: &[u8], pc: usize) -> usize {
    match code[pc] {
        0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => 2,
        0x11
        | 0x13
        | 0x14
        | 0x84
        | 0x99..=0xa8
        | 0xb2..=0xb8
        | 0xbb
        | 0xbd
        | 0xc0
        | 0xc1
        | 0xc6
        | 0xc7 => 3,
        0xb9 | 0xba | 0xc8 | 0xc9 => 5,
        0xc5 => 4,
        0xc4 => {
            if code[pc + 1] == 0x84 {
                6
            } else {
                4
            }
        }
        0xaa => {
            let at = (pc + 4) & !3;
            let read =
                |at: usize| i32::from_be_bytes(code[at..at + 4].try_into().expect("4 bytes"));
            let low = read(at + 4);
            let high = read(at + 8);
            at + 12 + 4 * ((high - low + 1) as usize) - pc
        }
        0xab => {
            let at = (pc + 4) & !3;
            let read =
                |at: usize| i32::from_be_bytes(code[at..at + 4].try_into().expect("4 bytes"));
            let count = read(at + 4) as usize;
            at + 8 + 8 * count - pc
        }
        _ => 1,
    }
}

fn read_bootstraps(pool: &Pool, body: &[u8]) -> Vec<Bootstrap> {
    let mut reader = Reader { bytes: body, at: 0 };
    let count = reader.u2();
    (0..count)
        .map(|_| {
            let handle = pool.handle(reader.u2());
            let arguments = reader.u2();
            let constants = (0..arguments).map(|_| pool.constant(reader.u2())).collect();
            (handle, constants)
        })
        .collect()
}

fn read_inner_classes(pool: &Pool, body: &[u8]) -> Vec<RawInnerClass> {
    let mut reader = Reader { bytes: body, at: 0 };
    let count = reader.u2();
    (0..count)
        .map(|_| {
            let inner = reader.u2();
            let outer = reader.u2();
            let name = reader.u2();
            let access = reader.u2();
            RawInnerClass {
                inner: (inner != 0).then(|| pool.class_name(inner)),
                outer: (outer != 0).then(|| pool.class_name(outer)),
                name: (name != 0).then(|| pool.utf8(name)),
                access,
            }
        })
        .collect()
}

/// Rewrites one class file through the writer and returns the new bytes.
pub fn round_trip(bytes: &[u8]) -> Vec<u8> {
    let mut reader = Reader { bytes, at: 0 };
    assert_eq!(reader.u4(), 0xCAFE_BABE);
    let _minor = reader.u2();
    let major = reader.u2();
    let pool = parse_pool(&mut reader);
    let access = reader.u2();
    let this = pool.class_name(reader.u2());
    let super_index = reader.u2();
    let super_name = (super_index != 0).then(|| pool.class_name(super_index));
    let interface_count = reader.u2();
    let interfaces: Vec<String> = (0..interface_count)
        .map(|_| pool.class_name(reader.u2()))
        .collect();

    let field_count = reader.u2();
    let fields: Vec<RawField> = (0..field_count)
        .map(|_| {
            let field_access = reader.u2();
            let name = pool.utf8(reader.u2());
            let descriptor = pool.utf8(reader.u2());
            let mut field = RawField {
                access: field_access,
                name,
                descriptor,
                signature: None,
                constant: None,
                deprecated: false,
                visible: Vec::new(),
                invisible: Vec::new(),
            };
            let attributes = reader.u2();
            for _ in 0..attributes {
                let attribute = pool.utf8(reader.u2());
                let length = reader.u4() as usize;
                let body = reader.take(length);
                match attribute.as_str() {
                    "ConstantValue" => {
                        field.constant = Some(pool.constant(u16::from_be_bytes([body[0], body[1]])))
                    }
                    "Signature" => {
                        field.signature = Some(pool.utf8(u16::from_be_bytes([body[0], body[1]])))
                    }
                    "Deprecated" => field.deprecated = true,
                    "RuntimeVisibleAnnotations" => field.visible = read_annotations(&pool, body),
                    "RuntimeInvisibleAnnotations" => {
                        field.invisible = read_annotations(&pool, body)
                    }
                    other => panic!("field attribute {other} is not supported yet"),
                }
            }
            field
        })
        .collect();

    let method_count = reader.u2();
    let methods: Vec<RawMethod> = (0..method_count)
        .map(|_| {
            let method_access = reader.u2();
            let name = pool.utf8(reader.u2());
            let descriptor = pool.utf8(reader.u2());
            let mut method = RawMethod {
                access: method_access,
                name,
                descriptor,
                signature: None,
                exceptions: Vec::new(),
                deprecated: false,
                code: None,
                visible: Vec::new(),
                invisible: Vec::new(),
                visible_parameters: Vec::new(),
                invisible_parameters: Vec::new(),
            };
            let attributes = reader.u2();
            for _ in 0..attributes {
                let attribute = pool.utf8(reader.u2());
                let length = reader.u4() as usize;
                let body = reader.take(length);
                match attribute.as_str() {
                    "Code" => method.code = Some(read_code(&pool, body)),
                    "Exceptions" => {
                        let mut inner = Reader { bytes: body, at: 0 };
                        let count = inner.u2();
                        method.exceptions =
                            (0..count).map(|_| pool.class_name(inner.u2())).collect();
                    }
                    "Signature" => {
                        method.signature = Some(pool.utf8(u16::from_be_bytes([body[0], body[1]])))
                    }
                    "Deprecated" => method.deprecated = true,
                    "RuntimeVisibleAnnotations" => method.visible = read_annotations(&pool, body),
                    "RuntimeInvisibleAnnotations" => {
                        method.invisible = read_annotations(&pool, body)
                    }
                    "RuntimeVisibleParameterAnnotations" => {
                        method.visible_parameters = read_parameter_annotations(&pool, body)
                    }
                    "RuntimeInvisibleParameterAnnotations" => {
                        method.invisible_parameters = read_parameter_annotations(&pool, body)
                    }
                    other => panic!("method attribute {other} is not supported yet"),
                }
            }
            method
        })
        .collect();

    let mut source_file = None;
    let mut source_debug = None;
    let mut class_deprecated = false;
    let mut enclosing = None;
    let mut class_signature = None;
    let mut inner_classes = Vec::new();
    let mut bootstraps = Vec::new();
    let mut visible = Vec::new();
    let mut invisible = Vec::new();
    let class_attributes = reader.u2();
    for _ in 0..class_attributes {
        let attribute = pool.utf8(reader.u2());
        let length = reader.u4() as usize;
        let body = reader.take(length);
        match attribute.as_str() {
            "SourceFile" => source_file = Some(pool.utf8(u16::from_be_bytes([body[0], body[1]]))),
            "Deprecated" => class_deprecated = true,
            "EnclosingMethod" => {
                let owner = pool.class_name(u16::from_be_bytes([body[0], body[1]]));
                let method = u16::from_be_bytes([body[2], body[3]]);
                let method = (method != 0).then(|| pool.name_and_type(method));
                enclosing = Some((owner, method));
            }
            "SourceDebugExtension" => source_debug = Some(decode_modified_utf8(body)),
            "Signature" => {
                class_signature = Some(pool.utf8(u16::from_be_bytes([body[0], body[1]])))
            }
            "InnerClasses" => inner_classes = read_inner_classes(&pool, body),
            "BootstrapMethods" => bootstraps = read_bootstraps(&pool, body),
            "RuntimeVisibleAnnotations" => visible = read_annotations(&pool, body),
            "RuntimeInvisibleAnnotations" => invisible = read_annotations(&pool, body),
            other => panic!("class attribute {other} is not supported yet"),
        }
    }

    let mut writer = ClassWriter::new();
    let interface_refs: Vec<&str> = interfaces.iter().map(String::as_str).collect();
    let mut class_access = i32::from(access);
    if class_deprecated {
        class_access |= op::ACC_DEPRECATED;
    }
    writer.visit(
        i32::from(major),
        class_access,
        &this,
        class_signature.as_deref(),
        super_name.as_deref(),
        &interface_refs,
    );
    for raw in &methods {
        let mut access = i32::from(raw.access);
        if raw.deprecated {
            access |= op::ACC_DEPRECATED;
        }
        let exceptions: Vec<&str> = raw.exceptions.iter().map(String::as_str).collect();
        let mut method = MethodWriter::new(
            &mut writer.symbols,
            access,
            &raw.name,
            &raw.descriptor,
            raw.signature.as_deref(),
            &exceptions,
        );
        for (descriptor, values) in &raw.visible {
            method.add_annotation(&mut writer.symbols, descriptor, true, &borrow(values));
        }
        for (descriptor, values) in &raw.invisible {
            method.add_annotation(&mut writer.symbols, descriptor, false, &borrow(values));
        }
        for (parameter, annotations) in raw.visible_parameters.iter().enumerate() {
            for (descriptor, values) in annotations {
                method.add_parameter_annotation(
                    &mut writer.symbols,
                    parameter,
                    descriptor,
                    true,
                    &borrow(values),
                );
            }
        }
        for (parameter, annotations) in raw.invisible_parameters.iter().enumerate() {
            for (descriptor, values) in annotations {
                method.add_parameter_annotation(
                    &mut writer.symbols,
                    parameter,
                    descriptor,
                    false,
                    &borrow(values),
                );
            }
        }
        if let Some(code) = &raw.code {
            emit_code(&mut writer, &mut method, &pool, code, &bootstraps);
        }
        writer.add_method(method);
    }
    for field in &fields {
        let mut access = i32::from(field.access);
        if field.deprecated {
            access |= op::ACC_DEPRECATED;
        }
        let index = writer.add_field(
            access,
            &field.name,
            &field.descriptor,
            field.signature.as_deref(),
            field.constant.as_ref(),
        );
        for (descriptor, values) in &field.visible {
            writer.add_field_annotation(index, descriptor, true, &borrow(values));
        }
        for (descriptor, values) in &field.invisible {
            writer.add_field_annotation(index, descriptor, false, &borrow(values));
        }
    }
    let is_smap = |descriptor: &str| descriptor == "Lkotlin/jvm/internal/SourceDebugExtension;";
    let is_metadata = |descriptor: &str| descriptor == "Lkotlin/Metadata;";
    for (descriptor, values) in visible
        .iter()
        .filter(|(d, _)| !is_metadata(d) && !is_smap(d))
    {
        writer.add_annotation(descriptor, true, &borrow(values));
    }
    for (descriptor, values) in invisible
        .iter()
        .filter(|(d, _)| !is_metadata(d) && !is_smap(d))
    {
        writer.add_annotation(descriptor, false, &borrow(values));
    }
    for (descriptor, values) in visible.iter().filter(|(d, _)| is_metadata(d)) {
        writer.add_annotation(descriptor, true, &borrow(values));
    }
    if let Some((owner, method)) = &enclosing {
        let method = method
            .as_ref()
            .map(|(name, descriptor)| (name.as_str(), descriptor.as_str()));
        writer.visit_outer_class(owner, method);
    }
    for inner in &inner_classes {
        if let Some(name) = &inner.inner {
            writer.visit_inner_class(
                name,
                inner.outer.as_deref(),
                inner.name.as_deref(),
                i32::from(inner.access),
            );
        }
    }
    if let Some(file) = &source_file {
        writer.visit_source(file);
    }
    for (descriptor, values) in invisible.iter().filter(|(d, _)| is_smap(d)) {
        writer.add_annotation(descriptor, false, &borrow(values));
    }
    if let Some(debug) = &source_debug {
        writer.visit_source_debug(debug);
    }
    writer.to_bytes()
}

fn borrow(values: &[(String, AnnotationValue)]) -> Vec<(&str, AnnotationValue)> {
    values
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect()
}

fn emit_code(
    writer: &mut ClassWriter,
    method: &mut MethodWriter,
    pool: &Pool,
    code: &Code,
    bootstraps: &[Bootstrap],
) {
    let bytes = &code.code;
    let mut targets = Vec::new();
    let mut pc = 0;
    while pc < bytes.len() {
        let opcode = bytes[pc];
        match opcode {
            0x99..=0xa7 | 0xc6 | 0xc7 => {
                let offset = i16::from_be_bytes([bytes[pc + 1], bytes[pc + 2]]);
                targets.push((pc as i64 + i64::from(offset)) as usize);
            }
            0xaa | 0xab => targets.extend(switch_targets(bytes, pc)),
            _ => {}
        }
        pc += instruction_length(bytes, pc);
    }
    for (start, end, handler, _) in &code.handlers {
        targets.extend([*start as usize, *end as usize, *handler as usize]);
    }
    for (pc, _) in &code.lines {
        targets.push(*pc as usize);
    }
    for (start, length, ..) in &code.locals {
        targets.push(*start as usize);
        targets.push((start + length) as usize);
    }
    targets.push(bytes.len());
    targets.sort_unstable();
    targets.dedup();
    let labels: std::collections::BTreeMap<usize, usize> = targets
        .iter()
        .map(|&offset| (offset, method.new_label()))
        .collect();
    for (start, end, handler, catch) in &code.handlers {
        let catch_name = (*catch != 0).then(|| pool.class_name(*catch));
        method.visit_try_catch_block(
            &mut writer.symbols,
            labels[&(*start as usize)],
            labels[&(*end as usize)],
            labels[&(*handler as usize)],
            catch_name.as_deref(),
        );
    }
    let mut pc = 0;
    while pc < bytes.len() {
        if let Some(&label) = labels.get(&pc) {
            method.visit_label(label);
        }
        let opcode = i32::from(bytes[pc]);
        let symbols = &mut writer.symbols;
        match opcode {
            0x10 => method.visit_int_insn(symbols, op::BIPUSH, i32::from(bytes[pc + 1] as i8)),
            0x11 => {
                let value = i16::from_be_bytes([bytes[pc + 1], bytes[pc + 2]]);
                method.visit_int_insn(symbols, op::SIPUSH, i32::from(value));
            }
            0x12 => method.visit_ldc_insn(symbols, &pool.constant(u16::from(bytes[pc + 1]))),
            0x13 | 0x14 => {
                let index = u16::from_be_bytes([bytes[pc + 1], bytes[pc + 2]]);
                method.visit_ldc_insn(symbols, &pool.constant(index));
            }
            0x15..=0x19 => method.visit_var_insn(symbols, opcode, i32::from(bytes[pc + 1])),
            0x1a..=0x2d => {
                let k = opcode - 0x1a;
                method.visit_var_insn(symbols, op::ILOAD + k / 4, k % 4);
            }
            0x36..=0x3a => method.visit_var_insn(symbols, opcode, i32::from(bytes[pc + 1])),
            0x3b..=0x4e => {
                let k = opcode - 0x3b;
                method.visit_var_insn(symbols, op::ISTORE + k / 4, k % 4);
            }
            0x84 => method.visit_iinc_insn(
                symbols,
                i32::from(bytes[pc + 1]),
                i32::from(bytes[pc + 2] as i8),
            ),
            0x99..=0xa7 | 0xc6 | 0xc7 => {
                let offset = i16::from_be_bytes([bytes[pc + 1], bytes[pc + 2]]);
                let target = (pc as i64 + i64::from(offset)) as usize;
                method.visit_jump_insn(symbols, opcode, labels[&target]);
            }
            0xaa | 0xab => {
                let targets = switch_targets(bytes, pc);
                let at = (pc + 4) & !3;
                let read =
                    |at: usize| i32::from_be_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
                let default = labels[&targets[0]];
                let branch: Vec<usize> = targets[1..].iter().map(|t| labels[t]).collect();
                if opcode == 0xaa {
                    method.visit_table_switch_insn(
                        symbols,
                        read(at + 4),
                        read(at + 8),
                        default,
                        &branch,
                    );
                } else {
                    let count = read(at + 4) as usize;
                    let keys: Vec<i32> = (0..count).map(|k| read(at + 8 + 8 * k)).collect();
                    method.visit_lookup_switch_insn(symbols, default, &keys, &branch);
                }
            }
            0xb2..=0xb5 => {
                let index = u16::from_be_bytes([bytes[pc + 1], bytes[pc + 2]]);
                let (owner, name, descriptor) = pool.member(index);
                method.visit_field_insn(symbols, opcode, &owner, &name, &descriptor);
            }
            0xb6..=0xb9 => {
                let index = u16::from_be_bytes([bytes[pc + 1], bytes[pc + 2]]);
                let (owner, name, descriptor, tag) = pool.member_with_tag(index);
                method.visit_method_insn(symbols, opcode, &owner, &name, &descriptor, tag == 11);
            }
            0xba => {
                let index = u16::from_be_bytes([bytes[pc + 1], bytes[pc + 2]]);
                let (bootstrap, name_and_type) = match pool.0[index as usize] {
                    Entry::InvokeDynamic(bootstrap, name_and_type) => (bootstrap, name_and_type),
                    ref other => panic!("invokedynamic of {other:?}"),
                };
                let (name, descriptor) = pool.name_and_type(name_and_type);
                let (handle, arguments) = &bootstraps[bootstrap as usize];
                method.visit_invoke_dynamic_insn(symbols, &name, &descriptor, handle, arguments);
            }
            0xbb | 0xbd | 0xc0 | 0xc1 => {
                let index = u16::from_be_bytes([bytes[pc + 1], bytes[pc + 2]]);
                let class = pool.class_name(index);
                method.visit_type_insn(symbols, opcode, &class);
            }
            0xbc => method.visit_int_insn(symbols, op::NEWARRAY, i32::from(bytes[pc + 1])),
            0xc5 => {
                let index = u16::from_be_bytes([bytes[pc + 1], bytes[pc + 2]]);
                let class = pool.class_name(index);
                method.visit_multi_anewarray_insn(symbols, &class, i32::from(bytes[pc + 3]));
            }
            0xc4 => {
                let wide_op = i32::from(bytes[pc + 1]);
                let var = u16::from_be_bytes([bytes[pc + 2], bytes[pc + 3]]);
                if wide_op == 0x84 {
                    let increment = i16::from_be_bytes([bytes[pc + 4], bytes[pc + 5]]);
                    method.visit_iinc_insn(symbols, i32::from(var), i32::from(increment));
                } else {
                    method.visit_var_insn(symbols, wide_op, i32::from(var));
                }
            }
            _ => {
                assert!(
                    matches!(opcode, 0x00..=0x0f | 0x1a..=0x35 | 0x4f..=0x98 | 0xac..=0xb1 | 0xbe | 0xbf | 0xc2 | 0xc3),
                    "unsupported opcode {opcode:#x}"
                );
                method.visit_insn(symbols, opcode);
            }
        }
        pc += instruction_length(bytes, pc);
    }
    if let Some(&label) = labels.get(&bytes.len()) {
        method.visit_label(label);
    }
    for (pc, line) in &code.lines {
        method.visit_line_number(u32::from(*line), labels[&(*pc as usize)]);
    }
    for (start, length, name, descriptor, index) in &code.locals {
        let signature = code
            .local_types
            .iter()
            .find(|(s, l, n, _, i)| (s, l, n, i) == (start, length, name, index))
            .map(|(.., signature, _)| pool.utf8(*signature));
        let (name, descriptor) = (pool.utf8(*name), pool.utf8(*descriptor));
        method.visit_local_variable(
            &mut writer.symbols,
            &LocalVariable {
                name: &name,
                descriptor: &descriptor,
                signature: signature.as_deref(),
                start: labels[&(*start as usize)],
                end: labels[&((start + length) as usize)],
                index: i32::from(*index),
            },
        );
    }
    method.visit_maxs(&mut writer.symbols);
}

#[test]
fn round_trips_a_fixture_class() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/va15f8/expected/MainKt.class");
    let Ok(bytes) = std::fs::read(&path) else {
        eprintln!("skipped: {} is missing", path.display());
        return;
    };
    assert_eq!(round_trip(&bytes), bytes);
}

/// Every class of the http4k-core oracle that is not an inlined function's class must come out of
/// the writer byte for byte. The `$inlined$` classes are left to the inliner (step 15g4e): their
/// constant pools start with constants of the inlined call, which kotlinc's inliner adds.
#[test]
fn oracle_classes_round_trip_except_inlined_ones() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/project/http4k-core/kotlinc");
    if !root.is_dir() {
        eprintln!("skipped: {} is missing", root.display());
        return;
    }
    let mut files = Vec::new();
    collect_classes(&root, &mut files);
    files.sort();
    let mut mismatches = Vec::new();
    let mut inlined = 0;
    for file in &files {
        let name = file
            .strip_prefix(&root)
            .expect("under the root")
            .display()
            .to_string();
        if name.contains("$inlined$") {
            inlined += 1;
            continue;
        }
        let bytes = std::fs::read(file).expect("reads the class");
        if round_trip(&bytes) != bytes {
            mismatches.push(name);
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} of {} classes differ: {mismatches:?}",
        mismatches.len(),
        files.len() - inlined
    );
}

fn collect_classes(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("reads the directory") {
        let path = entry.expect("reads the entry").path();
        if path.is_dir() {
            collect_classes(&path, out);
        } else if path.extension().is_some_and(|e| e == "class") {
            out.push(path);
        }
    }
}
