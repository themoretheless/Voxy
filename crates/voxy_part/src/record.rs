//! The file next to a built model that remembers how to build it again.

use crate::{Assembly, CancellationToken, Size, build_unless, glb};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The largest part file that is read, in bytes.
pub const SOURCE_BYTES: usize = 256 * 1024;
/// The largest record that is written, in bytes.
pub const RECORD_BYTES: usize = 64 * 1024;
const VERSION: u32 = 1;
const TOO_LONG: &str = "a part file has at most 256 KiB";

/// Which part file a model comes from and with which sizes.
///
/// The model itself stays an ordinary file, so games never need this record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    version: u32,
    /// Path of the part file from the root of the project.
    pub source: String,
    source_hash: String,
    model_hash: String,
    /// The model that this one takes the place of. The record is written first,
    /// so after an interruption the older model can still be there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replaced_hash: Option<String>,
    /// Sizes that differ from the ones written in the part file.
    pub changes: BTreeMap<String, f64>,
    /// All sizes of the built model, in the order of the part file.
    pub sizes: Vec<Size>,
}

/// A model that is ready to be written, with its record.
#[derive(Clone, Debug)]
pub struct Built {
    pub assembly: Assembly,
    pub glb: Vec<u8>,
    pub record: Record,
}

impl Record {
    /// The name of the record that belongs to a model.
    #[must_use]
    pub fn path(model: &str) -> String {
        format!("{model}.part.json")
    }

    /// Builds a part file and describes the result.
    ///
    /// Changes to sizes that the file does not ask for now are kept, since
    /// another size can bring them back.
    ///
    /// # Errors
    /// Says what is wrong in the file or that the text is too long. Also fails
    /// soon after `stop` is cancelled.
    pub fn build(
        path: &str,
        source: &str,
        changes: BTreeMap<String, f64>,
        stop: &CancellationToken,
    ) -> Result<Built, String> {
        if source.len() > SOURCE_BYTES {
            return Err(TOO_LONG.into());
        }
        let list: Vec<_> = changes.iter().map(|(name, x)| (name.clone(), *x)).collect();
        let (assembly, _) = build_unless(source, &list, stop)?;
        Self::describe(path, source, changes, assembly)
    }

    /// Makes the files of a part that is built already.
    ///
    /// # Errors
    /// The text or the list of sizes is too long to be read again later.
    pub fn describe(
        path: &str,
        source: &str,
        changes: BTreeMap<String, f64>,
        assembly: Assembly,
    ) -> Result<Built, String> {
        if source.len() > SOURCE_BYTES {
            return Err(TOO_LONG.into());
        }
        let glb = glb(&assembly.parts);
        let record = Self {
            version: VERSION,
            source: path.to_owned(),
            source_hash: hash(source.as_bytes()),
            model_hash: hash(&glb),
            replaced_hash: None,
            changes,
            sizes: assembly.sizes.clone(),
        };
        // Leaves room for the hash of a replaced model.
        if record.to_json().len() + 128 > RECORD_BYTES {
            return Err("the part file has too many sizes".into());
        }
        Ok(Built {
            assembly,
            glb,
            record,
        })
    }

    /// Reads a record.
    ///
    /// # Errors
    /// Text that is not a record of this version is refused.
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let record: Self =
            serde_json::from_slice(bytes).map_err(|error| format!("part record: {error}"))?;
        if record.version != VERSION {
            return Err(format!(
                "part record: version {} is not supported",
                record.version
            ));
        }
        Ok(record)
    }

    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        let value = serde_json::json!(self);
        format!("{value:#}\n").into_bytes()
    }

    /// Notes which model will be overwritten.
    pub fn replaces(&mut self, model: &[u8]) {
        self.replaced_hash = Some(hash(model));
    }

    /// Whether this is the model that was built.
    #[must_use]
    pub fn describes(&self, model: &[u8]) -> bool {
        self.model_hash == hash(model)
    }

    /// Whether this is the model before, since writing was interrupted.
    #[must_use]
    pub fn was_interrupted(&self, model: &[u8]) -> bool {
        !self.describes(model) && self.replaced_hash == Some(hash(model))
    }

    /// Whether the part file is still the one that the model was built from.
    #[must_use]
    pub fn is_built_from(&self, source: &[u8]) -> bool {
        self.source_hash == hash(source)
    }
}

fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}
