//! Reads class files: their names, their methods, and the `kotlin.Metadata` annotation that Kotlin
//! libraries carry.

/// The fields of a `kotlin.Metadata` annotation that a library needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KotlinMetadata {
    /// `k`: 1 for a class, 2 for a file facade, 4 for a multifile facade, 5 for one of its parts.
    pub kind: i32,
    /// `xs`: the facade of a multifile part.
    pub extra_string: Option<String>,
    /// `d1`: the protobuf data, bit-encoded in strings.
    pub data1: Vec<String>,
    /// `d2`: the string table of `d1`.
    pub data2: Vec<String>,
}

/// A method of a class file, as its declaration states it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodInfo {
    pub access: u16,
    pub name: String,
    pub descriptor: String,
}

/// The parts of a class file that a compiler reads from a library class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassInfo {
    pub access: u16,
    /// Internal name, such as `java/lang/Math`.
    pub name: String,
    pub methods: Vec<MethodInfo>,
    pub metadata: Option<KotlinMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    Int(i32),
    String(String),
    Array(Vec<Value>),
    Other,
}

/// Reads the name, the methods and the `kotlin.Metadata` annotation of a class file.
pub fn read_class(bytes: &[u8]) -> Result<ClassInfo, String> {
    let mut reader = Reader { bytes, position: 0 };
    if reader.u32()? != 0xCAFE_BABE {
        return Err("not a class file".to_owned());
    }
    reader.skip(4)?;
    let pool = reader.constant_pool()?;
    let access = reader.u16()?;
    let name = pool.class_name(reader.u16()?)?;
    reader.skip(2)?;
    let interfaces = usize::from(reader.u16()?);
    reader.skip(2 * interfaces)?;
    reader.members()?;
    let methods = reader.members_with_names(&pool)?;
    let mut metadata = None;
    let attributes = reader.u16()?;
    for _ in 0..attributes {
        let attribute = pool.utf8(reader.u16()?)?;
        let length = reader.u32()? as usize;
        let body = reader.take(length)?;
        if attribute != "RuntimeVisibleAnnotations" {
            continue;
        }
        if let Some(found) = kotlin_metadata_in(body, &pool)? {
            metadata = Some(found);
        }
    }
    Ok(ClassInfo {
        access,
        name,
        methods,
        metadata,
    })
}

/// Reads the access flags of a class file only: the constant pool is skipped without decoding its
/// strings, which is most of the cost of `read_class` on a large library class.
pub fn read_access_flags(bytes: &[u8]) -> Result<u16, String> {
    let mut reader = Reader { bytes, position: 0 };
    if reader.u32()? != 0xCAFE_BABE {
        return Err("not a class file".to_owned());
    }
    reader.skip(4)?;
    let count = usize::from(reader.u16()?);
    let mut index = 1;
    while index < count {
        let tag = reader.u8()?;
        match tag {
            1 => {
                let length = usize::from(reader.u16()?);
                reader.skip(length)?;
            }
            3 | 4 | 9..=12 | 17 | 18 => reader.skip(4)?,
            5 | 6 => {
                reader.skip(8)?;
                index += 1;
            }
            7 | 8 | 16 | 19 | 20 => reader.skip(2)?,
            15 => reader.skip(3)?,
            _ => return Err(format!("unknown constant tag {tag}")),
        }
        index += 1;
    }
    reader.u16()
}

/// Returns the `kotlin.Metadata` annotation of the class file, or `None` if it has none.
pub fn read_kotlin_metadata(bytes: &[u8]) -> Result<Option<KotlinMetadata>, String> {
    read_class(bytes).map(|class| class.metadata)
}

