//! Reads the metadata of a Kotlin library: the functions of a file facade or a multifile part.

use crate::string_table::PREDEFINED_STRINGS;

// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/deserialization/BitEncoding.java:decodeBytes

/// Reads the bytes of `d1`, which are one char per byte in UTF-8 mode. The leading `\0` marks the
/// mode and is not data.
pub fn decode_bytes(strings: &[String]) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    for (index, string) in strings.iter().enumerate() {
        for (position, character) in string.chars().enumerate() {
            if index == 0 && position == 0 && character == '\0' {
                continue;
            }
            bytes.push(u8::try_from(u32::from(character)).map_err(|_| "metadata char above 255")?);
        }
    }
    Ok(bytes)
}

/// A protobuf field value: a varint or a length-delimited payload.
#[derive(Clone, Copy)]
pub(crate) enum Value<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
}

pub(crate) fn fields(bytes: &[u8]) -> Result<Vec<(u32, Value<'_>)>, String> {
    let mut out = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        let key = varint(bytes, &mut position)?;
        let number = u32::try_from(key >> 3).map_err(|_| "field number too large")?;
        match key & 7 {
            0 => out.push((number, Value::Varint(varint(bytes, &mut position)?))),
            2 => {
                let length =
                    usize::try_from(varint(bytes, &mut position)?).map_err(|_| "field too long")?;
                let end = position
                    .checked_add(length)
                    .filter(|&end| end <= bytes.len())
                    .ok_or("truncated protobuf field")?;
                out.push((number, Value::Bytes(&bytes[position..end])));
                position = end;
            }
            wire => return Err(format!("unsupported protobuf wire type {wire}")),
        }
    }
    Ok(out)
}

pub(crate) fn varint(bytes: &[u8], position: &mut usize) -> Result<u64, String> {
    let mut value = 0u64;
    let mut shift = 0;
    loop {
        let byte = *bytes.get(*position).ok_or("truncated varint")?;
        *position += 1;
        if shift >= 64 {
            return Err("varint too long".to_owned());
        }
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
        shift += 7;
    }
}

pub(crate) fn int(value: Value<'_>) -> Result<i64, String> {
    match value {
        Value::Varint(value) => Ok(value as i64),
        Value::Bytes(_) => Err("expected a varint field".to_owned()),
    }
}

pub(crate) fn message(value: Value<'_>) -> Result<&[u8], String> {
    match value {
        Value::Bytes(bytes) => Ok(bytes),
        Value::Varint(_) => Err("expected a message field".to_owned()),
    }
}

// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/deserialization/JvmNameResolverBase.kt

const RECORD_RANGE: u32 = 1;
const RECORD_PREDEFINED_INDEX: u32 = 2;
const RECORD_OPERATION: u32 = 3;
const RECORD_SUBSTRING_INDEX: u32 = 4;
const RECORD_REPLACE_CHAR: u32 = 5;
const RECORD_STRING: u32 = 6;
const OPERATION_INTERNAL_TO_CLASS_ID: i64 = 1;
const OPERATION_DESC_TO_CLASS_ID: i64 = 2;

/// The values of a repeated int field, packed or not.
fn packed_varints(value: Value<'_>) -> Result<Vec<i64>, String> {
    match value {
        Value::Varint(single) => Ok(vec![single as i64]),
        Value::Bytes(bytes) => {
            let mut out = Vec::new();
            let mut position = 0;
            while position < bytes.len() {
                out.push(varint(bytes, &mut position)? as i64);
            }
            Ok(out)
        }
    }
}

