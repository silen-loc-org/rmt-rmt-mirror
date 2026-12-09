//! A growable byte buffer with the big-endian writers of class files.
//!
//! ASM: org/objectweb/asm/ByteVector.java (ASM 9.6).

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ByteVector {
    pub data: Vec<u8>,
}

impl ByteVector {
    pub fn new() -> Self {
        ByteVector { data: Vec::new() }
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn put_u8(&mut self, value: u8) -> &mut Self {
        self.data.push(value);
        self
    }

    /// `putByte`: the low 8 bits of `value`.
    pub fn put_byte(&mut self, value: i32) -> &mut Self {
        self.data.push(value as u8);
        self
    }

    /// `putShort`: the low 16 bits of `value`, big-endian.
    pub fn put_short(&mut self, value: i32) -> &mut Self {
        self.data.push((value >> 8) as u8);
        self.data.push(value as u8);
        self
    }

    pub fn put_int(&mut self, value: i32) -> &mut Self {
        self.data.extend_from_slice(&value.to_be_bytes());
        self
    }

    pub fn put_long(&mut self, value: i64) -> &mut Self {
        self.data.extend_from_slice(&value.to_be_bytes());
        self
    }

    /// `put11`: two bytes.
    pub fn put11(&mut self, byte1: i32, byte2: i32) -> &mut Self {
        self.put_byte(byte1).put_byte(byte2)
    }

    /// `put12`: a byte and a short.
    pub fn put12(&mut self, byte: i32, short: i32) -> &mut Self {
        self.put_byte(byte).put_short(short)
    }

    /// `put112`: two bytes and a short.
    pub fn put112(&mut self, byte1: i32, byte2: i32, short: i32) -> &mut Self {
        self.put_byte(byte1).put_byte(byte2).put_short(short)
    }

    /// `put122`: a byte and two shorts.
    pub fn put122(&mut self, byte: i32, short1: i32, short2: i32) -> &mut Self {
        self.put_byte(byte).put_short(short1).put_short(short2)
    }

    pub fn put_bytes(&mut self, bytes: &[u8]) -> &mut Self {
        self.data.extend_from_slice(bytes);
        self
    }

    /// `putUTF8`: the length in bytes and the modified UTF-8 of the string's UTF-16 units. A
    /// string longer than 65535 bytes does not fit its `u2` length and is an error (row 15r44c7d).
    pub fn put_utf8(&mut self, value: &str) -> Result<&mut Self, String> {
        let encoded = modified_utf8(value);
        let length = u16::try_from(encoded.len()).map_err(|_| {
            format!(
                "a string of {} bytes in modified UTF-8 is over the limit of 65535 bytes",
                encoded.len()
            )
        })?;
        self.data.extend_from_slice(&length.to_be_bytes());
        Ok(self.put_bytes(&encoded))
    }
}

/// The modified UTF-8 of a string as the JVM stores it: each UTF-16 unit on its own, `0` on two
/// bytes (`ByteVector.encodeUtf8`).
pub fn modified_utf8(value: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    for unit in value.encode_utf16() {
        let unit = u32::from(unit);
        if (0x0001..=0x007F).contains(&unit) {
            out.push(unit as u8);
        } else if unit <= 0x07FF {
            out.push((0xC0 | ((unit >> 6) & 0x1F)) as u8);
            out.push((0x80 | (unit & 0x3F)) as u8);
        } else {
            out.push((0xE0 | ((unit >> 12) & 0xF)) as u8);
            out.push((0x80 | ((unit >> 6) & 0x3F)) as u8);
            out.push((0x80 | (unit & 0x3F)) as u8);
        }
    }
    out
}

/// The Java `String.hashCode` of a string (over its UTF-16 units).
pub fn java_hash(value: &str) -> i32 {
    let mut hash: i32 = 0;
    for unit in value.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    hash
}