fn kotlin_metadata_in(body: &[u8], pool: &Pool) -> Result<Option<KotlinMetadata>, String> {
    let mut body = Reader {
        bytes: body,
        position: 0,
    };
    let count = body.u16()?;
    for _ in 0..count {
        let descriptor = pool.utf8(body.u16()?)?;
        let pairs = body.u16()?;
        let mut values = Vec::new();
        for _ in 0..pairs {
            let key = pool.utf8(body.u16()?)?;
            let value = body.element(pool)?;
            values.push((key, value));
        }
        if descriptor == "Lkotlin/Metadata;" {
            return metadata_from(values).map(Some);
        }
    }
    Ok(None)
}

fn metadata_from(values: Vec<(String, Value)>) -> Result<KotlinMetadata, String> {
    let mut metadata = KotlinMetadata {
        kind: 1,
        extra_string: None,
        data1: Vec::new(),
        data2: Vec::new(),
    };
    for (key, value) in values {
        match (key.as_str(), value) {
            ("k", Value::Int(kind)) => metadata.kind = kind,
            ("xs", Value::String(text)) => metadata.extra_string = Some(text),
            ("d1", Value::Array(items)) => metadata.data1 = strings(items)?,
            ("d2", Value::Array(items)) => metadata.data2 = strings(items)?,
            _ => {}
        }
    }
    Ok(metadata)
}

fn strings(items: Vec<Value>) -> Result<Vec<String>, String> {
    items
        .into_iter()
        .map(|item| match item {
            Value::String(text) => Ok(text),
            _ => Err("kotlin.Metadata string array holds a non-string".to_owned()),
        })
        .collect()
}

enum Constant<'a> {
    /// The raw modified UTF-8 bytes, decoded when the entry is read: most entries of a library class
    /// are never read, and decoding all of them was a fifth of a small compile.
    Utf8(&'a [u8]),
    Integer(i32),
    Class(u16),
    Str(u16),
    /// A field, method or interface method reference: its class, and its name and type.
    Member {
        class: u16,
        name_and_type: u16,
    },
    NameAndType {
        name: u16,
        descriptor: u16,
    },
    Other,
}

struct Pool<'a>(Vec<Constant<'a>>);

impl Pool<'_> {
    fn utf8(&self, index: u16) -> Result<String, String> {
        match self.0.get(usize::from(index)) {
            Some(Constant::Utf8(bytes)) => Ok(modified_utf8(bytes)),
            _ => Err(format!("constant {index} is not a Utf8 entry")),
        }
    }

    fn class_name(&self, index: u16) -> Result<String, String> {
        match self.0.get(usize::from(index)) {
            Some(Constant::Class(name)) => self.utf8(*name),
            _ => Err(format!("constant {index} is not a Class entry")),
        }
    }

    fn string(&self, index: u16) -> Result<String, String> {
        match self.0.get(usize::from(index)) {
            Some(Constant::Str(text)) => self.utf8(*text),
            _ => Err(format!("constant {index} is not a String entry")),
        }
    }

    /// The class, name and descriptor of a member reference.
    fn member(&self, index: u16) -> Result<(String, String, String), String> {
        match self.0.get(usize::from(index)) {
            Some(Constant::Member {
                class,
                name_and_type,
            }) => {
                let owner = self.class_name(*class)?;
                match self.0.get(usize::from(*name_and_type)) {
                    Some(Constant::NameAndType { name, descriptor }) => {
                        Ok((owner, self.utf8(*name)?, self.utf8(*descriptor)?))
                    }
                    _ => Err(format!(
                        "constant {name_and_type} is not a NameAndType entry"
                    )),
                }
            }
            _ => Err(format!("constant {index} is not a member reference")),
        }
    }
}

/// A field or method reference, resolved to its owner, name and descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub owner: String,
    pub name: String,
    pub descriptor: String,
}

/// A local variable of a method, from its `LocalVariableTable`: its name and descriptor, the slot
/// it lives in, and the range of code in which it is live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalVariable {
    pub name: String,
    pub descriptor: String,
    pub slot: u16,
    pub start: u16,
    pub length: u16,
}

/// One decoded instruction: `pc` is its offset in the code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instruction {
    pub pc: u32,
    pub op: Op,
}

