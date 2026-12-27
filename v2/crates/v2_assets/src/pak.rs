//! Self-written binary archive format `V2PK\x01` with per-entry CRC-32 integrity checks.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

const MAGIC: &[u8; 5] = b"V2PK\x01";

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

#[derive(Clone, Debug, Default)]
pub struct PakWriter {
    entries: BTreeMap<String, Vec<u8>>,
}

impl PakWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_bytes(&mut self, path: impl Into<String>, data: Vec<u8>) {
        self.entries.insert(path.into(), data);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn write_to_vec(&self) -> Vec<u8> {
        let mut table_bytes = Vec::new();
        let mut payload = Vec::new();
        for (path, data) in &self.entries {
            let pb = path.as_bytes();
            let offset = payload.len() as u64;
            let len = data.len() as u64;
            let crc = crc32(data);
            table_bytes.extend_from_slice(&(pb.len() as u32).to_le_bytes());
            table_bytes.extend_from_slice(pb);
            table_bytes.extend_from_slice(&offset.to_le_bytes());
            table_bytes.extend_from_slice(&len.to_le_bytes());
            table_bytes.extend_from_slice(&crc.to_le_bytes());
            payload.extend_from_slice(data);
        }

        let mut out = Vec::with_capacity(MAGIC.len() + 12 + table_bytes.len() + payload.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        out.extend_from_slice(&(table_bytes.len() as u64).to_le_bytes());
        out.extend_from_slice(&table_bytes);
        out.extend_from_slice(&payload);
        out
    }

    pub fn write_to_file(&self, path: impl AsRef<Path>) -> Result<(), String> {
        if let Some(parent) = path.as_ref().parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        replace_file(path.as_ref(), &self.write_to_vec())
    }
}

/// Writes a file so that a failure on the way leaves the old one as it was.
pub fn replace_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut name = path.file_name().ok_or("not a file name")?.to_os_string();
    name.push(".tmp");
    let fresh = path.with_file_name(name);
    let done = std::fs::File::create(&fresh)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()))
        .and_then(|()| std::fs::rename(&fresh, path));
    done.map_err(|e| {
        let _ = std::fs::remove_file(&fresh);
        e.to_string()
    })
}

#[derive(Clone, Debug)]
struct PakEntry {
    offset: usize,
    len: usize,
    crc: u32,
}

#[derive(Clone, Debug)]
pub struct PakReader {
    data: Vec<u8>,
    payload_start: usize,
    entries: BTreeMap<String, PakEntry>,
}

impl PakReader {
    pub fn from_bytes(data: Vec<u8>) -> Result<Self, String> {
        if data.len() < MAGIC.len() + 12 || &data[..5] != MAGIC {
            return Err("invalid V2PK header".into());
        }
        let count = u32::from_le_bytes(data[5..9].try_into().unwrap()) as usize;
        let table_len = u64::from_le_bytes(data[9..17].try_into().unwrap()) as usize;
        let table_start = 17usize;
        let payload_start = table_start
            .checked_add(table_len)
            .ok_or_else(|| "V2PK table length overflow".to_string())?;
        if payload_start > data.len() {
            return Err("truncated V2PK entry table".into());
        }

        let mut pos = table_start;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            if pos + 4 > payload_start {
                return Err("truncated V2PK path length".into());
            }
            let plen = u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
            pos += 4;
            if pos + plen + 20 > payload_start {
                return Err("truncated V2PK entry".into());
            }
            let path = std::str::from_utf8(&data[pos..pos + plen])
                .map_err(|e| format!("invalid UTF-8 path in V2PK: {e}"))?
                .to_string();
            pos += plen;
            let offset = u64::from_le_bytes(data[pos..pos + 8].try_into().unwrap()) as usize;
            let len = u64::from_le_bytes(data[pos + 8..pos + 16].try_into().unwrap()) as usize;
            let crc = u32::from_le_bytes(data[pos + 16..pos + 20].try_into().unwrap());
            pos += 20;
            let end = payload_start
                .checked_add(offset)
                .and_then(|s| s.checked_add(len))
                .ok_or_else(|| "V2PK entry offset overflow".to_string())?;
            if end > data.len() {
                return Err(format!("truncated V2PK payload for `{path}`"));
            }
            entries.insert(path, PakEntry { offset, len, crc });
        }
        Ok(Self {
            data,
            payload_start,
            entries,
        })
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        Self::from_bytes(bytes)
    }

    /// Checks every entry's CRC so a damaged archive is rejected up front.
    pub fn verify(&self) -> Result<(), String> {
        self.entries
            .keys()
            .try_for_each(|k| self.get(k).map(|_| ()))
    }

    pub fn list(&self) -> Vec<&str> {
        self.entries.keys().map(String::as_str).collect()
    }

    pub fn get(&self, path: &str) -> Result<&[u8], String> {
        let entry = self
            .entries
            .get(path)
            .ok_or_else(|| format!("asset `{path}` not found in pak"))?;
        let start = self.payload_start + entry.offset;
        let slice = &self.data[start..start + entry.len];
        let actual = crc32(slice);
        if actual != entry.crc {
            return Err(format!(
                "CRC mismatch for `{path}`: expected {:#x}, got {actual:#x}",
                entry.crc
            ));
        }
        Ok(slice)
    }
}
