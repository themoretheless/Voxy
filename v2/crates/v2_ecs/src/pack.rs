//! State as bytes, exact to the last bit. Nothing tells the fields apart, so who reads them has to
//! know that they were written by the same version.

use crate::{DynamicValue, Entity};
use std::collections::{BTreeMap, HashMap};
use v2_math::{Color, DVec3, IVec3, Quat, Vec2, Vec3, Vec4};

/// Lists in lists that a reader follows.
const MAX_DEPTH: usize = 32;

/// Writes a state. A text that was there before takes only a number.
#[derive(Debug, Default)]
pub struct Packer {
    bytes: Vec<u8>,
    texts: HashMap<String, u64>,
}

impl Packer {
    pub fn finish(self) -> Vec<u8> {
        self.bytes
    }

    pub fn text(&mut self, text: &str) {
        if let Some(&known) = self.texts.get(text) {
            return (known + 1).pack(self);
        }
        self.texts.insert(text.into(), self.texts.len() as u64);
        (0u64, text.len()).pack(self);
        self.bytes.extend(text.as_bytes());
    }

    /// Items that are not in a `Vec`.
    pub fn list<T: Pack>(&mut self, items: impl ExactSizeIterator<Item = T>) {
        items.len().pack(self);
        items.for_each(|item| item.pack(self));
    }
}

/// Reads what a `Packer` has written. Bytes that make no sense give `None` and never a panic.
#[derive(Debug)]
pub struct Unpacker<'a> {
    bytes: &'a [u8],
    texts: Vec<String>,
    depth: usize,
}

impl<'a> Unpacker<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            texts: Vec::new(),
            depth: 0,
        }
    }

    /// Whether everything has been read.
    pub fn is_done(&self) -> bool {
        self.bytes.is_empty()
    }

    /// What has not been read yet.
    pub fn rest(&self) -> &'a [u8] {
        self.bytes
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (now, rest) = self.bytes.split_at_checked(count)?;
        self.bytes = rest;
        Some(now)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    pub fn read<T: Pack>(&mut self) -> Option<T> {
        T::unpack(self)
    }
}

pub trait Pack: Sized {
    fn pack(&self, to: &mut Packer);
    fn unpack(from: &mut Unpacker) -> Option<Self>;
}

/// `Pack` for a struct with all of its fields, or for an enum without any.
#[macro_export]
macro_rules! pack {
    ($type:ty { $($field:ident),* $(,)? }) => {
        impl $crate::Pack for $type {
            fn pack(&self, to: &mut $crate::Packer) {
                // A new field that is not in the list does not compile.
                let Self { $($field),* } = self;
                $($crate::Pack::pack($field, to);)*
            }

            fn unpack(from: &mut $crate::Unpacker) -> Option<Self> {
                Some(Self { $($field: $crate::Pack::unpack(from)?),* })
            }
        }
    };
    ($type:ty [ $($variant:ident),* $(,)? ]) => {
        impl $crate::Pack for $type {
            fn pack(&self, to: &mut $crate::Packer) {
                let place = match self {
                    $(Self::$variant => Self::$variant as u8,)*
                };
                $crate::Pack::pack(&place, to);
            }

            fn unpack(from: &mut $crate::Unpacker) -> Option<Self> {
                let place = u8::unpack(from)?;
                [$(Self::$variant),*].into_iter().find(|v| *v as u8 == place)
            }
        }
    };
}

pack!(Entity { index, generation });
pack!(Vec2 { x, y });
pack!(Vec3 { x, y, z });
pack!(Vec4 { x, y, z, w });
pack!(DVec3 { x, y, z });
pack!(IVec3 { x, y, z });
pack!(Quat { x, y, z, w });
pack!(Color { r, g, b, a });

macro_rules! fixed {
    ($($type:ty),*) => {
        $(impl Pack for $type {
            fn pack(&self, to: &mut Packer) {
                to.bytes.extend(self.to_le_bytes());
            }

            fn unpack(from: &mut Unpacker) -> Option<Self> {
                from.array().map(Self::from_le_bytes)
            }
        })*
    };
}

