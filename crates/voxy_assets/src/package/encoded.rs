//! Measure the v1 compact JSON representation without staging a second archive.
//! Only byte arrays have a special rule. Serde still handles key escaping,
//! version, delimiters, field order and every other metadata field.
use super::ResourcePackage;
use serde::Serialize;
use std::{cell::Cell, io};

struct Budget<'a>(&'a Cell<usize>);

impl Budget<'_> {
    fn consume(&self, len: usize) -> io::Result<()> {
        let remaining = self
            .0
            .get()
            .checked_sub(len)
            .ok_or_else(|| io::Error::other("package document budget exceeded"))?;
        self.0.set(remaining);
        Ok(())
    }
}

impl io::Write for Budget<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.consume(bytes.len())?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl serde_json::ser::Formatter for Budget<'_> {
    fn write_byte_array<W: ?Sized + io::Write>(
        &mut self,
        _: &mut W,
        data: &[u8],
    ) -> io::Result<()> {
        self.consume(2)?;
        self.consume(data.len().saturating_sub(1))?; // commas
        self.consume(data.len())?; // at least one digit per byte
        let extra = data
            .iter()
            .map(|&v| usize::from(v >= 10) + usize::from(v >= 100))
            .sum();
        self.consume(extra)
    }
}

pub(super) fn len(package: &ResourcePackage, max: usize) -> Result<usize, String> {
    let remaining = Cell::new(max);
    let mut serializer =
        serde_json::Serializer::with_formatter(Budget(&remaining), Budget(&remaining));
    package
        .serialize(&mut serializer)
        .map_err(|error| error.to_string())?;
    Ok(max - remaining.get())
}

/// Each lookup supplies a decimal byte and its trailing comma. The final
/// comma becomes the closing bracket. Metadata keeps serde's compact layout.
const DECIMAL: [([u8; 4], usize); 256] = {
    let mut table = [([0; 4], 0); 256];
    let mut i = 0;
    while i < 256 {
        let value = i as u8;
        let ones = b'0' + value % 10;
        let tens = b'0' + (value / 10) % 10;
        let hundreds = b'0' + value / 100;
        table[i] = if value < 10 {
            ([ones, b',', 0, 0], 2)
        } else if value < 100 {
            ([tens, ones, b',', 0], 3)
        } else {
            ([hundreds, tens, ones, b','], 4)
        };
        i += 1;
    }
    table
};

pub(super) struct Compact;

impl serde_json::ser::Formatter for Compact {
    fn write_byte_array<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        data: &[u8],
    ) -> io::Result<()> {
        if data.is_empty() {
            return writer.write_all(b"[]");
        }
        writer.write_all(b"[")?;
        let mut buffer = [0; 4096];
        let mut chunks = data.chunks(buffer.len() / 4);
        while let Some(chunk) = chunks.next() {
            let mut used = 0;
            for &byte in chunk {
                let (word, len) = DECIMAL[usize::from(byte)];
                buffer[used..used + 4].copy_from_slice(&word);
                used += len;
            }
            if chunks.len() == 0 {
                buffer[used - 1] = b']';
            }
            writer.write_all(&buffer[..used])?;
        }
        Ok(())
    }
}
