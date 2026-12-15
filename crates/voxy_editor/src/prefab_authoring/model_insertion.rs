//! Prepare a project-relative source on the existing model worker. External
//! sources are decoded from bounded memory before publishing a project copy.
use super::*;
use std::io::{ErrorKind, Read};

#[derive(Debug)]
pub(crate) enum ModelInput {
    Relink(SourcePath),
    File(PathBuf),
    Cube,
}

pub(super) struct CopyPlan {
    source: SourcePath,
    bytes: Vec<u8>,
}

impl CopyPlan {
    fn new(
        project: &AuthoringProject,
        bytes: Vec<u8>,
        ext: &str,
    ) -> Result<(SourcePath, Option<Self>), EditorError> {
        let hash = blake3::hash(&bytes).to_hex();
        let source = SourcePath::new(format!("model-{}.{ext}", &hash[..24]))?;
        let path = project.root.join(source.as_str());
        match path.symlink_metadata() {
            Ok(metadata) => {
                if !metadata.is_file()
                    || project
                        .provider
                        .read(&source.observation_id(), bytes.len())?
                        != bytes
                {
                    return Err(
                        "model copy destination already exists with different contents".into(),
                    );
                }
                Ok((source, None))
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                Ok((source.clone(), Some(Self { source, bytes })))
            }
            Err(error) => Err(error.into()),
        }
    }

    pub(super) fn read(&self, id: &AssetId, limit: usize) -> Option<Result<Vec<u8>, String>> {
        if id != &self.source.observation_id() {
            return None;
        }
        Some(if self.bytes.len() <= limit {
            Ok(self.bytes.clone())
        } else {
            Err("model source exceeds import budget".into())
        })
    }

    pub(super) fn publish(&self, project: &AuthoringProject) -> Result<(), EditorError> {
        voxy_assets::save_atomic_new_file(
            &project.root.join(self.source.as_str()),
            &self.bytes,
            crate::import::SOURCE_BYTES,
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

impl ModelInput {
    pub(crate) fn label(&self) -> Option<String> {
        match self {
            Self::Relink(_) => None,
            Self::Cube => Some("Cube".into()),
            Self::File(path) => {
                let label: String = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(48)
                    .collect();
                Some(if label.trim().is_empty() {
                    "Model".into()
                } else {
                    label
                })
            }
        }
    }

    pub(super) fn resolve(
        self,
        project: &AuthoringProject,
    ) -> Result<(SourcePath, Option<CopyPlan>), EditorError> {
        let path = match self {
            Self::Relink(source) => return Ok((source, None)),
            Self::Cube => {
                return CopyPlan::new(project, include_bytes!("../app/cube.glb").to_vec(), "glb");
            }
            Self::File(path) => path.canonicalize()?,
        };
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "obj" | "glb" | "gltf" | "vmodel") {
            return Err("choose a GLB, OBJ, glTF or VModel file".into());
        }
        let metadata = path.metadata()?;
        let limit = crate::import::SOURCE_BYTES;
        if !metadata.is_file() || metadata.len() > limit as u64 {
            return Err(format!("select a regular model file of at most {limit} bytes").into());
        }
        if let Ok(rel) = path.strip_prefix(project.root()) {
            let relative = rel
                .to_str()
                .ok_or("model path must be UTF-8")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            return Ok((SourcePath::new(relative)?, None));
        }
        if !matches!(ext.as_str(), "obj" | "glb") {
            return Err(
                "put glTF or VModel files and their dependencies inside the project first".into(),
            );
        }
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        std::fs::File::open(&path)?
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > limit {
            return Err("model exceeds import budget".into());
        }
        CopyPlan::new(project, bytes, &ext)
    }
}