fixed!(u8, i32, f32, f64);

impl Pack for bool {
    fn pack(&self, to: &mut Packer) {
        (*self as u8).pack(to);
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        u8::unpack(from).filter(|b| *b < 2).map(|b| b == 1)
    }
}

/// Seven bits a byte, so that small numbers are short.
impl Pack for u64 {
    fn pack(&self, to: &mut Packer) {
        let mut rest = *self;
        while rest > 0x7F {
            to.bytes.push(rest as u8 | 0x80);
            rest >>= 7;
        }
        to.bytes.push(rest as u8);
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let byte = u8::unpack(from)?;
            value |= u64::from(byte & 0x7F) << shift;
            if byte < 0x80 {
                return Some(value);
            }
        }
        None
    }
}

macro_rules! narrow {
    ($($type:ty),*) => {
        $(impl Pack for $type {
            fn pack(&self, to: &mut Packer) {
                (*self as u64).pack(to);
            }

            fn unpack(from: &mut Unpacker) -> Option<Self> {
                u64::unpack(from)?.try_into().ok()
            }
        })*
    };
}

narrow!(u16, u32, usize);

/// The sign goes last, so that small numbers below zero are short too.
impl Pack for i64 {
    fn pack(&self, to: &mut Packer) {
        ((self << 1 ^ self >> 63) as u64).pack(to);
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        let bits = u64::unpack(from)?;
        Some((bits >> 1) as i64 ^ -((bits & 1) as i64))
    }
}

impl Pack for String {
    fn pack(&self, to: &mut Packer) {
        to.text(self);
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        if let Some(known) = u64::unpack(from)?.checked_sub(1) {
            return from.texts.get(usize::try_from(known).ok()?).cloned();
        }
        let count = from.read()?;
        let text = std::str::from_utf8(from.take(count)?).ok()?.to_string();
        from.texts.push(text.clone());
        Some(text)
    }
}

impl<T: Pack> Pack for Option<T> {
    fn pack(&self, to: &mut Packer) {
        self.is_some().pack(to);
        self.iter().for_each(|v| v.pack(to));
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        match bool::unpack(from)? {
            true => from.read().map(Some),
            false => Some(None),
        }
    }
}

impl<T: Pack> Pack for Vec<T> {
    fn pack(&self, to: &mut Packer) {
        self.len().pack(to);
        self.iter().for_each(|v| v.pack(to));
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        let count = usize::unpack(from)?;
        // Every item takes at least a byte.
        if count > from.bytes.len() {
            return None;
        }
        (0..count).map(|_| from.read()).collect()
    }
}

impl<K: Pack + Ord, V: Pack> Pack for BTreeMap<K, V> {
    fn pack(&self, to: &mut Packer) {
        self.len().pack(to);
        self.iter().for_each(|(k, v)| (k.pack(to), v.pack(to)).0);
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        let count = usize::unpack(from)?;
        (0..count).map(|_| from.read()).collect()
    }
}

impl<T: Pack, const N: usize> Pack for [T; N] {
    fn pack(&self, to: &mut Packer) {
        self.iter().for_each(|v| v.pack(to));
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        let items: Option<Vec<T>> = (0..N).map(|_| from.read()).collect();
        items?.try_into().ok()
    }
}

macro_rules! tuple {
    ($($item:ident $place:tt),*) => {
        impl<$($item: Pack),*> Pack for ($($item,)*) {
            fn pack(&self, to: &mut Packer) {
                $(self.$place.pack(to);)*
            }

            fn unpack(from: &mut Unpacker) -> Option<Self> {
                Some(($($item::unpack(from)?,)*))
            }
        }
    };
}

tuple!(A 0, B 1);
tuple!(A 0, B 1, C 2);
tuple!(A 0, B 1, C 2, D 3);