/// Reads the string table at the start of the decoded `d1` bytes and returns the strings with the
/// position where the protobuf message begins.
pub fn read_string_table(data: &[u8], data2: &[String]) -> Result<(Vec<String>, usize), String> {
    let mut position = 0;
    let length = usize::try_from(varint(data, &mut position)?).map_err(|_| "bad table length")?;
    let end = position
        .checked_add(length)
        .filter(|&end| end <= data.len())
        .ok_or("truncated string table")?;
    let mut strings = Vec::new();
    for (number, value) in fields(&data[position..end])? {
        // `local_name` (field 5) marks which strings name local classes; it adds no strings.
        if number == 5 {
            continue;
        }
        if number != 1 {
            return Err(format!("unexpected string table field {number}"));
        }
        let mut range = 1i64;
        let mut predefined = None;
        let mut operation = 0i64;
        let mut text = None;
        let mut substring: Vec<i64> = Vec::new();
        let mut replace: Vec<i64> = Vec::new();
        for (field, value) in fields(message(value)?)? {
            match field {
                RECORD_RANGE => range = int(value)?,
                RECORD_PREDEFINED_INDEX => predefined = Some(int(value)?),
                RECORD_OPERATION => operation = int(value)?,
                RECORD_SUBSTRING_INDEX => substring.extend(packed_varints(value)?),
                RECORD_REPLACE_CHAR => replace.extend(packed_varints(value)?),
                RECORD_STRING => {
                    text = Some(
                        String::from_utf8(message(value)?.to_vec())
                            .map_err(|_| "string is not UTF-8")?,
                    )
                }
                _ => {}
            }
        }
        for _ in 0..range {
            let index = strings.len();
            let mut string = match (predefined, &text) {
                (_, Some(text)) => text.clone(),
                (Some(predefined), None) => {
                    let name = usize::try_from(predefined)
                        .ok()
                        .and_then(|i| PREDEFINED_STRINGS.get(i));
                    name.ok_or("predefined string index out of range")?
                        .to_string()
                }
                (None, None) => data2
                    .get(index)
                    .ok_or("string table is longer than d2")?
                    .clone(),
            };
            if let [begin, end, ..] = substring[..]
                && 0 <= begin
                && begin <= end
                && let Ok(end) = usize::try_from(end)
                && end <= string.chars().count()
            {
                let begin = usize::try_from(begin).expect("checked above");
                string = string.chars().skip(begin).take(end - begin).collect();
            }
            if let [from, to, ..] = replace[..]
                && let (Some(from), Some(to)) = (
                    u32::try_from(from).ok().and_then(char::from_u32),
                    u32::try_from(to).ok().and_then(char::from_u32),
                )
            {
                string = string.replace(from, &to.to_string());
            }
            match operation {
                OPERATION_INTERNAL_TO_CLASS_ID => string = string.replace('$', "."),
                OPERATION_DESC_TO_CLASS_ID => {
                    let length = string.chars().count();
                    if length >= 2 {
                        string = string.chars().skip(1).take(length - 2).collect();
                    }
                    string = string.replace('$', ".");
                }
                _ => {}
            }
            strings.push(string);
        }
    }
    Ok((strings, end))
}

/// A class type in a signature. `class_name` is the JVM internal name, such as `kotlin/String`;
/// it is `None` for a type parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type {
    pub class_name: Option<String>,
    pub nullable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub ty: Type,
    /// The `flags` of the value parameter, which record whether it has a default value.
    pub flags: i64,
    /// The element type of a `vararg` parameter, whose `ty` is absent. `None` for other parameters.
    pub vararg: Option<Type>,
}

/// A top-level function of a library file facade or part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageFunction {
    pub name: String,
    pub receiver: Option<Type>,
    pub parameters: Vec<Parameter>,
    pub return_type: Type,
    pub flags: i64,
}

/// The default flags of a function: public and final.
pub const DEFAULT_FUNCTION_FLAGS: i64 = 6;
/// The inline bit of the flags of a function. Calls to an inline function are expanded in the
/// caller, so a call to one cannot be an ordinary `invokestatic`. Derived from the flags of the
/// stdlib's functions: `substring` and `uppercase` have it, and `repeat` and `isBlank` do not.
pub const FUNCTION_FLAG_INLINE: i64 = 1 << 10;
/// The flag of a value parameter that declares a default value. Calls that leave such a parameter
/// out go to the function's `$default` method, with a bitmask of the omitted parameters.
pub const PARAMETER_DECLARES_DEFAULT: i64 = 2;

/// Reads the functions of a `Package` message from the `d1` and `d2` strings of a file facade or
/// multifile part.
pub fn read_package_functions(
    data1: &[String],
    data2: &[String],
) -> Result<Vec<PackageFunction>, String> {
    let data = decode_bytes(data1)?;
    let (strings, start) = read_string_table(&data, data2)?;
    let mut functions = Vec::new();
    for (number, value) in fields(&data[start..])? {
        if number == 3 {
            functions.push(read_function(message(value)?, &strings)?);
        }
    }
    Ok(functions)
}

fn string_at(strings: &[String], index: i64) -> Result<String, String> {
    usize::try_from(index)
        .ok()
        .and_then(|index| strings.get(index))
        .cloned()
        .ok_or_else(|| format!("string index {index} out of range"))
}

fn read_type(bytes: &[u8], strings: &[String]) -> Result<Type, String> {
    let mut ty = Type {
        class_name: None,
        nullable: false,
    };
    for (number, value) in fields(bytes)? {
        match number {
            3 => ty.nullable = int(value)? != 0,
            6 => ty.class_name = Some(string_at(strings, int(value)?)?),
            _ => {}
        }
    }
    Ok(ty)
}

