//! Reads a class file into the tree model (`ClassNode`). Every attribute kotlinc writes for `core`
//! is read; `StackMapTable` is not, because the writer computes frames.
//!
//! The reader is the inverse of `ClassNode::to_bytes` for the code shape the tree holds: labels are
//! created at the offsets that jumps, handlers, line numbers and local variables refer to, in
//! offset order.

use std::collections::BTreeMap;

use crate::annotation::AnnotationValue;
use crate::opcodes as op;
use crate::symbols::{Constant, Handle};
use crate::tree::{
    AnnotationNode, ClassNode, CodeNode, FieldNode, InnerClassNode, Insn, LocalVariableNode,
    MethodNode, TryCatchNode,
};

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

    fn member(&self, index: u16) -> (String, String, String, u8) {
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
                let (owner, name, descriptor, tag) = self.member(*reference);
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

/// A local variable table entry as read: start, length, name, descriptor, slot.
type LocalEntry = (u16, u16, u16, u16, u16);

/// The `Code` attribute as read, before its instructions are decoded: the bootstrap methods come
/// after the methods in the class file, so the instructions wait until the whole class is read.
struct RawCode {
    code: Vec<u8>,
    handlers: Vec<(u16, u16, u16, u16)>,
    lines: Vec<(u16, u16)>,
    locals: Vec<LocalEntry>,
    local_types: Vec<LocalEntry>,
}

fn read_raw_code(pool: &Pool, body: &[u8]) -> RawCode {
    let mut reader = Reader { bytes: body, at: 0 };
    let _max_stack = reader.u2();
    let _max_locals = reader.u2();
    let length = reader.u4() as usize;
    let code = reader.take(length).to_vec();
    let handler_count = reader.u2();
    let handlers = (0..handler_count)
        .map(|_| (reader.u2(), reader.u2(), reader.u2(), reader.u2()))
        .collect();
    let mut raw = RawCode {
        code,
        handlers,
        lines: Vec::new(),
        locals: Vec::new(),
        local_types: Vec::new(),
    };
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
                raw.lines = (0..count).map(|_| (inner.u2(), inner.u2())).collect();
            }
            "LocalVariableTable" => {
                let count = inner.u2();
                raw.locals = (0..count)
                    .map(|_| (inner.u2(), inner.u2(), inner.u2(), inner.u2(), inner.u2()))
                    .collect();
            }
            "LocalVariableTypeTable" => {
                let count = inner.u2();
                raw.local_types = (0..count)
                    .map(|_| (inner.u2(), inner.u2(), inner.u2(), inner.u2(), inner.u2()))
                    .collect();
            }
            "StackMapTable" => {}
            other => panic!("unsupported Code attribute {other}"),
        }
    }
    raw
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
            let annotation = read_annotation(pool, reader);
            AnnotationValue::Annotation(annotation.descriptor, annotation.values)
        }
        other => panic!("unsupported element tag {}", other as char),
    }
}

fn read_annotation(pool: &Pool, reader: &mut Reader<'_>) -> AnnotationNode {
    let descriptor = pool.utf8(reader.u2());
    let count = reader.u2();
    let values = (0..count)
        .map(|_| {
            let name = pool.utf8(reader.u2());
            (name, read_value(pool, reader))
        })
        .collect();
    AnnotationNode { descriptor, values }
}

fn read_annotations(pool: &Pool, body: &[u8]) -> Vec<AnnotationNode> {
    let mut reader = Reader { bytes: body, at: 0 };
    let count = reader.u2();
    (0..count)
        .map(|_| read_annotation(pool, &mut reader))
        .collect()
}

