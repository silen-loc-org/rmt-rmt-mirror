//! Reads a class file into the tree model (`ClassNode`). Every attribute kotlinc writes for `core`
//! is read; `StackMapTable` is not, because the writer computes frames.
//!
//! The reader is the inverse of `ClassNode::to_bytes` for the code shape the tree holds: labels are
//! created at the offsets that jumps, handlers, line numbers and local variables refer to, in
//! offset order.
//!
//! A class file that is truncated, that refers to a constant or an offset that is not there, or
//! that has an attribute or an opcode the reader does not know is an error (row 15r44c7d), never a
//! panic: a corrupt jar on the classpath must not crash the compiler.

use std::collections::{BTreeMap, BTreeSet};

use crate::annotation::AnnotationValue;
use crate::opcodes as op;
use crate::symbols::{Constant, Handle};
use crate::tree::{
    AnnotationNode, ClassNode, CodeNode, FieldNode, InnerClassNode, Insn, LocalVariableNode,
    MethodNode, TryCatchNode,
};

type ReadResult<T> = Result<T, String>;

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

fn truncated(at: usize) -> String {
    format!("the class file is truncated at byte {at}")
}

impl Reader<'_> {
    fn u1(&mut self) -> ReadResult<u8> {
        let value = *self.bytes.get(self.at).ok_or_else(|| truncated(self.at))?;
        self.at += 1;
        Ok(value)
    }

    fn u2(&mut self) -> ReadResult<u16> {
        let slice = self.take(2)?;
        Ok(u16::from_be_bytes([slice[0], slice[1]]))
    }

    fn u4(&mut self) -> ReadResult<u32> {
        let slice = self.take(4)?;
        Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn take(&mut self, length: usize) -> ReadResult<&[u8]> {
        let end = self
            .at
            .checked_add(length)
            .filter(|&end| end <= self.bytes.len())
            .ok_or_else(|| truncated(self.at))?;
        let slice = &self.bytes[self.at..end];
        self.at = end;
        Ok(slice)
    }
}

/// The big-endian `u2` at `at` in an attribute's body.
fn be_u2(body: &[u8], at: usize) -> ReadResult<u16> {
    match body.get(at..at + 2) {
        Some(&[high, low]) => Ok(u16::from_be_bytes([high, low])),
        _ => Err(format!("an attribute of {} bytes is too short", body.len())),
    }
}

/// Reads `count` items, each with `item`, in order.
fn read_list<T>(count: u16, mut item: impl FnMut() -> ReadResult<T>) -> ReadResult<Vec<T>> {
    let mut out = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        out.push(item()?);
    }
    Ok(out)
}

struct Pool(Vec<Entry>);

impl Pool {
    fn entry(&self, index: u16) -> ReadResult<&Entry> {
        self.0
            .get(usize::from(index))
            .ok_or_else(|| format!("constant pool index {index} is out of range"))
    }

    fn utf8(&self, index: u16) -> ReadResult<String> {
        match self.entry(index)? {
            Entry::Utf8(text) => Ok(text.clone()),
            other => Err(format!(
                "constant pool entry {index} is not utf8: {other:?}"
            )),
        }
    }

    fn class_name(&self, index: u16) -> ReadResult<String> {
        match self.entry(index)? {
            Entry::Class(name) => self.utf8(*name),
            other => Err(format!(
                "constant pool entry {index} is not a class: {other:?}"
            )),
        }
    }

    fn name_and_type(&self, index: u16) -> ReadResult<(String, String)> {
        match self.entry(index)? {
            Entry::NameAndType(name, descriptor) => {
                Ok((self.utf8(*name)?, self.utf8(*descriptor)?))
            }
            other => Err(format!(
                "constant pool entry {index} is not a name and type: {other:?}"
            )),
        }
    }

    fn member(&self, index: u16) -> ReadResult<(String, String, String, u8)> {
        match self.entry(index)? {
            Entry::Member(tag, class, name_and_type) => {
                let (name, descriptor) = self.name_and_type(*name_and_type)?;
                Ok((self.class_name(*class)?, name, descriptor, *tag))
            }
            other => Err(format!(
                "constant pool entry {index} is not a member: {other:?}"
            )),
        }
    }

