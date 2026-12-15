//! Streaming v1 payload admission. A map entry knows its remaining byte budget
//! before the JSON parser reaches that entry's potentially large byte array.
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{DeserializeSeed, Error as _, MapAccess, SeqAccess, Visitor},
};
use std::{fmt, ops::Deref, sync::Arc};

#[derive(Debug, Serialize)]
pub(super) struct Entry {
    pub(super) bytes: Payload,
    pub(super) digest: [u8; 32],
}

/// Captured packages share the exact snapshot used for publication. A package
/// read from disk keeps the decoder's allocation without another full copy.
#[derive(Debug)]
pub(super) enum Payload {
    Captured(Arc<[u8]>),
    Decoded(Vec<u8>),
}

impl Deref for Payload {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Captured(bytes) => bytes,
            Self::Decoded(bytes) => bytes,
        }
    }
}

impl Serialize for Payload {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(self)
    }
}

#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "lowercase")]
enum Field {
    Bytes,
    Digest,
}

pub(super) struct EntrySeed(pub(super) usize);
struct PayloadSeed(usize);

impl<'de> DeserializeSeed<'de> for EntrySeed {
    type Value = Entry;
    fn deserialize<D: Deserializer<'de>>(self, de: D) -> Result<Entry, D::Error> {
        de.deserialize_struct("Entry", &["bytes", "digest"], self)
    }
}

impl<'de> Visitor<'de> for EntrySeed {
    type Value = Entry;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a bounded source payload and digest")
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Entry, M::Error> {
        let (mut bytes, mut digest) = (None, None);
        while let Some(key) = map.next_key::<Field>()? {
            match key {
                Field::Bytes if bytes.is_some() => return Err(M::Error::duplicate_field("bytes")),
                Field::Digest if digest.is_some() => {
                    return Err(M::Error::duplicate_field("digest"));
                }
                Field::Bytes => bytes = Some(map.next_value_seed(PayloadSeed(self.0))?),
                Field::Digest => digest = Some(map.next_value()?),
            }
        }
        Ok(Entry {
            bytes: bytes.ok_or_else(|| M::Error::missing_field("bytes"))?,
            digest: digest.ok_or_else(|| M::Error::missing_field("digest"))?,
        })
    }

    // The v1 derived reader also accepted the positional struct representation.
    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Entry, S::Error> {
        let bytes = seq
            .next_element_seed(PayloadSeed(self.0))?
            .ok_or_else(|| S::Error::missing_field("bytes"))?;
        let digest = seq
            .next_element()?
            .ok_or_else(|| S::Error::missing_field("digest"))?;
        Ok(Entry { bytes, digest })
    }
}

impl<'de> DeserializeSeed<'de> for PayloadSeed {
    type Value = Payload;
    fn deserialize<D: Deserializer<'de>>(self, de: D) -> Result<Payload, D::Error> {
        de.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for PayloadSeed {
    type Value = Payload;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a package byte array")
    }
    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Payload, S::Error> {
        let mut bytes = Vec::new();
        while let Some(byte) = seq.next_element::<u8>()? {
            if bytes.len() == self.0 {
                return Err(S::Error::custom("package payload budget exceeded"));
            }
            if bytes.len() == bytes.capacity() {
                let additional = bytes.len().max(64).min(self.0 - bytes.len());
                bytes
                    .try_reserve_exact(additional)
                    .map_err(S::Error::custom)?;
            }
            bytes.push(byte);
        }
        Ok(Payload::Decoded(bytes))
    }
}