/// The decoded instructions that a library inline body uses. An opcode outside this set is an
/// error rather than being skipped, since a splice that misses an instruction is not
/// byte-identical.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// An instruction without operands, by opcode.
    Simple(u8),
    PushInt(i32),
    /// `ldc` of a string, by its text.
    PushString(String),
    /// `iload` or `aload`, by opcode and slot.
    Load(u8, u16),
    /// `istore` or `astore`, by opcode and slot.
    Store(u8, u16),
    Iinc(u16, i8),
    /// A branch by opcode, with its target offset.
    Branch(u8, u32),
    /// `invokevirtual`, `invokespecial`, `invokestatic` or `invokeinterface`, by opcode.
    Invoke(u8, Member),
    /// A field instruction by opcode.
    Field(u8, Member),
    /// `new`, `anewarray`, `checkcast` or `instanceof`, by opcode and class.
    Type(u8, String),
}

/// The code of one method: its instructions, and its named locals from the `LocalVariableTable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodCode {
    pub instructions: Vec<Instruction>,
    /// The length of the code in bytes: the end of the last instruction.
    pub code_length: u32,
    pub locals: Vec<LocalVariable>,
    /// The `LineNumberTable` as `(pc, line)` pairs, in order.
    pub lines: Vec<(u32, u32)>,
}

/// Reads the name of the source file that a class was compiled from, from its `SourceFile`
/// attribute, such as `_Collections.kt`.
pub fn read_source_file(bytes: &[u8]) -> Result<Option<String>, String> {
    let mut reader = Reader { bytes, position: 0 };
    if reader.u32()? != 0xCAFE_BABE {
        return Err("not a class file".to_owned());
    }
    reader.skip(4)?;
    let pool = reader.constant_pool()?;
    reader.skip(6)?;
    let interfaces = usize::from(reader.u16()?);
    reader.skip(2 * interfaces)?;
    reader.members()?;
    reader.members_with_names(&pool)?;
    let attributes = reader.u16()?;
    for _ in 0..attributes {
        let attribute = pool.utf8(reader.u16()?)?;
        let length = reader.u32()? as usize;
        let body = reader.take(length)?;
        if attribute == "SourceFile" {
            let index = u16::from_be_bytes([body[0], body[1]]);
            return pool.utf8(index).map(Some);
        }
    }
    Ok(None)
}

/// Reads the `SourceDebugExtension` of a class, its source map text, if it has one.
pub fn read_source_debug_extension(bytes: &[u8]) -> Result<Option<String>, String> {
    let mut reader = Reader { bytes, position: 0 };
    if reader.u32()? != 0xCAFE_BABE {
        return Err("not a class file".to_owned());
    }
    reader.skip(4)?;
    let pool = reader.constant_pool()?;
    reader.skip(6)?;
    let interfaces = usize::from(reader.u16()?);
    reader.skip(2 * interfaces)?;
    reader.members()?;
    reader.members_with_names(&pool)?;
    let attributes = reader.u16()?;
    for _ in 0..attributes {
        let attribute = pool.utf8(reader.u16()?)?;
        let length = reader.u32()? as usize;
        let body = reader.take(length)?;
        if attribute == "SourceDebugExtension" {
            return Ok(Some(modified_utf8(body)));
        }
    }
    Ok(None)
}

/// One range of a source map's Kotlin stratum: `count` lines of file `file` from line `real`,
/// which are the lines `output` onwards of the class's own (virtual) line numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRange {
    pub real: u32,
    pub file: u32,
    pub count: u32,
    pub output: u32,
}