    fn handle(&self, index: u16) -> ReadResult<Handle> {
        match self.entry(index)? {
            Entry::Handle(kind, reference) => {
                let (owner, name, descriptor, tag) = self.member(*reference)?;
                Ok(Handle {
                    tag: i32::from(*kind),
                    owner,
                    name,
                    descriptor,
                    is_interface: tag == 11,
                })
            }
            other => Err(format!(
                "constant pool entry {index} is not a method handle: {other:?}"
            )),
        }
    }

    fn constant(&self, index: u16) -> ReadResult<Constant> {
        match self.entry(index)? {
            Entry::Integer(value) => Ok(Constant::Int(*value)),
            Entry::Float(value) => Ok(Constant::Float(*value)),
            Entry::Long(value) => Ok(Constant::Long(*value)),
            Entry::Double(value) => Ok(Constant::Double(*value)),
            Entry::Str(text) => Ok(Constant::String(self.utf8(*text)?)),
            Entry::Class(name) => Ok(Constant::Class(self.utf8(*name)?)),
            Entry::MethodType(descriptor) => Ok(Constant::MethodType(self.utf8(*descriptor)?)),
            Entry::Handle(..) => Ok(Constant::Handle(self.handle(index)?)),
            other => Err(format!("unsupported constant {other:?}")),
        }
    }
}

fn parse_pool(reader: &mut Reader<'_>) -> ReadResult<Pool> {
    let count = usize::from(reader.u2()?);
    let mut entries = vec![Entry::None];
    while entries.len() < count {
        let tag = reader.u1()?;
        let entry = match tag {
            1 => {
                let length = usize::from(reader.u2()?);
                Entry::Utf8(decode_modified_utf8(reader.take(length)?)?)
            }
            3 => Entry::Integer(reader.u4()? as i32),
            4 => Entry::Float(f32::from_bits(reader.u4()?)),
            5 => {
                let high = u64::from(reader.u4()?);
                let low = u64::from(reader.u4()?);
                Entry::Long(((high << 32) | low) as i64)
            }
            6 => {
                let high = u64::from(reader.u4()?);
                let low = u64::from(reader.u4()?);
                Entry::Double(f64::from_bits((high << 32) | low))
            }
            7 => Entry::Class(reader.u2()?),
            8 => Entry::Str(reader.u2()?),
            9..=11 => {
                let class = reader.u2()?;
                let name_and_type = reader.u2()?;
                Entry::Member(tag, class, name_and_type)
            }
            12 => {
                let name = reader.u2()?;
                let descriptor = reader.u2()?;
                Entry::NameAndType(name, descriptor)
            }
            15 => {
                let kind = reader.u1()?;
                let reference = reader.u2()?;
                Entry::Handle(kind, reference)
            }
            16 => Entry::MethodType(reader.u2()?),
            17 => {
                reader.u2()?;
                reader.u2()?;
                Entry::Other
            }
            18 => {
                let bootstrap = reader.u2()?;
                let name_and_type = reader.u2()?;
                Entry::InvokeDynamic(bootstrap, name_and_type)
            }
            19 | 20 => {
                reader.u2()?;
                Entry::Other
            }
            other => return Err(format!("unknown constant tag {other}")),
        };
        let wide = matches!(entry, Entry::Long(_) | Entry::Double(_));
        entries.push(entry);
        if wide {
            entries.push(Entry::None);
        }
    }
    Ok(Pool(entries))
}

