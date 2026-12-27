//! Assets that are read piece by piece while they are in use.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
enum Origin {
    Memory(Arc<Vec<u8>>),
    File(Arc<Mutex<File>>),
}

/// An opened asset. It stays what it was when a new file takes its name, and any thread can read
/// it.
#[derive(Clone, Debug)]
pub struct AssetReader {
    origin: Origin,
    start: u64,
    len: u64,
}

impl AssetReader {
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self {
            len: bytes.len() as u64,
            origin: Origin::Memory(Arc::new(bytes)),
            start: 0,
        }
    }

    pub fn open(path: &Path) -> std::io::Result<Self> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Ok(Self {
            origin: Origin::File(Arc::new(Mutex::new(file))),
            start: 0,
            len,
        })
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// A stretch of this asset as one of its own.
    pub fn part(&self, offset: u64, len: u64) -> Result<Self, String> {
        let end = offset.checked_add(len).filter(|&end| end <= self.len);
        end.ok_or("read past the end")?;
        Ok(Self {
            origin: self.origin.clone(),
            start: self.start + offset,
            len,
        })
    }

    pub fn read(&self, offset: u64, len: usize) -> Result<Vec<u8>, String> {
        let start = self.part(offset, len as u64)?.start;
        match &self.origin {
            Origin::Memory(bytes) => Ok(bytes[start as usize..][..len].to_vec()),
            Origin::File(file) => {
                let mut bytes = vec![0; len];
                let mut file = file.lock().map_err(|e| e.to_string())?;
                file.seek(SeekFrom::Start(start))
                    .and_then(|_| file.read_exact(&mut bytes))
                    .map_err(|e| e.to_string())?;
                Ok(bytes)
            }
        }
    }

    pub fn read_all(&self) -> Result<Vec<u8>, String> {
        self.read(0, self.len as usize)
    }
}
