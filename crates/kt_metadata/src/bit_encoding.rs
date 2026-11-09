// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/deserialization/BitEncoding.java:encodeBytes
// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/deserialization/utfEncoding.kt:bytesToStrings

/// Largest UTF-8 constant the JVM accepts, in bytes (JVMS 4.4.7).
const MAX_UTF8_INFO_LENGTH: usize = 65535;

/// First character of a UTF-8 mode string array. It tells the reader the bytes are stored as-is.
const UTF8_MODE_MARKER: char = '\0';

/// Packs serialized metadata into strings for `kotlin.Metadata`. Each string stays within the
/// JVM's constant length limit. Only the UTF-8 mode is implemented; it is the default in Kotlin 2.4.
pub fn encode_bytes(data: &[u8]) -> Vec<String> {
    let mut strings = Vec::new();
    let mut buffer = String::new();
    buffer.push(UTF8_MODE_MARKER);
    let mut bytes_in_buffer = 2;
    for &byte in data {
        buffer.push(char::from(byte));
        bytes_in_buffer += if (1..=127).contains(&byte) { 1 } else { 2 };
        if bytes_in_buffer >= MAX_UTF8_INFO_LENGTH - 1 {
            strings.push(std::mem::take(&mut buffer));
            bytes_in_buffer = 0;
        }
    }
    if !buffer.is_empty() {
        strings.push(buffer);
    }
    strings
}

#[cfg(test)]
mod tests {
    use super::encode_bytes;

    #[test]
    fn small_payload_is_one_string_with_marker() {
        let strings = encode_bytes(&[6, 0, 10]);
        assert_eq!(strings.len(), 1);
        let chars: Vec<u32> = strings[0].chars().map(u32::from).collect();
        assert_eq!(chars, vec![0, 6, 0, 10]);
    }

    #[test]
    fn long_payload_is_split_before_the_constant_limit() {
        let strings = encode_bytes(&vec![200; 70_000]);
        assert!(strings.len() > 1);
        for string in &strings {
            let length: usize = string
                .chars()
                .map(|c| {
                    if (1..=127).contains(&(c as u32)) {
                        1
                    } else {
                        2
                    }
                })
                .sum();
            assert!(length <= 65535);
        }
    }
}