fn decode_modified_utf8(raw: &[u8]) -> ReadResult<String> {
    // ASCII is the same in modified UTF-8 and UTF-8, and it is almost every string of a class file.
    if raw.is_ascii()
        && let Ok(text) = std::str::from_utf8(raw)
    {
        return Ok(text.to_owned());
    }
    let truncated_string =
        || "a modified UTF-8 string ends in the middle of a character".to_owned();
    let mut units = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let byte = raw[i];
        if byte & 0x80 == 0 {
            units.push(u16::from(byte));
            i += 1;
        } else if byte & 0xE0 == 0xC0 {
            let second = *raw.get(i + 1).ok_or_else(truncated_string)?;
            units.push((u16::from(byte & 0x1F) << 6) | u16::from(second & 0x3F));
            i += 2;
        } else {
            let second = *raw.get(i + 1).ok_or_else(truncated_string)?;
            let third = *raw.get(i + 2).ok_or_else(truncated_string)?;
            units.push(
                (u16::from(byte & 0x0F) << 12)
                    | (u16::from(second & 0x3F) << 6)
                    | u16::from(third & 0x3F),
            );
            i += 3;
        }
    }
    String::from_utf16(&units).map_err(|_| "a modified UTF-8 string is not valid UTF-16".to_owned())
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

fn read_raw_code(pool: &Pool, body: &[u8]) -> ReadResult<RawCode> {
    let mut reader = Reader { bytes: body, at: 0 };
    let _max_stack = reader.u2()?;
    let _max_locals = reader.u2()?;
    let length = reader.u4()? as usize;
    let code = reader.take(length)?.to_vec();
    let handler_count = reader.u2()?;
    let handlers = read_list(handler_count, || {
        Ok((reader.u2()?, reader.u2()?, reader.u2()?, reader.u2()?))
    })?;
    let mut raw = RawCode {
        code,
        handlers,
        lines: Vec::new(),
        locals: Vec::new(),
        local_types: Vec::new(),
    };
    let attributes = reader.u2()?;
    for _ in 0..attributes {
        let name = pool.utf8(reader.u2()?)?;
        let length = reader.u4()? as usize;
        let mut inner = Reader {
            bytes: reader.take(length)?,
            at: 0,
        };
        match name.as_str() {
            "LineNumberTable" => {
                let count = inner.u2()?;
                raw.lines = read_list(count, || Ok((inner.u2()?, inner.u2()?)))?;
            }
            "LocalVariableTable" => {
                let count = inner.u2()?;
                raw.locals = read_list(count, || {
                    Ok((
                        inner.u2()?,
                        inner.u2()?,
                        inner.u2()?,
                        inner.u2()?,
                        inner.u2()?,
                    ))
                })?;
            }
            "LocalVariableTypeTable" => {
                let count = inner.u2()?;
                raw.local_types = read_list(count, || {
                    Ok((
                        inner.u2()?,
                        inner.u2()?,
                        inner.u2()?,
                        inner.u2()?,
                        inner.u2()?,
                    ))
                })?;
            }
            "StackMapTable" => {}
            other => return Err(format!("unsupported Code attribute {other}")),
        }
    }
    Ok(raw)
}

fn read_value(pool: &Pool, reader: &mut Reader<'_>) -> ReadResult<AnnotationValue> {
    let tag = reader.u1()?;
    match tag {
        b's' => Ok(AnnotationValue::String(pool.utf8(reader.u2()?)?)),
        b'I' => match pool.entry(reader.u2()?)? {
            Entry::Integer(value) => Ok(AnnotationValue::Int(*value)),
            other => Err(format!("an int element is {other:?}")),
        },
        b'Z' => match pool.entry(reader.u2()?)? {
            Entry::Integer(value) => Ok(AnnotationValue::Boolean(*value != 0)),
            other => Err(format!("a boolean element is {other:?}")),
        },
        b'e' => {
            let descriptor = pool.utf8(reader.u2()?)?;
            let name = pool.utf8(reader.u2()?)?;
            Ok(AnnotationValue::Enum(descriptor, name))
        }
        b'c' => Ok(AnnotationValue::Class(pool.utf8(reader.u2()?)?)),
        b'[' => {
            let count = reader.u2()?;
            let mut items = Vec::with_capacity(usize::from(count));
            for _ in 0..count {
                items.push(read_value(pool, reader)?);
            }
            Ok(AnnotationValue::Array(items))
        }
        b'@' => {
            let annotation = read_annotation(pool, reader)?;
            Ok(AnnotationValue::Annotation(
                annotation.descriptor,
                annotation.values,
            ))
        }
        other => Err(format!("unsupported element tag {}", other as char)),
    }
}