/// The ranges of the Kotlin stratum of a source map, in order: the `*L` section of `*S Kotlin`.
pub fn kotlin_stratum_ranges(smap: &str) -> Result<Vec<SourceRange>, String> {
    let mut ranges = Vec::new();
    let mut in_kotlin = false;
    let mut in_lines = false;
    for line in smap.lines() {
        match line {
            "*S Kotlin" => in_kotlin = true,
            "*S KotlinDebug" => break,
            "*L" if in_kotlin => in_lines = true,
            _ if in_lines => {
                let malformed = || format!("malformed source map line `{line}`");
                let (real, rest) = line.split_once('#').ok_or_else(malformed)?;
                let (file, rest) = rest.split_once([',', ':']).ok_or_else(malformed)?;
                let (count, output) = if line.contains(',') && line.find(',') < line.find(':') {
                    let (count, output) = rest.split_once(':').ok_or_else(malformed)?;
                    (count, output)
                } else {
                    ("1", rest)
                };
                ranges.push(SourceRange {
                    real: real.parse().map_err(|_| malformed())?,
                    file: file.parse().map_err(|_| malformed())?,
                    count: count.parse().map_err(|_| malformed())?,
                    output: output.parse().map_err(|_| malformed())?,
                });
            }
            _ => {}
        }
    }
    Ok(ranges)
}

/// Reads and decodes the code of the method `name` with `descriptor`. `None` when the class has
/// no such method with code.
pub fn read_method_code(
    bytes: &[u8],
    name: &str,
    descriptor: &str,
) -> Result<Option<MethodCode>, String> {
    let mut reader = Reader { bytes, position: 0 };
    if reader.u32()? != 0xCAFE_BABE {
        return Err("not a class file".to_owned());
    }
    reader.skip(4)?;
    let pool = reader.constant_pool()?;
    reader.skip(6)?;
    let interfaces = usize::from(reader.u16()?);
    reader.skip(2 * interfaces)?;
    reader.members()?;
    let count = reader.u16()?;
    for _ in 0..count {
        reader.skip(2)?;
        let method_name = pool.utf8(reader.u16()?)?;
        let method_descriptor = pool.utf8(reader.u16()?)?;
        let attributes = reader.u16()?;
        for _ in 0..attributes {
            let attribute = pool.utf8(reader.u16()?)?;
            let length = reader.u32()? as usize;
            let body = reader.take(length)?;
            if attribute == "Code" && method_name == name && method_descriptor == descriptor {
                return code_attribute(body, &pool).map(Some);
            }
        }
    }
    Ok(None)
}

/// Decodes a `Code` attribute: its instructions, and the locals of its `LocalVariableTable`.
fn code_attribute(body: &[u8], pool: &Pool) -> Result<MethodCode, String> {
    let mut reader = Reader {
        bytes: body,
        position: 0,
    };
    reader.skip(4)?;
    let code_length = reader.u32()? as usize;
    let code = reader.take(code_length)?.to_vec();
    if reader.u16()? != 0 {
        return Err("exception handlers are not supported yet".to_owned());
    }
    let mut locals = Vec::new();
    let mut lines = Vec::new();
    let attributes = reader.u16()?;
    for _ in 0..attributes {
        let attribute = pool.utf8(reader.u16()?)?;
        let length = reader.u32()? as usize;
        let table = reader.take(length)?;
        if attribute == "LineNumberTable" {
            let mut table = Reader {
                bytes: table,
                position: 0,
            };
            for _ in 0..table.u16()? {
                let pc = u32::from(table.u16()?);
                let line = u32::from(table.u16()?);
                lines.push((pc, line));
            }
            continue;
        }
        if attribute != "LocalVariableTable" {
            continue;
        }
        let mut table = Reader {
            bytes: table,
            position: 0,
        };
        for _ in 0..table.u16()? {
            let start = table.u16()?;
            let length = table.u16()?;
            let name = pool.utf8(table.u16()?)?;
            let descriptor = pool.utf8(table.u16()?)?;
            let slot = table.u16()?;
            locals.push(LocalVariable {
                name,
                descriptor,
                slot,
                start,
                length,
            });
        }
    }
    Ok(MethodCode {
        instructions: decode(&code, pool)?,
        code_length: code.len() as u32,
        locals,
        lines,
    })
}

