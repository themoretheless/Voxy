//! Bytes inside JSON archives. Writing decimal arrays at each nested level
//! multiplies the disk and memory cost of every model or source file. Stream
//! Base64 into the bounded serializer and keep reading the original arrays.
use base64::{Engine, display::Base64Display, engine::general_purpose::STANDARD};
use serde::{Deserialize, Deserializer, Serializer, de};
use std::fmt;

pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&Base64Display::new(bytes, &STANDARD))
}

struct Bytes;

impl<'de> de::Visitor<'de> for Bytes {
    type Value = Vec<u8>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a Base64 string or an array of bytes")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Vec<u8>, E> {
        STANDARD.decode(text).map_err(E::custom)
    }

    fn visit_seq<A: de::SeqAccess<'de>>(self, seq: A) -> Result<Vec<u8>, A::Error> {
        Vec::<u8>::deserialize(de::value::SeqAccessDeserializer::new(seq))
    }
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
    d.deserialize_any(Bytes)
}

pub(crate) mod list {
    use super::*;
    use serde::{Serialize, ser::SerializeSeq};

    #[derive(Serialize)]
    struct Encoded<'a>(#[serde(serialize_with = "super::serialize")] &'a [u8]);
    #[derive(Deserialize)]
    struct Decoded(#[serde(deserialize_with = "super::deserialize")] Vec<u8>);

    pub fn serialize<S: Serializer>(bytes: &[Vec<u8>], serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(bytes.len()))?;
        for data in bytes {
            seq.serialize_element(&Encoded(data))?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Vec<u8>>, D::Error> {
        Ok(Vec::<Decoded>::deserialize(d)?
            .into_iter()
            .map(|d| d.0)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Serialize, Deserialize, Debug, PartialEq)]
    struct Archive {
        #[serde(with = "super")]
        data: Vec<u8>,
        #[serde(with = "super::list")]
        chunks: Vec<Vec<u8>>,
    }

    #[test]
    fn legacy_arrays_and_compact_fields_preserve_all_bits_and_boundaries() {
        let legacy = r#"{"data":[0,255,1],"chunks":[[],[0],[254,255]]}"#;
        let value: Archive = serde_json::from_str(legacy).unwrap();
        assert_eq!(value.data, [0, 255, 1]);
        let compact = serde_json::to_string(&value).unwrap();
        assert_eq!(compact, r#"{"data":"AP8B","chunks":["","AA==","/v8="]}"#);
        assert_eq!(value, serde_json::from_str(&compact).unwrap());
        let long = Archive {
            data: (0..=255).cycle().take(500_003).collect(),
            chunks: value.chunks,
        };
        let text = serde_json::to_string(&long).unwrap();
        assert_eq!(long, serde_json::from_str(&text).unwrap());
        assert!(voxy_assets::serialize_compact_json_bounded(&long, text.len() - 1).is_err());
        assert_eq!(
            voxy_assets::serialize_compact_json_bounded(&long, text.len()).unwrap(),
            text
        );
    }

    #[test]
    fn rejects_invalid_data_including_noncanonical_padding() {
        for data in [
            r#""AA=""#,
            r#""AB==""#,
            r#""X?AA""#,
            "[256]",
            "[-1]",
            "null",
            "{}",
        ] {
            for text in [
                format!(r#"{{"data":{data},"chunks":[]}}"#),
                format!(r#"{{"data":[],"chunks":[{data}]}}"#),
            ] {
                assert!(serde_json::from_str::<Archive>(&text).is_err(), "{text}");
            }
        }
    }
}