fn read_annotation(pool: &Pool, reader: &mut Reader<'_>) -> ReadResult<AnnotationNode> {
    let descriptor = pool.utf8(reader.u2()?)?;
    let count = reader.u2()?;
    let mut values = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        let name = pool.utf8(reader.u2()?)?;
        values.push((name, read_value(pool, reader)?));
    }
    Ok(AnnotationNode { descriptor, values })
}

fn read_annotations(pool: &Pool, body: &[u8]) -> ReadResult<Vec<AnnotationNode>> {
    let mut reader = Reader { bytes: body, at: 0 };
    let count = reader.u2()?;
    read_list(count, || read_annotation(pool, &mut reader))
}

fn read_parameter_annotations(pool: &Pool, body: &[u8]) -> ReadResult<Vec<Vec<AnnotationNode>>> {
    let mut reader = Reader { bytes: body, at: 0 };
    let parameters = reader.u1()?;
    read_list(u16::from(parameters), || {
        let count = reader.u2()?;
        read_list(count, || read_annotation(pool, &mut reader))
    })
}

fn read_bootstraps(pool: &Pool, body: &[u8]) -> ReadResult<Vec<(Handle, Vec<Constant>)>> {
    let mut reader = Reader { bytes: body, at: 0 };
    let count = reader.u2()?;
    read_list(count, || {
        let handle = pool.handle(reader.u2()?)?;
        let arguments = reader.u2()?;
        let constants = read_list(arguments, || pool.constant(reader.u2()?))?;
        Ok((handle, constants))
    })
}

fn read_inner_classes(pool: &Pool, body: &[u8]) -> ReadResult<Vec<InnerClassNode>> {
    let mut reader = Reader { bytes: body, at: 0 };
    let count = reader.u2()?;
    read_list(count, || {
        let inner = reader.u2()?;
        let outer = reader.u2()?;
        let name = reader.u2()?;
        let access = reader.u2()?;
        Ok(InnerClassNode {
            name: pool.class_name(inner)?,
            outer: if outer != 0 {
                Some(pool.class_name(outer)?)
            } else {
                None
            },
            inner: if name != 0 {
                Some(pool.utf8(name)?)
            } else {
                None
            },
            access: i32::from(access),
        })
    })
}

/// The byte at `index` of the code.
fn code_byte(code: &[u8], index: usize) -> ReadResult<u8> {
    code.get(index)
        .copied()
        .ok_or_else(|| format!("the code ends at byte {} inside an instruction", code.len()))
}

/// The big-endian `i32` at `index` of the code.
fn code_word(code: &[u8], index: usize) -> ReadResult<i32> {
    match index.checked_add(4).and_then(|end| code.get(index..end)) {
        Some(&[a, b, c, d]) => Ok(i32::from_be_bytes([a, b, c, d])),
        _ => Err(format!(
            "the code ends at byte {} inside a switch table",
            code.len()
        )),
    }
}

/// The big-endian `u2` at `index` of the code.
fn code_short(code: &[u8], index: usize) -> ReadResult<u16> {
    Ok(u16::from_be_bytes([
        code_byte(code, index)?,
        code_byte(code, index + 1)?,
    ]))
}

/// The offset `offset` from the instruction at `pc`: a jump target, which is never before the code.
fn target(pc: usize, offset: i32) -> ReadResult<usize> {
    usize::try_from(pc as i64 + i64::from(offset))
        .map_err(|_| format!("a jump at byte {pc} goes before the code"))
}

/// The length of the instruction at `pc`, with its padding for the switches.
fn instruction_length(code: &[u8], pc: usize) -> ReadResult<usize> {
    Ok(match code_byte(code, pc)? {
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
            if code_byte(code, pc + 1)? == 0x84 {
                6
            } else {
                4
            }
        }
        0xaa => {
            let at = (pc + 4) & !3;
            let low = code_word(code, at + 4)?;
            let high = code_word(code, at + 8)?;
            let count = usize::try_from(i64::from(high) - i64::from(low) + 1)
                .map_err(|_| format!("a table switch at byte {pc} has high below low"))?;
            at + 12 + 4 * count - pc
        }
        0xab => {
            let at = (pc + 4) & !3;
            let count = usize::try_from(code_word(code, at + 4)?)
                .map_err(|_| format!("a lookup switch at byte {pc} has a negative count"))?;
            at + 8 + 8 * count - pc
        }
        _ => 1,
    })
}