fn decode(code: &[u8], pool: &Pool) -> Result<Vec<Instruction>, String> {
    let byte = |at: usize| -> Result<u8, String> {
        code.get(at)
            .copied()
            .ok_or_else(|| format!("truncated instruction at {at}"))
    };
    let short =
        |at: usize| -> Result<u16, String> { Ok(u16::from_be_bytes([byte(at)?, byte(at + 1)?])) };
    let mut instructions = Vec::new();
    let mut pc = 0usize;
    while pc < code.len() {
        let opcode = code[pc];
        let (op, width) = match opcode {
            0x00 | 0x01 | 0x57 | 0x59 | 0x5f | 0xac | 0xb0 | 0xb1 | 0xbe | 0xbf => {
                (Op::Simple(opcode), 1)
            }
            0x02..=0x08 => (Op::PushInt(i32::from(opcode) - 3), 1),
            0x10 => (Op::PushInt(i32::from(byte(pc + 1)? as i8)), 2),
            0x11 => (Op::PushInt(i32::from(short(pc + 1)? as i16)), 3),
            0x12 => {
                let index = u16::from(byte(pc + 1)?);
                (Op::PushString(pool.string(index)?), 2)
            }
            // `ldc_w` of a string constant (`groupingBy`'s `keySelector` check, kotlinc output).
            0x13 => (Op::PushString(pool.string(short(pc + 1)?)?), 3),
            0x15 | 0x19 => (Op::Load(opcode, u16::from(byte(pc + 1)?)), 2),
            0x1a..=0x1d => (Op::Load(0x15, u16::from(opcode - 0x1a)), 1),
            0x2a..=0x2d => (Op::Load(0x19, u16::from(opcode - 0x2a)), 1),
            0x36 | 0x3a => (Op::Store(opcode, u16::from(byte(pc + 1)?)), 2),
            0x3b..=0x3e => (Op::Store(0x36, u16::from(opcode - 0x3b)), 1),
            0x4b..=0x4e => (Op::Store(0x3a, u16::from(opcode - 0x4b)), 1),
            0x84 => (Op::Iinc(u16::from(byte(pc + 1)?), byte(pc + 2)? as i8), 3),
            0x99..=0xa7 | 0xc6 | 0xc7 => {
                let target = pc as i64 + i64::from(short(pc + 1)? as i16);
                (Op::Branch(opcode, target as u32), 3)
            }
            0xb2..=0xb5 => {
                let (owner, name, descriptor) = pool.member(short(pc + 1)?)?;
                (
                    Op::Field(
                        opcode,
                        Member {
                            owner,
                            name,
                            descriptor,
                        },
                    ),
                    3,
                )
            }
            0xb6..=0xb9 => {
                let (owner, name, descriptor) = pool.member(short(pc + 1)?)?;
                let width = if opcode == 0xb9 { 5 } else { 3 };
                (
                    Op::Invoke(
                        opcode,
                        Member {
                            owner,
                            name,
                            descriptor,
                        },
                    ),
                    width,
                )
            }
            0xbb | 0xbd | 0xc0 | 0xc1 => (Op::Type(opcode, pool.class_name(short(pc + 1)?)?), 3),
            other => return Err(format!("opcode 0x{other:02x} is not supported yet")),
        };
        instructions.push(Instruction { pc: pc as u32, op });
        pc += width;
    }
    Ok(instructions)
}

struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], String> {
        let end = self.position + length;
        let slice = self
            .bytes
            .get(self.position..end)
            .ok_or("truncated class file")?;
        self.position = end;
        Ok(slice)
    }

    fn skip(&mut self, length: usize) -> Result<(), String> {
        self.take(length).map(|_| ())
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, String> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> Result<u32, String> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn constant_pool(&mut self) -> Result<Pool<'a>, String> {
        let count = usize::from(self.u16()?);
        let mut entries = vec![Constant::Other];
        while entries.len() < count {
            let tag = self.u8()?;
            match tag {
                1 => {
                    let length = usize::from(self.u16()?);
                    let bytes = self.take(length)?;
                    entries.push(Constant::Utf8(bytes));
                }
                3 => {
                    let bytes = self.take(4)?;
                    let value = i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                    entries.push(Constant::Integer(value));
                }
                4 => {
                    self.skip(4)?;
                    entries.push(Constant::Other);
                }
                5 | 6 => {
                    self.skip(8)?;
                    entries.push(Constant::Other);
                    entries.push(Constant::Other);
                }
                7 => {
                    let name = self.u16()?;
                    entries.push(Constant::Class(name));
                }
                8 => {
                    let text = self.u16()?;
                    entries.push(Constant::Str(text));
                }
                16 | 19 | 20 => {
                    self.skip(2)?;
                    entries.push(Constant::Other);
                }
                9..=11 => {
                    let class = self.u16()?;
                    let name_and_type = self.u16()?;
                    entries.push(Constant::Member {
                        class,
                        name_and_type,
                    });
                }
                12 => {
                    let name = self.u16()?;
                    let descriptor = self.u16()?;
                    entries.push(Constant::NameAndType { name, descriptor });
                }
                17 | 18 => {
                    self.skip(4)?;
                    entries.push(Constant::Other);
                }
                15 => {
                    self.skip(3)?;
                    entries.push(Constant::Other);
                }
                _ => return Err(format!("unknown constant tag {tag}")),
            }
        }
        Ok(Pool(entries))
    }

    /// Skips the fields of a class, which the readers here do not need.
    fn members(&mut self) -> Result<(), String> {
        let count = self.u16()?;
        for _ in 0..count {
            self.skip(6)?;
            let attributes = self.u16()?;
            for _ in 0..attributes {
                self.skip(2)?;
                let length = self.u32()? as usize;
                self.skip(length)?;
            }
        }
        Ok(())
    }

    /// Reads the methods of a class, keeping their names and descriptors and skipping their code.
    fn members_with_names(&mut self, pool: &Pool) -> Result<Vec<MethodInfo>, String> {
        let count = self.u16()?;
        let mut methods = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            let access = self.u16()?;
            let name = pool.utf8(self.u16()?)?;
            let descriptor = pool.utf8(self.u16()?)?;
            let attributes = self.u16()?;
            for _ in 0..attributes {
                self.skip(2)?;
                let length = self.u32()? as usize;
                self.skip(length)?;
            }
            methods.push(MethodInfo {
                access,
                name,
                descriptor,
            });
        }
        Ok(methods)
    }

    fn element(&mut self, pool: &Pool) -> Result<Value, String> {
        let tag = self.u8()?;
        match tag {
            b'I' => match pool.0.get(usize::from(self.u16()?)) {
                Some(Constant::Integer(value)) => Ok(Value::Int(*value)),
                _ => Err("integer element is not an Integer entry".to_owned()),
            },
            b's' => Ok(Value::String(pool.utf8(self.u16()?)?)),
            b'[' => {
                let count = self.u16()?;
                let mut items = Vec::with_capacity(usize::from(count));
                for _ in 0..count {
                    items.push(self.element(pool)?);
                }
                Ok(Value::Array(items))
            }
            b'B' | b'C' | b'D' | b'F' | b'J' | b'S' | b'Z' | b'c' => {
                self.skip(2)?;
                Ok(Value::Other)
            }
            b'e' => {
                self.skip(4)?;
                Ok(Value::Other)
            }
            // A nested annotation: its type and its element-value pairs (JVMS 4.7.16.1).
            b'@' => {
                self.skip(2)?;
                let pairs = self.u16()?;
                for _ in 0..pairs {
                    self.skip(2)?;
                    self.element(pool)?;
                }
                Ok(Value::Other)
            }
            _ => Err(format!(
                "unsupported annotation element tag {}",
                char::from(tag)
            )),
        }
    }
}

