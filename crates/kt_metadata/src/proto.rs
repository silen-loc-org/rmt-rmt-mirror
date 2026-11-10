/// A protobuf message, written in field-number order. Only the wire types the metadata uses are
/// supported: varint (int32) and length-delimited (strings and messages).
#[derive(Default)]
pub(crate) struct Message {
    bytes: Vec<u8>,
}

impl Message {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn int32(&mut self, field: u32, value: i32) {
        self.tag(field, 0);
        write_varint(&mut self.bytes, i64::from(value) as u64);
    }

    /// A packed repeated int32 field.
    pub fn packed_int32s(&mut self, field: u32, values: &[i32]) {
        let mut packed = Vec::new();
        for value in values {
            write_varint(&mut packed, i64::from(*value) as u64);
        }
        self.bytes(field, &packed);
    }

    pub fn bytes(&mut self, field: u32, value: &[u8]) {
        self.tag(field, 2);
        write_varint(&mut self.bytes, value.len() as u64);
        self.bytes.extend_from_slice(value);
    }

    pub fn message(&mut self, field: u32, message: Message) {
        self.bytes(field, &message.bytes);
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    fn tag(&mut self, field: u32, wire_type: u64) {
        write_varint(&mut self.bytes, (u64::from(field) << 3) | wire_type);
    }
}

fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

/// A message written with its length first, like protobuf's `writeDelimitedTo`.
pub(crate) fn delimited(message: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(message.len() + 5);
    write_varint(&mut out, message.len() as u64);
    out.extend_from_slice(message);
    out
}

#[cfg(test)]
mod tests {
    use super::{Message, delimited};

    #[test]
    fn int32_and_nested_messages() {
        let mut inner = Message::new();
        inner.int32(6, 1);
        let mut outer = Message::new();
        outer.message(3, inner);
        assert_eq!(outer.into_bytes(), vec![0x1a, 0x02, 0x30, 0x01]);
    }

    #[test]
    fn delimited_prefixes_the_length() {
        assert_eq!(delimited(&[1, 2, 3]), vec![3, 1, 2, 3]);
    }
}