/// The targets of a switch at `pc`: the default first, then the cases in table order.
fn switch_targets(code: &[u8], pc: usize) -> ReadResult<Vec<usize>> {
    let mut at = (pc + 4) & !3;
    let mut out = vec![target(pc, code_word(code, at)?)?];
    if code_byte(code, pc)? == 0xaa {
        let low = code_word(code, at + 4)?;
        let high = code_word(code, at + 8)?;
        at += 12;
        for _ in low..=high {
            out.push(target(pc, code_word(code, at)?)?);
            at += 4;
        }
    } else {
        let count = code_word(code, at + 4)?;
        at += 8;
        for _ in 0..count {
            out.push(target(pc, code_word(code, at + 4)?)?);
            at += 8;
        }
    }
    Ok(out)
}

/// The start of every instruction of the code, in order.
fn instruction_starts(code: &[u8]) -> ReadResult<BTreeSet<usize>> {
    let mut starts = BTreeSet::new();
    let mut pc = 0;
    while pc < code.len() {
        starts.insert(pc);
        pc += instruction_length(code, pc)?;
    }
    Ok(starts)
}

fn jump_targets(code: &[u8]) -> ReadResult<Vec<usize>> {
    let mut targets = Vec::new();
    let mut pc = 0;
    while pc < code.len() {
        match code[pc] {
            0x99..=0xa7 | 0xc6 | 0xc7 => {
                let offset =
                    i16::from_be_bytes([code_byte(code, pc + 1)?, code_byte(code, pc + 2)?]);
                targets.push(target(pc, i32::from(offset))?);
            }
            0xaa | 0xab => targets.extend(switch_targets(code, pc)?),
            _ => {}
        }
        pc += instruction_length(code, pc)?;
    }
    Ok(targets)
}