fn modified_utf8(bytes: &[u8]) -> String {
    // ASCII is the same in modified UTF-8 and UTF-8, and it is almost every string of a class file.
    if bytes.is_ascii()
        && let Ok(text) = std::str::from_utf8(bytes)
    {
        return text.to_owned();
    }
    let mut text = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        let (code, width) = if byte < 0x80 {
            (u32::from(byte), 1)
        } else if byte & 0xE0 == 0xC0 {
            let second = bytes.get(i + 1).copied().unwrap_or(0);
            (
                ((u32::from(byte) & 0x1F) << 6) | (u32::from(second) & 0x3F),
                2,
            )
        } else {
            let second = bytes.get(i + 1).copied().unwrap_or(0);
            let third = bytes.get(i + 2).copied().unwrap_or(0);
            (
                ((u32::from(byte) & 0x0F) << 12)
                    | ((u32::from(second) & 0x3F) << 6)
                    | (u32::from(third) & 0x3F),
                3,
            )
        };
        text.push(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
        i += width;
    }
    text
}

#[cfg(test)]
mod method_code_tests {
    use super::{Member, Op, read_method_code};

    #[test]
    fn decodes_a_method_with_a_checked_parameter() {
        let bytes = include_bytes!("../../../tests/fixtures/list15e2/expected/MainKt.class");
        let code = read_method_code(bytes, "keep", "(Ljava/util/List;)Ljava/util/List;")
            .expect("a readable class")
            .expect("keep has code");
        let ops: Vec<Op> = code.instructions.iter().map(|i| i.op.clone()).collect();
        assert_eq!(
            ops,
            vec![
                Op::Load(0x19, 0),
                Op::PushString("items".to_owned()),
                Op::Invoke(
                    0xb8,
                    Member {
                        owner: "kotlin/jvm/internal/Intrinsics".to_owned(),
                        name: "checkNotNullParameter".to_owned(),
                        descriptor: "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                    },
                ),
                Op::Load(0x19, 0),
                Op::Simple(0xb0),
            ]
        );
        let names: Vec<&str> = code.locals.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, vec!["items"]);
    }
}

/// A field or method of a Java class, with its generic signature and the annotation types on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaMember {
    pub access: u16,
    pub name: String,
    pub descriptor: String,
    /// The `Signature` attribute: the generic type of a field or method.
    pub signature: Option<String>,
    /// The descriptors of the annotations on the member, visible and invisible.
    pub annotations: Vec<String>,
    /// For a method: the descriptors of the annotations on each parameter.
    pub parameter_annotations: Vec<Vec<String>>,
}

/// An `InnerClasses` entry: a nested class and the class it is declared in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InnerClassEntry {
    pub inner: String,
    pub outer: Option<String>,
    pub simple_name: Option<String>,
    pub access: u16,
}

/// What a compiler needs of a Java class to type calls into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaClass {
    pub access: u16,
    pub name: String,
    pub super_name: Option<String>,
    pub interfaces: Vec<String>,
    /// The class's generic `Signature` attribute.
    pub signature: Option<String>,
    pub fields: Vec<JavaMember>,
    pub methods: Vec<JavaMember>,
    pub inner_classes: Vec<InnerClassEntry>,
    pub metadata: Option<KotlinMetadata>,
}

