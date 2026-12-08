//! DEFLATE decompression (RFC 1951), which the entries of a zip archive use.

const MAX_BITS: usize = 15;

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
/// The order in which the code length code lengths of a dynamic block are stored.
const CODE_LENGTH_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Decompresses a raw DEFLATE stream. `expected` is the uncompressed size from the archive, used
/// only to reserve memory.
pub fn inflate(input: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut reader = BitReader {
        input,
        position: 0,
        bits: 0,
        count: 0,
    };
    let mut output = Vec::with_capacity(expected);
    loop {
        let last = reader.bits(1)? == 1;
        match reader.bits(2)? {
            0 => stored_block(&mut reader, &mut output)?,
            1 => {
                let (literals, distances) = fixed_codes()?;
                compressed_block(&mut reader, &mut output, &literals, &distances)?;
            }
            2 => {
                let (literals, distances) = dynamic_codes(&mut reader)?;
                compressed_block(&mut reader, &mut output, &literals, &distances)?;
            }
            _ => return Err("invalid block type".to_owned()),
        }
        if last {
            return Ok(output);
        }
    }
}

struct BitReader<'a> {
    input: &'a [u8],
    position: usize,
    bits: u64,
    count: u32,
}

impl BitReader<'_> {
    /// Reads `n` bits, least significant first.
    fn bits(&mut self, n: u32) -> Result<u32, String> {
        while self.count < n {
            let byte = *self
                .input
                .get(self.position)
                .ok_or("unexpected end of compressed data")?;
            self.position += 1;
            self.bits |= u64::from(byte) << self.count;
            self.count += 8;
        }
        let value = (self.bits & ((1u64 << n) - 1)) as u32;
        self.bits >>= n;
        self.count -= n;
        Ok(value)
    }

    /// Loads whole bytes into the buffer until it holds at least 56 bits or the input ends.
    fn refill(&mut self) {
        while self.count <= 56 {
            let Some(&byte) = self.input.get(self.position) else {
                return;
            };
            self.position += 1;
            self.bits |= u64::from(byte) << self.count;
            self.count += 8;
        }
    }

    /// Drops the bits left in the current byte, as stored blocks start on a byte boundary. Whole
    /// bytes still in the buffer are given back to the input.
    fn align(&mut self) {
        self.position -= (self.count / 8) as usize;
        self.bits = 0;
        self.count = 0;
    }
}

/// Bits looked up at once by the decoding table; longer codes fall back to the canonical walk.
const FAST_BITS: u32 = 10;

/// A canonical Huffman code: the number of codes of each length and the symbols in code order,
/// plus a table indexed by the next `FAST_BITS` input bits that holds, for each code of at most
/// that length, `symbol << 4 | length` (0 when the code is longer).
struct Huffman {
    counts: [u16; MAX_BITS + 1],
    symbols: Vec<u16>,
    fast: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Result<Self, String> {
        let mut counts = [0u16; MAX_BITS + 1];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        counts[0] = 0;
        let mut offsets = [0u16; MAX_BITS + 2];
        for length in 1..=MAX_BITS {
            offsets[length + 1] = offsets[length] + counts[length];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length != 0 {
                let slot = &mut offsets[usize::from(length)];
                symbols[usize::from(*slot)] = symbol as u16;
                *slot += 1;
            }
        }
        // The first code of each length (RFC 1951, 3.2.2), then each symbol's code in order.
        let mut next = [0u32; MAX_BITS + 2];
        let mut code = 0u32;
        for length in 1..=MAX_BITS {
            code = (code + u32::from(counts[length - 1])) << 1;
            next[length] = code;
        }
        let mut fast = vec![0u16; 1 << FAST_BITS];
        for (symbol, &length) in lengths.iter().enumerate() {
            let length = u32::from(length);
            if length == 0 {
                continue;
            }
            let code = next[length as usize];
            next[length as usize] += 1;
            if length > FAST_BITS {
                continue;
            }
            // The stream holds the code's bits most significant first, so the table is indexed
            // by the reversed code; every value of the remaining high bits maps to the symbol.
            let reversed = code.reverse_bits() >> (32 - length);
            let entry = ((symbol as u16) << 4) | length as u16;
            let mut index = reversed;
            while index < (1 << FAST_BITS) {
                fast[index as usize] = entry;
                index += 1 << length;
            }
        }
        Ok(Self {
            counts,
            symbols,
            fast,
        })
    }