/// Decodes the instruction at `pc` into the tree; `labels` maps offsets to label ids.
fn decode_insn(
    pool: &Pool,
    bootstraps: &[(Handle, Vec<Constant>)],
    labels: &BTreeMap<usize, usize>,
    code: &[u8],
    pc: usize,
) -> ReadResult<Insn> {
    let opcode = i32::from(code_byte(code, pc)?);
    let byte = |offset: usize| code_byte(code, pc + offset);
    let short = |offset: usize| code_short(code, pc + offset);
    let label_at = |offset: usize| {
        labels
            .get(&offset)
            .copied()
            .ok_or_else(|| format!("the jump target {offset} is not an instruction"))
    };
    Ok(match opcode {
        0x10 => Insn::IntOp(op::BIPUSH, i32::from(byte(1)? as i8)),
        0x11 => Insn::IntOp(op::SIPUSH, i32::from(short(1)? as i16)),
        0x12 => Insn::Ldc(pool.constant(u16::from(byte(1)?))?),
        0x13 | 0x14 => Insn::Ldc(pool.constant(short(1)?)?),
        0x15..=0x19 => Insn::Var(opcode, i32::from(byte(1)?)),
        0x1a..=0x2d => {
            let k = opcode - 0x1a;
            Insn::Var(op::ILOAD + k / 4, k % 4)
        }
        0x36..=0x3a => Insn::Var(opcode, i32::from(byte(1)?)),
        0x3b..=0x4e => {
            let k = opcode - 0x3b;
            Insn::Var(op::ISTORE + k / 4, k % 4)
        }
        0x84 => Insn::Iinc(i32::from(byte(1)?), i32::from(byte(2)? as i8)),
        0x99..=0xa7 | 0xc6 | 0xc7 => {
            let offset = short(1)? as i16;
            Insn::Jump(opcode, label_at(target(pc, i32::from(offset))?)?)
        }
        0xaa | 0xab => {
            let targets = switch_targets(code, pc)?;
            let at = (pc + 4) & !3;
            let default = label_at(targets[0])?;
            let branches = targets[1..]
                .iter()
                .map(|&t| label_at(t))
                .collect::<ReadResult<Vec<usize>>>()?;
            if opcode == 0xaa {
                Insn::TableSwitch {
                    min: code_word(code, at + 4)?,
                    max: code_word(code, at + 8)?,
                    default,
                    labels: branches,
                }
            } else {
                let count = usize::try_from(code_word(code, at + 4)?)
                    .map_err(|_| format!("a lookup switch at byte {pc} has a negative count"))?;
                let mut keys = Vec::with_capacity(count);
                for k in 0..count {
                    keys.push(code_word(code, at + 8 + 8 * k)?);
                }
                Insn::LookupSwitch {
                    default,
                    keys,
                    labels: branches,
                }
            }
        }
        0xb2..=0xb5 => {
            let (owner, name, descriptor, _) = pool.member(short(1)?)?;
            Insn::Field(opcode, owner, name, descriptor)
        }
        0xb6..=0xb9 => {
            let (owner, name, descriptor, tag) = pool.member(short(1)?)?;
            Insn::Method(opcode, owner, name, descriptor, tag == 11)
        }
        0xba => {
            let (bootstrap, name_and_type) = match pool.entry(short(1)?)? {
                Entry::InvokeDynamic(bootstrap, name_and_type) => (*bootstrap, *name_and_type),
                other => return Err(format!("invokedynamic of {other:?}")),
            };
            let (name, descriptor) = pool.name_and_type(name_and_type)?;
            let (handle, arguments) = bootstraps
                .get(usize::from(bootstrap))
                .cloned()
                .ok_or_else(|| format!("bootstrap method {bootstrap} is not there"))?;
            Insn::InvokeDynamic(name, descriptor, handle, arguments)
        }
        0xbb | 0xbd | 0xc0 | 0xc1 => Insn::Type(opcode, pool.class_name(short(1)?)?),
        0xbc => Insn::IntOp(op::NEWARRAY, i32::from(byte(1)?)),
        0xc5 => Insn::MultiANewArray(pool.class_name(short(1)?)?, i32::from(byte(3)?)),
        0xc4 => {
            let wide_op = i32::from(byte(1)?);
            let var = short(2)?;
            if wide_op == 0x84 {
                Insn::Iinc(i32::from(var), i32::from(short(4)? as i16))
            } else {
                Insn::Var(wide_op, i32::from(var))
            }
        }
        _ => {
            if !matches!(
                opcode,
                0x00..=0x0f | 0x1a..=0x35 | 0x4f..=0x98 | 0xac..=0xb1 | 0xbe | 0xbf | 0xc2 | 0xc3
            ) {
                return Err(format!("unsupported opcode {opcode:#x}"));
            }
            Insn::Op(opcode)
        }
    })
}

