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

enum Constant {
    Utf8(String),
    Integer(i32),
    Class(u16),
    Other,
}

struct Pool(Vec<Constant>);

impl Pool {
    fn utf8(&self, index: u16) -> Result<String, String> {
        match self.0.get(usize::from(index)) {
            Some(Constant::Utf8(text)) => Ok(text.clone()),
            _ => Err(format!("constant {index} is not a Utf8 entry")),
        }
    }

    fn class_name(&self, index: u16) -> Result<String, String> {
        match self.0.get(usize::from(index)) {
            Some(Constant::Class(name)) => self.utf8(*name),
            _ => Err(format!("constant {index} is not a Class entry")),
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl Reader<'_> {
    fn take(&mut self, length: usize) -> Result<&[u8], String> {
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

    fn constant_pool(&mut self) -> Result<Pool, String> {
        let count = usize::from(self.u16()?);
        let mut entries = vec![Constant::Other];
        while entries.len() < count {
            let tag = self.u8()?;
            match tag {
                1 => {
                    let length = usize::from(self.u16()?);
                    let bytes = self.take(length)?;
                    entries.push(Constant::Utf8(modified_utf8(bytes)));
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
                8 | 16 | 19 | 20 => {
                    self.skip(2)?;
                    entries.push(Constant::Other);
                }
                9..=12 | 17 | 18 => {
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
            _ => Err(format!(
                "unsupported annotation element tag {}",
                char::from(tag)
            )),
        }
    }
}

fn modified_utf8(bytes: &[u8]) -> String {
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