    /// Reads one symbol: through the table for codes of at most `FAST_BITS` bits, otherwise one
    /// bit at a time, as RFC 1951 describes the canonical code.
    fn decode(&self, reader: &mut BitReader<'_>) -> Result<u16, String> {
        if reader.count < FAST_BITS {
            reader.refill();
        }
        let entry = self.fast[(reader.bits & ((1 << FAST_BITS) - 1)) as usize];
        if entry != 0 {
            let length = u32::from(entry & 15);
            if length > reader.count {
                return Err("unexpected end of compressed data".to_owned());
            }
            reader.bits >>= length;
            reader.count -= length;
            return Ok(entry >> 4);
        }
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for length in 1..=MAX_BITS {
            code |= reader.bits(1)? as i32;
            let count = i32::from(self.counts[length]);
            if code - count < first {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("invalid Huffman code".to_owned())
    }
}

fn stored_block(reader: &mut BitReader<'_>, output: &mut Vec<u8>) -> Result<(), String> {
    reader.align();
    let header = reader.input.get(reader.position..reader.position + 4);
    let header = header.ok_or("truncated stored block")?;
    let length = u16::from_le_bytes([header[0], header[1]]);
    let complement = u16::from_le_bytes([header[2], header[3]]);
    if length != !complement {
        return Err("stored block length mismatch".to_owned());
    }
    reader.position += 4;
    let start = reader.position;
    let end = start + usize::from(length);
    let data = reader
        .input
        .get(start..end)
        .ok_or("truncated stored block")?;
    output.extend_from_slice(data);
    reader.position = end;
    Ok(())
}

fn fixed_codes() -> Result<(Huffman, Huffman), String> {
    let mut lengths = [0u8; 288];
    lengths[..144].fill(8);
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    lengths[280..].fill(8);
    Ok((Huffman::new(&lengths)?, Huffman::new(&[5u8; 30])?))
}

fn dynamic_codes(reader: &mut BitReader<'_>) -> Result<(Huffman, Huffman), String> {
    let literal_count = reader.bits(5)? as usize + 257;
    let distance_count = reader.bits(5)? as usize + 1;
    let code_length_count = reader.bits(4)? as usize + 4;
    let mut code_length_lengths = [0u8; 19];
    for &index in &CODE_LENGTH_ORDER[..code_length_count] {
        code_length_lengths[index] = reader.bits(3)? as u8;
    }
    let code_length_code = Huffman::new(&code_length_lengths)?;

    let mut lengths = Vec::with_capacity(literal_count + distance_count);
    while lengths.len() < literal_count + distance_count {
        match code_length_code.decode(reader)? {
            symbol @ 0..=15 => lengths.push(symbol as u8),
            16 => {
                let previous = *lengths.last().ok_or("repeat without a previous length")?;
                let count = 3 + reader.bits(2)? as usize;
                lengths.extend(std::iter::repeat_n(previous, count));
            }
            17 => {
                let count = 3 + reader.bits(3)? as usize;
                lengths.extend(std::iter::repeat_n(0, count));
            }
            _ => {
                let count = 11 + reader.bits(7)? as usize;
                lengths.extend(std::iter::repeat_n(0, count));
            }
        }
    }
    if lengths.len() != literal_count + distance_count {
        return Err("code lengths overflow".to_owned());
    }
    Ok((
        Huffman::new(&lengths[..literal_count])?,
        Huffman::new(&lengths[literal_count..])?,
    ))
}

fn compressed_block(
    reader: &mut BitReader<'_>,
    output: &mut Vec<u8>,
    literals: &Huffman,
    distances: &Huffman,
) -> Result<(), String> {
    loop {
        let symbol = literals.decode(reader)?;
        match symbol {
            0..=255 => output.push(symbol as u8),
            256 => return Ok(()),
            _ => {
                let index = usize::from(symbol - 257);
                if index >= LENGTH_BASE.len() {
                    return Err("invalid length symbol".to_owned());
                }
                let length = usize::from(LENGTH_BASE[index])
                    + reader.bits(u32::from(LENGTH_EXTRA[index]))? as usize;
                let index = usize::from(distances.decode(reader)?);
                if index >= DISTANCE_BASE.len() {
                    return Err("invalid distance symbol".to_owned());
                }
                let distance = usize::from(DISTANCE_BASE[index])
                    + reader.bits(u32::from(DISTANCE_EXTRA[index]))? as usize;
                if distance > output.len() {
                    return Err("distance beyond the output".to_owned());
                }
                let start = output.len() - distance;
                if distance >= length {
                    output.extend_from_within(start..start + length);
                } else {
                    for offset in 0..length {
                        let byte = output[start + offset];
                        output.push(byte);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::inflate;

    /// Raw DEFLATE of "hello hello hello hello\n" as zlib writes it (a fixed Huffman block).
    const FIXED: &[u8] = &[
        0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0x40, 0x27, 0xb9, 0x00,
    ];

    #[test]
    fn fixed_block_with_back_references() {
        let text = inflate(FIXED, 0).unwrap();
        assert_eq!(text, b"hello hello hello hello\n");
    }

    #[test]
    fn dynamic_block() {
        let compressed: &[u8] = &[
            0xa5, 0xd5, 0xcb, 0x11, 0x82, 0x50, 0x0c, 0x40, 0xd1, 0x3d, 0x55, 0xa4, 0x04, 0x92,
            0xf0, 0xb5, 0x1b, 0x3f, 0xa8, 0x28, 0x82, 0xa2, 0x28, 0x5a, 0xbd, 0xa3, 0xbe, 0x06,
            0xde, 0x75, 0x9d, 0xb9, 0xab, 0x33, 0x49, 0xba, 0xb6, 0x6f, 0x24, 0x5d, 0xc8, 0x6d,
            0xdf, 0xc8, 0x65, 0x6a, 0xd7, 0x47, 0x59, 0x8d, 0xc3, 0xa3, 0x97, 0xed, 0x30, 0xcb,
            0x61, 0x3a, 0x9d, 0xaf, 0x32, 0xdc, 0x9b, 0xf1, 0x3b, 0xee, 0x96, 0xaf, 0xa7, 0x6c,
            0x86, 0x9d, 0x24, 0xdd, 0x27, 0xd2, 0xb8, 0x68, 0xfe, 0x55, 0x16, 0x59, 0x85, 0xcc,
            0x63, 0xb3, 0xd0, 0x65, 0xd1, 0x5d, 0x08, 0xf3, 0xf8, 0x30, 0x94, 0x05, 0x28, 0x43,
            0x5a, 0x12, 0x87, 0x0a, 0x39, 0xd4, 0xcc, 0x41, 0x53, 0x08, 0xa1, 0x4a, 0x25, 0xd4,
            0x30, 0x85, 0x3a, 0xb7, 0xd0, 0x0c, 0x2d, 0x45, 0x8e, 0x34, 0xb4, 0x80, 0x1c, 0x25,
            0xe5, 0xa8, 0x30, 0x47, 0x8d, 0x39, 0x2c, 0xe5, 0x1c, 0xa6, 0x84, 0xc3, 0x8c, 0x1d,
            0x29, 0x67, 0x1c, 0x96, 0x41, 0x0e, 0xcb, 0x29, 0x87, 0x15, 0x9c, 0xa3, 0xfc, 0x83,
            0xa3, 0x42, 0x1c, 0x35, 0xe2, 0xf0, 0x14, 0x3e, 0x0d, 0x85, 0x1c, 0x6e, 0x94, 0xc3,
            0x1d, 0x73, 0x78, 0xc6, 0x39, 0x3c, 0x27, 0x1c, 0x5e, 0x30, 0x8e, 0x12, 0x72, 0x54,
            0x94, 0x03, 0x9c, 0x9c, 0xe4, 0x0d,
        ];
        let text: Vec<u8> = (0..40)
            .flat_map(|i| {
                format!(
                    "line {i}: the quick brown fox jumps over the lazy dog {}\n",
                    "x".repeat(i % 7)
                )
                .into_bytes()
            })
            .collect();
        assert_eq!(inflate(compressed, text.len()).unwrap(), text);
    }

    #[test]
    fn stored_block() {
        let stored = [0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c'];
        assert_eq!(inflate(&stored, 3).unwrap(), b"abc");
    }

    #[test]
    fn truncated_input_is_an_error() {
        assert!(inflate(&FIXED[..3], 0).is_err());
    }
}