fn read_code(
    pool: &Pool,
    bootstraps: &[(Handle, Vec<Constant>)],
    raw: &RawCode,
) -> ReadResult<CodeNode> {
    let code = &raw.code;
    let mut targets = jump_targets(code)?;
    for (start, end, handler, _) in &raw.handlers {
        targets.extend([*start as usize, *end as usize, *handler as usize]);
    }
    for (pc, _) in &raw.lines {
        targets.push(*pc as usize);
    }
    for (start, length, ..) in &raw.locals {
        targets.push(*start as usize);
        targets.push(*start as usize + *length as usize);
    }
    targets.push(code.len());
    targets.sort_unstable();
    targets.dedup();
    // Every label must be at an instruction, or at the end of the code.
    let starts = instruction_starts(code)?;
    if let Some(&bad) = targets
        .iter()
        .find(|&&offset| offset != code.len() && !starts.contains(&offset))
    {
        return Err(format!("a label at byte {bad} is not at an instruction"));
    }
    let labels: BTreeMap<usize, usize> = targets
        .iter()
        .enumerate()
        .map(|(id, &offset)| (offset, id))
        .collect();
    let label_of = |offset: usize| {
        labels
            .get(&offset)
            .copied()
            .ok_or_else(|| format!("a label at byte {offset} is missing"))
    };

    let mut insns = Vec::new();
    let mut pc = 0;
    while pc < code.len() {
        if let Some(&label) = labels.get(&pc) {
            insns.push(Insn::Label(label));
        }
        insns.push(decode_insn(pool, bootstraps, &labels, code, pc)?);
        pc += instruction_length(code, pc)?;
    }
    if let Some(&label) = labels.get(&code.len()) {
        insns.push(Insn::Label(label));
    }

    let mut handlers = Vec::with_capacity(raw.handlers.len());
    for (start, end, handler, catch) in &raw.handlers {
        handlers.push(TryCatchNode {
            start: label_of(*start as usize)?,
            end: label_of(*end as usize)?,
            handler: label_of(*handler as usize)?,
            catch_type: if *catch != 0 {
                Some(pool.class_name(*catch)?)
            } else {
                None
            },
        });
    }
    let mut lines = Vec::with_capacity(raw.lines.len());
    for (pc, line) in &raw.lines {
        lines.push((label_of(*pc as usize)?, u32::from(*line)));
    }
    let mut locals = Vec::with_capacity(raw.locals.len());
    for (start, length, name, descriptor, index) in &raw.locals {
        let signature = raw
            .local_types
            .iter()
            .find(|(s, l, n, _, i)| (s, l, n, i) == (start, length, name, index))
            .map(|(.., signature, _)| pool.utf8(*signature))
            .transpose()?;
        locals.push(LocalVariableNode {
            name: pool.utf8(*name)?,
            descriptor: pool.utf8(*descriptor)?,
            signature,
            start: label_of(*start as usize)?,
            end: label_of(*start as usize + *length as usize)?,
            index: i32::from(*index),
        });
    }
    Ok(CodeNode {
        inline_refs: Vec::new(),
        slot_overflow: false,
        label_count: labels.len(),
        insns,
        handlers,
        lines,
        locals,
    })
}

struct RawMethod {
    node: MethodNode,
    code: Option<RawCode>,
}