fn read_parameter_annotations(pool: &Pool, body: &[u8]) -> Vec<Vec<AnnotationNode>> {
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

fn read_bootstraps(pool: &Pool, body: &[u8]) -> Vec<(Handle, Vec<Constant>)> {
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

fn read_inner_classes(pool: &Pool, body: &[u8]) -> Vec<InnerClassNode> {
    let mut reader = Reader { bytes: body, at: 0 };
    let count = reader.u2();
    (0..count)
        .map(|_| {
            let inner = reader.u2();
            let outer = reader.u2();
            let name = reader.u2();
            let access = reader.u2();
            InnerClassNode {
                name: pool.class_name(inner),
                outer: (outer != 0).then(|| pool.class_name(outer)),
                inner: (name != 0).then(|| pool.utf8(name)),
                access: i32::from(access),
            }
        })
        .collect()
}

/// The length of the instruction at `pc`, with its padding for the switches.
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

/// The targets of a switch at `pc`: the default first, then the cases in table order.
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

fn jump_targets(code: &[u8]) -> Vec<usize> {
    let mut targets = Vec::new();
    let mut pc = 0;
    while pc < code.len() {
        match code[pc] {
            0x99..=0xa7 | 0xc6 | 0xc7 => {
                let offset = i16::from_be_bytes([code[pc + 1], code[pc + 2]]);
                targets.push((pc as i64 + i64::from(offset)) as usize);
            }
            0xaa | 0xab => targets.extend(switch_targets(code, pc)),
            _ => {}
        }
        pc += instruction_length(code, pc);
    }
    targets
}

/// Decodes the instruction at `pc` into the tree; `labels` maps offsets to label ids.
fn decode_insn(
    pool: &Pool,
    bootstraps: &[(Handle, Vec<Constant>)],
    labels: &BTreeMap<usize, usize>,
    code: &[u8],
    pc: usize,
) -> Insn {
    let opcode = i32::from(code[pc]);
    let u2 = |at: usize| u16::from_be_bytes([code[at], code[at + 1]]);
    let label = |offset: i64| labels[&((pc as i64 + offset) as usize)];
    match opcode {
        0x10 => Insn::IntOp(op::BIPUSH, i32::from(code[pc + 1] as i8)),
        0x11 => Insn::IntOp(
            op::SIPUSH,
            i32::from(i16::from_be_bytes([code[pc + 1], code[pc + 2]])),
        ),
        0x12 => Insn::Ldc(pool.constant(u16::from(code[pc + 1]))),
        0x13 | 0x14 => Insn::Ldc(pool.constant(u2(pc + 1))),
        0x15..=0x19 => Insn::Var(opcode, i32::from(code[pc + 1])),
        0x1a..=0x2d => {
            let k = opcode - 0x1a;
            Insn::Var(op::ILOAD + k / 4, k % 4)
        }
        0x36..=0x3a => Insn::Var(opcode, i32::from(code[pc + 1])),
        0x3b..=0x4e => {
            let k = opcode - 0x3b;
            Insn::Var(op::ISTORE + k / 4, k % 4)
        }
        0x84 => Insn::Iinc(i32::from(code[pc + 1]), i32::from(code[pc + 2] as i8)),
        0x99..=0xa7 | 0xc6 | 0xc7 => {
            let offset = i16::from_be_bytes([code[pc + 1], code[pc + 2]]);
            Insn::Jump(opcode, label(i64::from(offset)))
        }
        0xaa | 0xab => {
            let targets = switch_targets(code, pc);
            let at = (pc + 4) & !3;
            let read =
                |at: usize| i32::from_be_bytes(code[at..at + 4].try_into().expect("4 bytes"));
            let default = labels[&targets[0]];
            let branches: Vec<usize> = targets[1..].iter().map(|t| labels[t]).collect();
            if opcode == 0xaa {
                Insn::TableSwitch {
                    min: read(at + 4),
                    max: read(at + 8),
                    default,
                    labels: branches,
                }
            } else {
                let count = read(at + 4) as usize;
                let keys = (0..count).map(|k| read(at + 8 + 8 * k)).collect();
                Insn::LookupSwitch {
                    default,
                    keys,
                    labels: branches,
                }
            }
        }
        0xb2..=0xb5 => {
            let (owner, name, descriptor, _) = pool.member(u2(pc + 1));
            Insn::Field(opcode, owner, name, descriptor)
        }
        0xb6..=0xb9 => {
            let (owner, name, descriptor, tag) = pool.member(u2(pc + 1));
            Insn::Method(opcode, owner, name, descriptor, tag == 11)
        }
        0xba => {
            let (bootstrap, name_and_type) = match pool.0[u2(pc + 1) as usize] {
                Entry::InvokeDynamic(bootstrap, name_and_type) => (bootstrap, name_and_type),
                ref other => panic!("invokedynamic of {other:?}"),
            };
            let (name, descriptor) = pool.name_and_type(name_and_type);
            let (handle, arguments) = bootstraps[bootstrap as usize].clone();
            Insn::InvokeDynamic(name, descriptor, handle, arguments)
        }
        0xbb | 0xbd | 0xc0 | 0xc1 => Insn::Type(opcode, pool.class_name(u2(pc + 1))),
        0xbc => Insn::IntOp(op::NEWARRAY, i32::from(code[pc + 1])),
        0xc5 => Insn::MultiANewArray(pool.class_name(u2(pc + 1)), i32::from(code[pc + 3])),
        0xc4 => {
            let wide_op = i32::from(code[pc + 1]);
            let var = u2(pc + 2);
            if wide_op == 0x84 {
                Insn::Iinc(
                    i32::from(var),
                    i32::from(i16::from_be_bytes([code[pc + 4], code[pc + 5]])),
                )
            } else {
                Insn::Var(wide_op, i32::from(var))
            }
        }
        _ => {
            assert!(
                matches!(opcode, 0x00..=0x0f | 0x1a..=0x35 | 0x4f..=0x98 | 0xac..=0xb1 | 0xbe | 0xbf | 0xc2 | 0xc3),
                "unsupported opcode {opcode:#x}"
            );
            Insn::Op(opcode)
        }
    }
}

fn read_code(pool: &Pool, bootstraps: &[(Handle, Vec<Constant>)], raw: &RawCode) -> CodeNode {
    let code = &raw.code;
    let mut targets = jump_targets(code);
    for (start, end, handler, _) in &raw.handlers {
        targets.extend([*start as usize, *end as usize, *handler as usize]);
    }
    for (pc, _) in &raw.lines {
        targets.push(*pc as usize);
    }
    for (start, length, ..) in &raw.locals {
        targets.push(*start as usize);
        targets.push((start + length) as usize);
    }
    targets.push(code.len());
    targets.sort_unstable();
    targets.dedup();
    let labels: BTreeMap<usize, usize> = targets
        .iter()
        .enumerate()
        .map(|(id, &offset)| (offset, id))
        .collect();

    let mut insns = Vec::new();
    let mut pc = 0;
    while pc < code.len() {
        if let Some(&label) = labels.get(&pc) {
            insns.push(Insn::Label(label));
        }
        insns.push(decode_insn(pool, bootstraps, &labels, code, pc));
        pc += instruction_length(code, pc);
    }
    if let Some(&label) = labels.get(&code.len()) {
        insns.push(Insn::Label(label));
    }

    let handlers = raw
        .handlers
        .iter()
        .map(|(start, end, handler, catch)| TryCatchNode {
            start: labels[&(*start as usize)],
            end: labels[&(*end as usize)],
            handler: labels[&(*handler as usize)],
            catch_type: (*catch != 0).then(|| pool.class_name(*catch)),
        })
        .collect();
    let lines = raw
        .lines
        .iter()
        .map(|(pc, line)| (labels[&(*pc as usize)], u32::from(*line)))
        .collect();
    let locals = raw
        .locals
        .iter()
        .map(|(start, length, name, descriptor, index)| {
            let signature = raw
                .local_types
                .iter()
                .find(|(s, l, n, _, i)| (s, l, n, i) == (start, length, name, index))
                .map(|(.., signature, _)| pool.utf8(*signature));
            LocalVariableNode {
                name: pool.utf8(*name),
                descriptor: pool.utf8(*descriptor),
                signature,
                start: labels[&(*start as usize)],
                end: labels[&((start + length) as usize)],
                index: i32::from(*index),
            }
        })
        .collect();
    CodeNode {
        inline_refs: Vec::new(),
        label_count: labels.len(),
        insns,
        handlers,
        lines,
        locals,
    }
}

struct RawMethod {
    node: MethodNode,
    code: Option<RawCode>,
}

/// Reads a class file into the tree model.
pub fn read_class(bytes: &[u8]) -> ClassNode {
    let mut reader = Reader { bytes, at: 0 };
    assert_eq!(reader.u4(), 0xCAFE_BABE);
    let _minor = reader.u2();
    let major = reader.u2();
    let pool = parse_pool(&mut reader);
    let access = i32::from(reader.u2());
    let name = pool.class_name(reader.u2());
    let super_index = reader.u2();
    let super_name = (super_index != 0).then(|| pool.class_name(super_index));
    let interface_count = reader.u2();
    let interfaces = (0..interface_count)
        .map(|_| pool.class_name(reader.u2()))
        .collect();

    let field_count = reader.u2();
    let fields: Vec<FieldNode> = (0..field_count)
        .map(|_| {
            let mut field = FieldNode {
                access: i32::from(reader.u2()),
                name: pool.utf8(reader.u2()),
                descriptor: pool.utf8(reader.u2()),
                signature: None,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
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
                    "Deprecated" => field.access |= op::ACC_DEPRECATED,
                    "RuntimeVisibleAnnotations" => {
                        field.visible_annotations = read_annotations(&pool, body)
                    }
                    "RuntimeInvisibleAnnotations" => {
                        field.invisible_annotations = read_annotations(&pool, body)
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
            let mut method = RawMethod {
                node: MethodNode {
                    access: i32::from(reader.u2()),
                    name: pool.utf8(reader.u2()),
                    descriptor: pool.utf8(reader.u2()),
                    signature: None,
                    exceptions: Vec::new(),
                    visible_annotations: Vec::new(),
                    invisible_annotations: Vec::new(),
                    visible_parameter_annotations: Vec::new(),
                    annotable_parameters: None,
                    invisible_parameter_annotations: Vec::new(),
                    code: None,
                },
                code: None,
            };
            let attributes = reader.u2();
            for _ in 0..attributes {
                let attribute = pool.utf8(reader.u2());
                let length = reader.u4() as usize;
                let body = reader.take(length);
                let node = &mut method.node;
                match attribute.as_str() {
                    "Code" => method.code = Some(read_raw_code(&pool, body)),
                    "Exceptions" => {
                        let mut inner = Reader { bytes: body, at: 0 };
                        let count = inner.u2();
                        node.exceptions = (0..count).map(|_| pool.class_name(inner.u2())).collect();
                    }
                    "Signature" => {
                        node.signature = Some(pool.utf8(u16::from_be_bytes([body[0], body[1]])))
                    }
                    "Deprecated" => node.access |= op::ACC_DEPRECATED,
                    "RuntimeVisibleAnnotations" => {
                        node.visible_annotations = read_annotations(&pool, body)
                    }
                    "RuntimeInvisibleAnnotations" => {
                        node.invisible_annotations = read_annotations(&pool, body)
                    }
                    "RuntimeVisibleParameterAnnotations" => {
                        node.visible_parameter_annotations = read_parameter_annotations(&pool, body)
                    }
                    "RuntimeInvisibleParameterAnnotations" => {
                        node.invisible_parameter_annotations =
                            read_parameter_annotations(&pool, body)
                    }
                    // Type annotations do not change the code, which is all a library's inline body needs.
                    "RuntimeVisibleTypeAnnotations" | "RuntimeInvisibleTypeAnnotations" => {}
                    // Parameter names and the method's own marks do not change the code either.
                    "MethodParameters" => {}
                    other => panic!("method attribute {other} is not supported yet"),
                }
            }
            method
        })
        .collect();

    let mut class = ClassNode {
        version: i32::from(major),
        access,
        name,
        signature: None,
        super_name,
        interfaces,
        source_file: None,
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        fields,
        methods: Vec::new(),
    };
    let mut bootstraps = Vec::new();
    let class_attributes = reader.u2();
    for _ in 0..class_attributes {
        let attribute = pool.utf8(reader.u2());
        let length = reader.u4() as usize;
        let body = reader.take(length);
        match attribute.as_str() {
            "SourceFile" => {
                class.source_file = Some(pool.utf8(u16::from_be_bytes([body[0], body[1]])))
            }
            "SourceDebugExtension" => class.source_debug = Some(decode_modified_utf8(body)),
            "Signature" => {
                class.signature = Some(pool.utf8(u16::from_be_bytes([body[0], body[1]])))
            }
            "Deprecated" => class.access |= op::ACC_DEPRECATED,
            "EnclosingMethod" => {
                let owner = pool.class_name(u16::from_be_bytes([body[0], body[1]]));
                let method = u16::from_be_bytes([body[2], body[3]]);
                let method = (method != 0).then(|| pool.name_and_type(method));
                class.outer = Some((owner, method));
            }
            "InnerClasses" => class.inner_classes = read_inner_classes(&pool, body),
            "BootstrapMethods" => bootstraps = read_bootstraps(&pool, body),
            "RuntimeVisibleAnnotations" => {
                class.visible_annotations = read_annotations(&pool, body)
            }
            "RuntimeInvisibleAnnotations" => {
                class.invisible_annotations = read_annotations(&pool, body)
            }
            // Nest and sealed-class attributes do not change a library method's code, which is all
            // that the reader is used for.
            "NestHost" | "NestMembers" | "PermittedSubclasses" => {}
            other => panic!("class attribute {other} is not supported yet"),
        }
    }
    class.methods = methods
        .into_iter()
        .map(|mut method| {
            method.node.code = method
                .code
                .as_ref()
                .map(|raw| read_code(&pool, &bootstraps, raw));
            method.node
        })
        .collect();
    class
}
