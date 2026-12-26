//! Read the exact compact v1 layout emitted by the package writer. Escape
//! handling and fixed digests stay with serde_json. Any other layout goes
//! through the bounded general reader, including all of its diagnostics.
use super::{Entry, PackageLimits, Payload, ResourcePackage};
use std::collections::{BTreeMap, btree_map::Entry as Slot};

fn field<T: serde::de::DeserializeOwned>(wire: &mut &[u8]) -> Option<T> {
    let mut de = serde_json::Deserializer::from_slice(wire).into_iter::<T>();
    let value = de.next()?.ok()?;
    *wire = &wire[de.byte_offset()..];
    Some(value)
}

pub(super) fn decode(data: &[u8], limits: PackageLimits) -> Option<ResourcePackage> {
    let mut wire = data.strip_prefix(br#"{"version":1,"entries":{"#)?;
    let mut remaining = limits.max_payload_bytes;
    let mut entries = BTreeMap::new();
    while wire != b"}}" {
        if !entries.is_empty() {
            wire = wire.strip_prefix(b",")?;
        }
        if entries.len() >= limits.max_entries {
            return None;
        }
        let path = field::<String>(&mut wire)?;
        let Slot::Vacant(slot) = entries.entry(path) else {
            return None;
        };
        wire = wire.strip_prefix(br#":{"bytes":["#)?;
        let data = array(&mut wire, remaining)?;
        remaining = remaining.checked_sub(data.len())?;
        wire = wire.strip_prefix(br#","digest":"#)?;
        let digest = field(&mut wire)?;
        wire = wire.strip_prefix(b"}")?;
        slot.insert(Entry {
            bytes: Payload::Decoded(data),
            digest,
        });
    }
    Some(ResourcePackage {
        version: 1,
        entries,
    })
}

fn array(wire: &mut &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    if let Some(end) = wire.strip_prefix(b"]") {
        *wire = end;
        return Some(out);
    }
    loop {
        let first = wire.first()?.wrapping_sub(b'0');
        if first > 9 || out.len() == limit {
            return None;
        }
        let mut value = u16::from(first);
        let mut digits = 1;
        while digits < 3 && first != 0 {
            let next = wire.get(digits)?.wrapping_sub(b'0');
            if next > 9 {
                break;
            }
            value = value * 10 + u16::from(next);
            digits += 1;
        }
        let (&delimiter, rest) = wire[digits..].split_first()?;
        if out.len() == out.capacity() {
            let additional = out.len().max(64).min(limit - out.len());
            out.try_reserve_exact(additional).ok()?;
        }
        out.push(u8::try_from(value).ok()?);
        *wire = rest;
        match delimiter {
            b',' => (),
            b']' => return Some(out),
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PROJECT_PACKAGE_LIMITS;

    #[test]
    fn compact_arrays_require_one_to_three_canonical_decimal_digits_per_byte() {
        for raw in [
            "", ",]", "2,]", "00]", "01]", "0,02]", "256]", "1000]", "-1]", "2.0]", "1e0]", "1 2]",
            "0,,1]", "0,255", "0,255,3]",
        ] {
            assert!(array(&mut raw.as_bytes(), 2).is_none(), "{raw}");
        }
        assert_eq!(array(&mut &b"]"[..], 0), Some(vec![]));
        assert_eq!(array(&mut &b"0,255]"[..], 2), Some(vec![0, 255]));
    }

    #[test]
    fn compact_decoder_agrees_with_general_reader_on_mutations_and_all_prefixes() {
        let limits = PROJECT_PACKAGE_LIMITS;
        let digest = serde_json::to_string(&[0_u8; 32]).unwrap();
        let entry = format!(r#"{{"bytes":[0,9,10,99,100,255],"digest":{digest}}}"#);
        let wire = format!(r#"{{"version":1,"entries":{{"one":{entry},"two":{entry}}}}}"#);
        let data = wire.as_bytes();
        let check = |input: &[u8]| {
            // A digest can be stale here. Both decoders must agree on the
            // structure before the shared integrity check has a chance to run.
            if let Some(fast) = decode(input, limits) {
                let standard = ResourcePackage::decode_document(input, limits).unwrap();
                assert_eq!(
                    serde_json::to_vec(&fast).unwrap(),
                    serde_json::to_vec(&standard).unwrap()
                );
            }
        };
        assert!(decode(data, limits).is_some());
        for i in 0..data.len() {
            assert!(decode(&data[..i], limits).is_none());
            let mut altered = data.to_vec();
            for change in [0, 1, 8, 32, 128, 255] {
                altered[i] = data[i] ^ change;
                check(&altered);
            }
        }
        assert!(decode(wire.replace("two", "one").as_bytes(), limits).is_none());
        assert!(
            decode(
                data,
                PackageLimits {
                    max_entries: 1,
                    ..limits
                }
            )
            .is_none()
        );
        assert!(
            decode(
                data,
                PackageLimits {
                    max_payload_bytes: 11,
                    ..limits
                }
            )
            .is_none()
        );
        assert!(
            decode(
                data,
                PackageLimits {
                    max_payload_bytes: 12,
                    ..limits
                }
            )
            .is_some()
        );
    }
}