/// Reads a class file into the tree model. Fails with the reason when the bytes are not a class
/// file this reader understands (row 15r44c7d).
pub fn read_class(bytes: &[u8]) -> ReadResult<ClassNode> {
    let mut reader = Reader { bytes, at: 0 };
    let magic = reader.u4()?;
    if magic != 0xCAFE_BABE {
        return Err(format!("not a class file: the magic is {magic:#x}"));
    }
    let _minor = reader.u2()?;
    let major = reader.u2()?;
    let pool = parse_pool(&mut reader)?;
    let access = i32::from(reader.u2()?);
    let name = pool.class_name(reader.u2()?)?;
    let super_index = reader.u2()?;
    let super_name = if super_index != 0 {
        Some(pool.class_name(super_index)?)
    } else {
        None
    };
    let interface_count = reader.u2()?;
    let interfaces = read_list(interface_count, || pool.class_name(reader.u2()?))?;

    let field_count = reader.u2()?;
    let mut fields: Vec<FieldNode> = Vec::with_capacity(usize::from(field_count));
    for _ in 0..field_count {
        let mut field = FieldNode {
            access: i32::from(reader.u2()?),
            name: pool.utf8(reader.u2()?)?,
            descriptor: pool.utf8(reader.u2()?)?,
            signature: None,
            constant: None,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        };
        let attributes = reader.u2()?;
        for _ in 0..attributes {
            let attribute = pool.utf8(reader.u2()?)?;
            let length = reader.u4()? as usize;
            let body = reader.take(length)?;
            match attribute.as_str() {
                "ConstantValue" => field.constant = Some(pool.constant(be_u2(body, 0)?)?),
                "Signature" => field.signature = Some(pool.utf8(be_u2(body, 0)?)?),
                "Deprecated" => field.access |= op::ACC_DEPRECATED,
                "RuntimeVisibleAnnotations" => {
                    field.visible_annotations = read_annotations(&pool, body)?
                }
                "RuntimeInvisibleAnnotations" => {
                    field.invisible_annotations = read_annotations(&pool, body)?
                }
                other => return Err(format!("field attribute {other} is not supported yet")),
            }
        }
        fields.push(field);
    }

    let method_count = reader.u2()?;
    let mut methods: Vec<RawMethod> = Vec::with_capacity(usize::from(method_count));
    for _ in 0..method_count {
        let mut method = RawMethod {
            node: MethodNode {
                access: i32::from(reader.u2()?),
                name: pool.utf8(reader.u2()?)?,
                descriptor: pool.utf8(reader.u2()?)?,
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
        let attributes = reader.u2()?;
        for _ in 0..attributes {
            let attribute = pool.utf8(reader.u2()?)?;
            let length = reader.u4()? as usize;
            let body = reader.take(length)?;
            let node = &mut method.node;
            match attribute.as_str() {
                "Code" => method.code = Some(read_raw_code(&pool, body)?),
                "Exceptions" => {
                    let mut inner = Reader { bytes: body, at: 0 };
                    let count = inner.u2()?;
                    node.exceptions = read_list(count, || pool.class_name(inner.u2()?))?;
                }
                "Signature" => node.signature = Some(pool.utf8(be_u2(body, 0)?)?),
                "Deprecated" => node.access |= op::ACC_DEPRECATED,
                "RuntimeVisibleAnnotations" => {
                    node.visible_annotations = read_annotations(&pool, body)?
                }
                "RuntimeInvisibleAnnotations" => {
                    node.invisible_annotations = read_annotations(&pool, body)?
                }
                "RuntimeVisibleParameterAnnotations" => {
                    node.visible_parameter_annotations = read_parameter_annotations(&pool, body)?
                }
                "RuntimeInvisibleParameterAnnotations" => {
                    node.invisible_parameter_annotations = read_parameter_annotations(&pool, body)?
                }
                // Type annotations do not change the code, which is all a library's inline body needs.
                "RuntimeVisibleTypeAnnotations" | "RuntimeInvisibleTypeAnnotations" => {}
                // Parameter names and the method's own marks do not change the code either.
                "MethodParameters" => {}
                other => return Err(format!("method attribute {other} is not supported yet")),
            }
        }
        methods.push(method);
    }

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
    let class_attributes = reader.u2()?;
    for _ in 0..class_attributes {
        let attribute = pool.utf8(reader.u2()?)?;
        let length = reader.u4()? as usize;
        let body = reader.take(length)?;
        match attribute.as_str() {
            "SourceFile" => class.source_file = Some(pool.utf8(be_u2(body, 0)?)?),
            "SourceDebugExtension" => class.source_debug = Some(decode_modified_utf8(body)?),
            "Signature" => class.signature = Some(pool.utf8(be_u2(body, 0)?)?),
            "Deprecated" => class.access |= op::ACC_DEPRECATED,
            "EnclosingMethod" => {
                let owner = pool.class_name(be_u2(body, 0)?)?;
                let method = be_u2(body, 2)?;
                let method = if method != 0 {
                    Some(pool.name_and_type(method)?)
                } else {
                    None
                };
                class.outer = Some((owner, method));
            }
            "InnerClasses" => class.inner_classes = read_inner_classes(&pool, body)?,
            "BootstrapMethods" => bootstraps = read_bootstraps(&pool, body)?,
            "RuntimeVisibleAnnotations" => {
                class.visible_annotations = read_annotations(&pool, body)?
            }
            "RuntimeInvisibleAnnotations" => {
                class.invisible_annotations = read_annotations(&pool, body)?
            }
            // Nest and sealed-class attributes do not change a library method's code, which is all
            // that the reader is used for.
            "NestHost" | "NestMembers" | "PermittedSubclasses" => {}
            other => return Err(format!("class attribute {other} is not supported yet")),
        }
    }
    for method in methods {
        let mut node = method.node;
        node.code = method
            .code
            .as_ref()
            .map(|raw| read_code(&pool, &bootstraps, raw))
            .transpose()?;
        class.methods.push(node);
    }
    Ok(class)
}