impl Pack for DynamicValue {
    fn pack(&self, to: &mut Packer) {
        macro_rules! tagged {
            ($($tag:literal $variant:ident),*) => {
                match self {
                    Self::Null => 0u8.pack(to),
                    $(Self::$variant(v) => {
                        ($tag as u8).pack(to);
                        v.pack(to);
                    })*
                    Self::Map(map) => {
                        14u8.pack(to);
                        map.pack(to);
                    }
                }
            };
        }
        tagged!(1 Bool, 2 I64, 3 U64, 4 F32, 5 F64, 6 String, 7 Vec2, 8 Vec3, 9 Vec4, 10 DVec3,
            11 Quat, 12 Color, 13 Entity, 15 List)
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        if from.depth == MAX_DEPTH {
            return None;
        }
        from.depth += 1;
        let value = match u8::unpack(from)? {
            0 => Self::Null,
            1 => Self::Bool(from.read()?),
            2 => Self::I64(from.read()?),
            3 => Self::U64(from.read()?),
            4 => Self::F32(from.read()?),
            5 => Self::F64(from.read()?),
            6 => Self::String(from.read()?),
            7 => Self::Vec2(from.read()?),
            8 => Self::Vec3(from.read()?),
            9 => Self::Vec4(from.read()?),
            10 => Self::DVec3(from.read()?),
            11 => Self::Quat(from.read()?),
            12 => Self::Color(from.read()?),
            13 => Self::Entity(from.read()?),
            14 => Self::Map(from.read()?),
            15 => Self::List(from.read()?),
            _ => return None,
        };
        from.depth -= 1;
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn again<T: Pack>(value: &T) -> Option<T> {
        let mut to = Packer::default();
        value.pack(&mut to);
        let bytes = to.finish();
        for cut in 0..bytes.len() {
            let mut from = Unpacker::new(&bytes[..cut]);
            assert!(from.read::<T>().is_none(), "{cut} of {}", bytes.len());
        }
        let mut from = Unpacker::new(&bytes);
        let value = from.read();
        assert!(from.is_done());
        value
    }

    #[test]
    fn everything_comes_back_exactly() {
        for n in [0, 1, 127, 128, 300, u64::MAX - 1, u64::MAX] {
            assert_eq!(again(&n), Some(n));
            assert_eq!(again(&(n as i64)), Some(n as i64));
        }
        let ends = [i64::MIN, i64::MAX, -1];
        assert_eq!(again(&ends), Some(ends));
        let odd = [f32::NAN, f32::INFINITY, -0.0, f32::MIN_POSITIVE / 8.0];
        assert_eq!(
            again(&odd).unwrap().map(f32::to_bits),
            odd.map(f32::to_bits)
        );
        let texts = ["da", "", "ünï", "da", ""].map(String::from).to_vec();
        assert_eq!(again(&texts), Some(texts));

        let gone = Entity {
            index: 7,
            generation: 9,
        };
        let map = DynamicValue::Map(BTreeMap::from([
            ("a".into(), DynamicValue::Entity(Some(gone))),
            ("b".into(), DynamicValue::Entity(None)),
            (
                "c".into(),
                DynamicValue::Quat(Quat::new(0.1, 0.2, 0.3, 4.0)),
            ),
            ("d".into(), DynamicValue::U64(u64::MAX)),
            ("e".into(), DynamicValue::String("a".into())),
        ]));
        let list = DynamicValue::List(vec![map, DynamicValue::Null, DynamicValue::Bool(true)]);
        assert_eq!(again(&list).as_ref(), Some(&list));
    }

    #[test]
    fn nonsense_is_refused() {
        // A list in a list in a list, and one with more items than there are bytes.
        let deep = [15, 1].repeat(100_000);
        assert!(Unpacker::new(&deep).read::<DynamicValue>().is_none());
        assert!(Unpacker::new(&[0xFF; 9]).read::<Vec<Entity>>().is_none());
        assert!(Unpacker::new(&[0xFF; 12]).read::<u64>().is_none());
        assert!(Unpacker::new(&[2]).read::<bool>().is_none());
        // A text that was never there, and one that is no text.
        assert!(Unpacker::new(&[1]).read::<String>().is_none());
        assert!(Unpacker::new(&[0, 1, 0xFF]).read::<String>().is_none());
    }
}
