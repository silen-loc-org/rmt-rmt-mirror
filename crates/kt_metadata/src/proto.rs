/// A protobuf message, written in field-number order. Only the wire types the metadata uses are
/// supported: varint (int32) and length-delimited (strings and messages).
#[derive(Default)]
pub(crate) struct Message {
    /// The encoded fields with their numbers, in the order they were added.
    fields: Vec<(u32, Vec<u8>)>,
}

impl Message {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn int32(&mut self, field: u32, value: i32) {
        let mut encoded = tag(field, 0);
        write_varint(&mut encoded, i64::from(value) as u64);
        self.fields.push((field, encoded));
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
        let mut encoded = tag(field, 2);
        write_varint(&mut encoded, value.len() as u64);
        encoded.extend_from_slice(value);
        self.fields.push((field, encoded));
    }

    pub fn message(&mut self, field: u32, message: Message) {
        self.bytes(field, &message.into_bytes());
    }

    /// The fields in field-number order. Fields with the same number keep the order they were added.
    pub fn into_bytes(mut self) -> Vec<u8> {
        self.fields.sort_by_key(|(field, _)| *field);
        self.fields
            .into_iter()
            .flat_map(|(_, encoded)| encoded)
            .collect()
    }
}

fn tag(field: u32, wire_type: u64) -> Vec<u8> {
    let mut out = Vec::new();
    write_varint(&mut out, (u64::from(field) << 3) | wire_type);
    out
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