fn read_function(bytes: &[u8], strings: &[String]) -> Result<PackageFunction, String> {
    let mut function = PackageFunction {
        name: String::new(),
        receiver: None,
        parameters: Vec::new(),
        return_type: Type {
            class_name: None,
            nullable: false,
        },
        flags: DEFAULT_FUNCTION_FLAGS,
    };
    for (number, value) in fields(bytes)? {
        match number {
            2 => function.name = string_at(strings, int(value)?)?,
            3 => function.return_type = read_type(message(value)?, strings)?,
            5 => function.receiver = Some(read_type(message(value)?, strings)?),
            6 => function
                .parameters
                .push(read_parameter(message(value)?, strings)?),
            9 => function.flags = int(value)?,
            _ => {}
        }
    }
    Ok(function)
}

fn read_parameter(bytes: &[u8], strings: &[String]) -> Result<Parameter, String> {
    let mut parameter = Parameter {
        name: String::new(),
        ty: Type {
            class_name: None,
            nullable: false,
        },
        flags: 0,
        vararg: None,
    };
    for (number, value) in fields(bytes)? {
        match number {
            1 => parameter.flags = int(value)?,
            2 => parameter.name = string_at(strings, int(value)?)?,
            3 => parameter.ty = read_type(message(value)?, strings)?,
            5 => parameter.vararg = Some(read_type(message(value)?, strings)?),
            _ => {}
        }
    }
    Ok(parameter)
}

/// A class declared in a `.kotlin_builtins` file: its package and its name inside the package, both
/// dot-separated (`kotlin.collections` and `Map.Entry`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltinClass {
    pub package: String,
    pub relative_name: String,
}

const QUALIFIED_NAME_KIND_CLASS: i64 = 0;

/// What a `.kotlin_builtins` file declares: its classes, and the names of its package's top-level
/// functions and properties.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Builtins {
    pub classes: Vec<BuiltinClass>,
    pub callables: Vec<String>,
}

