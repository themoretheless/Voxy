//! Self-written binary archive format `V2PK\x01` with per-entry CRC-32 integrity checks.

use crate::AssetReader;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;

const MAGIC: &[u8; 5] = b"V2PK\x01";

/// Effect of eight more bits for every value of the lowest byte.
const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let (mut crc, mut bit) = (i as u32, 0);
        while bit < 8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 * (crc & 1));
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

pub fn crc32(data: &[u8]) -> u32 {
    !crc32_add(!0, data)
}

fn crc32_add(crc: u32, data: &[u8]) -> u32 {
    let add = |crc: u32, &b: &u8| (crc >> 8) ^ CRC_TABLE[((crc ^ b as u32) & 0xFF) as usize];
    data.iter().fold(crc, add)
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
    offset: u64,
    len: u64,
    crc: u32,
    /// Kept for those who want to borrow it.
    bytes: OnceLock<Vec<u8>>,
}

/// An archive that stays on disk. What is asked for is read from there.
#[derive(Clone, Debug)]
pub struct PakReader {
    file: AssetReader,
    entries: BTreeMap<String, PakEntry>,
}

impl PakReader {
    /// A number that is another one when any file is.
    pub fn fingerprint(&self) -> u32 {
        !self.entries.iter().fold(!0, |crc, (path, entry)| {
            let crc = crc32_add(crc32_add(crc, path.as_bytes()), &[0]);
            crc32_add(crc, &entry.crc.to_le_bytes())
        })
    }

    pub fn from_bytes(data: Vec<u8>) -> Result<Self, String> {
        Self::from_reader(AssetReader::from_bytes(data))
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        Self::from_reader(AssetReader::open(path.as_ref()).map_err(|e| e.to_string())?)
    }

    fn from_reader(file: AssetReader) -> Result<Self, String> {
        let head = file.read(0, 17).unwrap_or_default();
        if head.len() < 17 || &head[..5] != MAGIC {
            return Err("invalid V2PK header".into());
        }
        let count = u32::from_le_bytes(head[5..9].try_into().unwrap()) as usize;
        let table_len = u64::from_le_bytes(head[9..17].try_into().unwrap());
        let table = file.part(17, table_len).and_then(|t| t.read_all());
        let table = table.map_err(|_| "truncated V2PK entry table")?;
        let payload_start = 17 + table_len;

        let mut pos = 0;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            if pos + 4 > table.len() {
                return Err("truncated V2PK path length".into());
            }
            let plen = u32::from_le_bytes(table[pos..pos + 4].try_into().unwrap()) as usize;
            pos += 4;
            if pos + plen + 20 > table.len() {
                return Err("truncated V2PK entry".into());
            }
            let path = std::str::from_utf8(&table[pos..pos + plen])
                .map_err(|e| format!("invalid UTF-8 path in V2PK: {e}"))?
                .to_string();
            pos += plen;
            let offset = u64::from_le_bytes(table[pos..pos + 8].try_into().unwrap());
            let len = u64::from_le_bytes(table[pos + 8..pos + 16].try_into().unwrap());
            let crc = u32::from_le_bytes(table[pos + 16..pos + 20].try_into().unwrap());
            pos += 20;
            let offset = payload_start
                .checked_add(offset)
                .ok_or_else(|| "V2PK entry offset overflow".to_string())?;
            file.part(offset, len)
                .map_err(|_| format!("truncated V2PK payload for `{path}`"))?;
            let entry = PakEntry {
                offset,
                len,
                crc,
                bytes: OnceLock::new(),
            };
            entries.insert(path, entry);
        }
        Ok(Self { file, entries })
    }

    /// Checks every entry's CRC so a damaged archive is rejected up front.
    pub fn verify(&self) -> Result<(), String> {
        for (path, entry) in &self.entries {
            let file = self.file.part(entry.offset, entry.len)?;
            let (mut crc, mut at) = (!0, 0);
            while at < entry.len {
                let piece = file.read(at, (entry.len - at).min(1 << 20) as usize)?;
                crc = crc32_add(crc, &piece);
                at += piece.len() as u64;
            }
            entry.check(path, !crc)?;
        }
        Ok(())
    }

    pub fn list(&self) -> Vec<&str> {
        self.entries.keys().map(String::as_str).collect()
    }

    pub fn contains(&self, path: &str) -> bool {
        self.entries.contains_key(path)
    }

    fn entry(&self, path: &str) -> Result<&PakEntry, String> {
        let entry = self.entries.get(path);
        entry.ok_or_else(|| format!("asset `{path}` not found in pak"))
    }

    /// An entry to be read piece by piece. Only `verify` checks it.
    pub fn stream(&self, path: &str) -> Result<AssetReader, String> {
        let entry = self.entry(path)?;
        self.file.part(entry.offset, entry.len)
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let bytes = self.stream(path)?.read_all()?;
        self.entry(path)?.check(path, crc32(&bytes))?;
        Ok(bytes)
    }

    /// The same as `read`, kept in memory from now on.
    pub fn get(&self, path: &str) -> Result<&[u8], String> {
        let entry = self.entry(path)?;
        if entry.bytes.get().is_none() {
            let _ = entry.bytes.set(self.read(path)?);
        }
        Ok(entry.bytes.get().map_or(&[], Vec::as_slice))
    }
}

impl PakEntry {
    fn check(&self, path: &str, actual: u32) -> Result<(), String> {
        if actual != self.crc {
            return Err(format!(
                "CRC mismatch for `{path}`: expected {:#x}, got {actual:#x}",
                self.crc
            ));
        }
        Ok(())
    }
}
