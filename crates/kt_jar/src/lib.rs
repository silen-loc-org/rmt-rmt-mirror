//! Reads the entries of a zip archive, such as the kotlin-stdlib jar, in memory. Only what a jar
//! needs is supported: stored and DEFLATE entries, without zip64.

mod inflate;

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use inflate::inflate;

const END_OF_CENTRAL_DIRECTORY: u32 = 0x0605_4b50;
const CENTRAL_DIRECTORY_HEADER: u32 = 0x0201_4b50;
const LOCAL_FILE_HEADER: u32 = 0x0403_4b50;
const METHOD_STORED: u16 = 0;
const METHOD_DEFLATED: u16 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JarError(String);

impl fmt::Display for JarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for JarError {}

fn error(message: impl Into<String>) -> JarError {
    JarError(message.into())
}

struct Entry {
    method: u16,
    compressed_size: usize,
    uncompressed_size: usize,
    local_header: usize,
}

/// A zip archive held in memory, with its entries indexed by name.
pub struct Jar {
    data: Vec<u8>,
    entries: BTreeMap<String, Entry>,
}

impl Jar {
    pub fn open(path: &Path) -> Result<Self, JarError> {
        let data = std::fs::read(path).map_err(|e| error(format!("{}: {e}", path.display())))?;
        Self::from_bytes(data)
    }

    pub fn from_bytes(data: Vec<u8>) -> Result<Self, JarError> {
        let end = find_end_of_central_directory(&data)?;
        let count = usize::from(u16_at(&data, end + 10)?);
        let mut position = u32_at(&data, end + 16)? as usize;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            if u32_at(&data, position)? != CENTRAL_DIRECTORY_HEADER {
                return Err(error("bad central directory header"));
            }
            let method = u16_at(&data, position + 10)?;
            let compressed_size = u32_at(&data, position + 20)? as usize;
            let uncompressed_size = u32_at(&data, position + 24)? as usize;
            let name_length = usize::from(u16_at(&data, position + 28)?);
            let extra_length = usize::from(u16_at(&data, position + 30)?);
            let comment_length = usize::from(u16_at(&data, position + 32)?);
            let local_header = u32_at(&data, position + 42)? as usize;
            let name_bytes = bytes_at(&data, position + 46, name_length)?;
            let name = String::from_utf8(name_bytes.to_vec())
                .map_err(|_| error("entry name is not UTF-8"))?;
            entries.insert(
                name,
                Entry {
                    method,
                    compressed_size,
                    uncompressed_size,
                    local_header,
                },
            );
            position += 46 + name_length + extra_length + comment_length;
        }
        Ok(Self { data, entries })
    }

    /// The names of all entries, in sorted order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    /// The uncompressed bytes of the entry `name`, or `None` if the archive has no such entry.
    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>, JarError> {
        let Some(entry) = self.entries.get(name) else {
            return Ok(None);
        };
        let header = entry.local_header;
        if u32_at(&self.data, header)? != LOCAL_FILE_HEADER {
            return Err(error(format!("bad local header for {name}")));
        }
        let name_length = usize::from(u16_at(&self.data, header + 26)?);
        let extra_length = usize::from(u16_at(&self.data, header + 28)?);
        let start = header + 30 + name_length + extra_length;
        let compressed = bytes_at(&self.data, start, entry.compressed_size)?;
        let bytes = match entry.method {
            METHOD_STORED => compressed.to_vec(),
            METHOD_DEFLATED => inflate(compressed, entry.uncompressed_size)
                .map_err(|e| error(format!("{name}: {e}")))?,
            method => {
                return Err(error(format!(
                    "{name}: unsupported compression method {method}"
                )));
            }
        };
        if bytes.len() != entry.uncompressed_size {
            return Err(error(format!("{name}: size mismatch after decompression")));
        }
        Ok(Some(bytes))
    }
}

fn find_end_of_central_directory(data: &[u8]) -> Result<usize, JarError> {
    // The record is at least 22 bytes long and may be followed by a comment of up to 65535 bytes.
    let lowest = data.len().saturating_sub(22 + 65535);
    (lowest..=data.len().saturating_sub(22))
        .rev()
        .find(|&position| u32_at(data, position).ok() == Some(END_OF_CENTRAL_DIRECTORY))
        .ok_or_else(|| error("not a zip archive"))
}

fn bytes_at(data: &[u8], position: usize, length: usize) -> Result<&[u8], JarError> {
    data.get(position..position + length)
        .ok_or_else(|| error("truncated zip archive"))
}

fn u16_at(data: &[u8], position: usize) -> Result<u16, JarError> {
    let bytes = bytes_at(data, position, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn u32_at(data: &[u8], position: usize) -> Result<u32, JarError> {
    let bytes = bytes_at(data, position, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

#[cfg(test)]
mod tests {
    use super::Jar;

    /// A zip archive with one stored entry `a.txt` containing "abc", laid out as PKZIP specifies.
    fn stored_archive() -> Vec<u8> {
        let name = b"a.txt";
        let body = b"abc";
        let mut out = Vec::new();
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&[0; 2 + 2 + 2 + 2]);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(body);
        let central = out.len();
        out.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&[0; 2 + 2 + 2 + 2]);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&[0; 2 + 2 + 2 + 2]);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(name);
        let central_size = out.len() - central;
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&[0; 2 + 2]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&(central_size as u32).to_le_bytes());
        out.extend_from_slice(&(central as u32).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn reads_a_stored_entry() {
        let jar = Jar::from_bytes(stored_archive()).unwrap();
        assert_eq!(jar.names().collect::<Vec<_>>(), vec!["a.txt"]);
        assert_eq!(jar.read("a.txt").unwrap(), Some(b"abc".to_vec()));
        assert_eq!(jar.read("missing").unwrap(), None);
    }

    #[test]
    fn rejects_bytes_that_are_not_an_archive() {
        assert!(Jar::from_bytes(b"not a zip".to_vec()).is_err());
    }
}