/// Reads a class file for its Java declarations: supertypes, fields, methods, generic signatures,
/// nested classes and annotations.
pub fn read_java_class(bytes: &[u8]) -> Result<JavaClass, String> {
    let mut reader = Reader { bytes, position: 0 };
    if reader.u32()? != 0xCAFE_BABE {
        return Err("not a class file".to_owned());
    }
    reader.skip(4)?;
    let pool = reader.constant_pool()?;
    let access = reader.u16()?;
    let name = pool.class_name(reader.u16()?)?;
    let super_index = reader.u16()?;
    let super_name = if super_index == 0 {
        None
    } else {
        Some(pool.class_name(super_index)?)
    };
    let interface_count = reader.u16()?;
    let mut interfaces = Vec::with_capacity(usize::from(interface_count));
    for _ in 0..interface_count {
        interfaces.push(pool.class_name(reader.u16()?)?);
    }
    let fields = reader.java_members(&pool)?;
    let methods = reader.java_members(&pool)?;
    let mut class = JavaClass {
        access,
        name,
        super_name,
        interfaces,
        signature: None,
        fields,
        methods,
        inner_classes: Vec::new(),
        metadata: None,
    };
    let attributes = reader.u16()?;
    for _ in 0..attributes {
        let attribute = pool.utf8(reader.u16()?)?;
        let length = reader.u32()? as usize;
        let body = reader.take(length)?;
        match attribute.as_str() {
            "Signature" => {
                let mut body = Reader {
                    bytes: body,
                    position: 0,
                };
                class.signature = Some(pool.utf8(body.u16()?)?);
            }
            "InnerClasses" => {
                let mut body = Reader {
                    bytes: body,
                    position: 0,
                };
                let count = body.u16()?;
                for _ in 0..count {
                    let inner = pool.class_name(body.u16()?)?;
                    let outer_index = body.u16()?;
                    let name_index = body.u16()?;
                    let access = body.u16()?;
                    class.inner_classes.push(InnerClassEntry {
                        inner,
                        outer: if outer_index == 0 {
                            None
                        } else {
                            Some(pool.class_name(outer_index)?)
                        },
                        simple_name: if name_index == 0 {
                            None
                        } else {
                            Some(pool.utf8(name_index)?)
                        },
                        access,
                    });
                }
            }
            "RuntimeVisibleAnnotations" => {
                if let Some(found) = kotlin_metadata_in(body, &pool)? {
                    class.metadata = Some(found);
                }
            }
            _ => {}
        }
    }
    Ok(class)
}

impl Reader<'_> {
    fn java_members(&mut self, pool: &Pool) -> Result<Vec<JavaMember>, String> {
        let count = self.u16()?;
        let mut members = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            let access = self.u16()?;
            let name = pool.utf8(self.u16()?)?;
            let descriptor = pool.utf8(self.u16()?)?;
            let mut member = JavaMember {
                access,
                name,
                descriptor,
                signature: None,
                annotations: Vec::new(),
                parameter_annotations: Vec::new(),
            };
            let attributes = self.u16()?;
            for _ in 0..attributes {
                let attribute = pool.utf8(self.u16()?)?;
                let length = self.u32()? as usize;
                let body = self.take(length)?;
                let mut body = Reader {
                    bytes: body,
                    position: 0,
                };
                match attribute.as_str() {
                    "Signature" => member.signature = Some(pool.utf8(body.u16()?)?),
                    "RuntimeVisibleAnnotations" | "RuntimeInvisibleAnnotations" => {
                        member.annotations.extend(body.annotation_types(pool)?);
                    }
                    "RuntimeVisibleParameterAnnotations"
                    | "RuntimeInvisibleParameterAnnotations" => {
                        let parameters = usize::from(body.u8()?);
                        if member.parameter_annotations.len() < parameters {
                            member.parameter_annotations.resize(parameters, Vec::new());
                        }
                        for index in 0..parameters {
                            let types = body.annotation_types(pool)?;
                            member.parameter_annotations[index].extend(types);
                        }
                    }
                    _ => {}
                }
            }
            members.push(member);
        }
        Ok(members)
    }

    /// The descriptors of a list of annotations, skipping their values.
    fn annotation_types(&mut self, pool: &Pool) -> Result<Vec<String>, String> {
        let count = self.u16()?;
        let mut types = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            types.push(pool.utf8(self.u16()?)?);
            let pairs = self.u16()?;
            for _ in 0..pairs {
                self.u16()?;
                self.element(pool)?;
            }
        }
        Ok(types)
    }
}