/// A `.kotlin_builtins` file: a version header (a big-endian int count, then that many ints) and a
/// `PackageFragment`.
// Kotlin: core/metadata/src/org/jetbrains/kotlin/metadata/builtins/BuiltInsBinaryVersion.kt:readFrom
pub fn read_builtins(bytes: &[u8]) -> Result<Builtins, String> {
    let read_int = |at: usize| -> Result<usize, String> {
        let raw: [u8; 4] = bytes
            .get(at..at + 4)
            .and_then(|slice| slice.try_into().ok())
            .ok_or("truncated builtins header")?;
        usize::try_from(u32::from_be_bytes(raw)).map_err(|_| "builtins header too large".to_owned())
    };
    let count = read_int(0)?;
    let start = 4 + 4 * count;
    let fragment = bytes.get(start..).ok_or("truncated builtins header")?;
    let mut strings = Vec::new();
    // Each qualified name: parent index (-1 for none), short name index, and whether it is a class.
    let mut names: Vec<(i64, usize, bool)> = Vec::new();
    let mut class_names = Vec::new();
    let mut callable_names = Vec::new();
    for (number, value) in fields(fragment)? {
        match number {
            1 => {
                for (field, string) in fields(message(value)?)? {
                    if field == 1 {
                        let bytes = message(string)?;
                        strings.push(String::from_utf8(bytes.to_vec()).map_err(|e| e.to_string())?);
                    }
                }
            }
            2 => {
                for (field, entry) in fields(message(value)?)? {
                    if field != 1 {
                        continue;
                    }
                    let mut parent = -1;
                    let mut short_name = 0;
                    let mut class = false;
                    for (field, value) in fields(message(entry)?)? {
                        match field {
                            1 => parent = int(value)?,
                            2 => {
                                short_name =
                                    usize::try_from(int(value)?).map_err(|e| e.to_string())?
                            }
                            3 => class = int(value)? == QUALIFIED_NAME_KIND_CLASS,
                            _ => {}
                        }
                    }
                    names.push((parent, short_name, class));
                }
            }
            3 => {
                for (field, member) in fields(message(value)?)? {
                    if field == 3 || field == 4 {
                        for (field, value) in fields(message(member)?)? {
                            if field == 2 {
                                callable_names
                                    .push(usize::try_from(int(value)?).map_err(|e| e.to_string())?);
                            }
                        }
                    }
                }
            }
            4 => {
                for (field, value) in fields(message(value)?)? {
                    if field == 3 {
                        class_names.push(usize::try_from(int(value)?).map_err(|e| e.to_string())?);
                    }
                }
            }
            _ => {}
        }
    }
    let callables = callable_names
        .into_iter()
        .map(|index| {
            strings
                .get(index)
                .cloned()
                .ok_or("string index out of range")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut classes = Vec::with_capacity(class_names.len());
    for index in class_names {
        let mut package = Vec::new();
        let mut relative = Vec::new();
        let mut current = i64::try_from(index).map_err(|e| e.to_string())?;
        while current >= 0 {
            let (parent, short_name, class) = *usize::try_from(current)
                .ok()
                .and_then(|at| names.get(at))
                .ok_or("qualified name index out of range")?;
            let name = strings
                .get(short_name)
                .cloned()
                .ok_or("string index out of range")?;
            if class {
                relative.push(name);
            } else {
                package.push(name);
            }
            current = parent;
        }
        package.reverse();
        relative.reverse();
        classes.push(BuiltinClass {
            package: package.join("."),
            relative_name: relative.join("."),
        });
    }
    Ok(Builtins { classes, callables })
}

/// The names a file facade or multifile part declares in its package metadata.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PackageMemberNames {
    /// Functions (`Package.function`, field 3) and properties (`Package.property`, field 4).
    pub callables: Vec<String>,
    /// Typealiases (`Package.type_alias`, field 5).
    pub typealiases: Vec<String>,
}

/// The member names of the package metadata of a file facade or multifile part; each member's name
/// is its field 2.
pub fn read_package_member_names(
    data1: &[String],
    data2: &[String],
) -> Result<PackageMemberNames, String> {
    let data = decode_bytes(data1)?;
    let (strings, start) = read_string_table(&data, data2)?;
    let mut names = PackageMemberNames::default();
    for (number, value) in fields(&data[start..])? {
        let list = match number {
            3 | 4 => &mut names.callables,
            5 => &mut names.typealiases,
            _ => continue,
        };
        for (field, value) in fields(message(value)?)? {
            if field == 2 {
                list.push(string_at(&strings, int(value)?)?);
            }
        }
    }
    Ok(names)
}

/// The facade and multifile-part classes of each package, from a `.kotlin_module` file: the Kotlin
/// package (dot-separated) and the JVM internal names of its classes.
// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/deserialization/ModuleMapping.kt:loadModuleMapping
pub fn read_module_package_parts(bytes: &[u8]) -> Result<Vec<(String, Vec<String>)>, String> {
    let read_int = |at: usize| -> Result<usize, String> {
        let raw: [u8; 4] = bytes
            .get(at..at + 4)
            .and_then(|slice| slice.try_into().ok())
            .ok_or("truncated module header")?;
        usize::try_from(u32::from_be_bytes(raw)).map_err(|_| "module header too large".to_owned())
    };
    let count = read_int(0)?;
    let mut version = Vec::with_capacity(count);
    for index in 0..count {
        version.push(read_int(4 + 4 * index)?);
    }
    let mut start = 4 + 4 * count;
    // Since Kotlin 1.4 an int of flags follows the version.
    if version.first().copied().unwrap_or(0) > 1 || version.get(1).copied().unwrap_or(0) >= 4 {
        start += 4;
    }
    let module = bytes.get(start..).ok_or("truncated module header")?;
    let mut jvm_packages = Vec::new();
    let mut entries = Vec::new();
    for (number, value) in fields(module)? {
        match number {
            1 => entries.push(message(value)?),
            3 => jvm_packages
                .push(String::from_utf8(message(value)?.to_vec()).map_err(|e| e.to_string())?),
            _ => {}
        }
    }
    let text = |value: Value<'_>| -> Result<String, String> {
        String::from_utf8(message(value)?.to_vec()).map_err(|e| e.to_string())
    };
    let mut packages = Vec::new();
    for entry in entries {
        let mut package = String::new();
        let mut parts = Vec::new();
        let mut moved = Vec::new();
        let mut moved_packages: Vec<usize> = Vec::new();
        for (field, value) in fields(entry)? {
            match field {
                1 => package = text(value)?,
                2 => parts.push(text(value)?),
                5 => moved.push(text(value)?),
                6 => {
                    for (_, id) in packed_ints(message(value)?)? {
                        moved_packages.push(id);
                    }
                }
                _ => {}
            }
        }
        let prefix = package.replace('.', "/");
        let mut classes: Vec<String> = parts
            .into_iter()
            .map(|part| {
                if prefix.is_empty() {
                    part
                } else {
                    format!("{prefix}/{part}")
                }
            })
            .collect();
        for (index, part) in moved.into_iter().enumerate() {
            let Some(id) = moved_packages.get(index).or(moved_packages.last()).copied() else {
                continue;
            };
            let Some(jvm_package) = jvm_packages.get(id) else {
                continue;
            };
            classes.push(format!("{}/{part}", jvm_package.replace('.', "/")));
        }
        packages.push((package, classes));
    }
    Ok(packages)
}

/// The varints of a packed repeated field, with their positions.
fn packed_ints(bytes: &[u8]) -> Result<Vec<(usize, usize)>, String> {
    let mut out = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        let at = position;
        let value = varint(bytes, &mut position)?;
        out.push((at, usize::try_from(value).map_err(|e| e.to_string())?));
    }
    Ok(out)
}
