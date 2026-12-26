//! Prepare a project-relative source on the existing model worker. External
//! sources are decoded from bounded memory before publishing a project copy.
use super::*;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read};
use voxy_part::{CancellationToken, Record};

#[derive(Debug)]
pub(crate) enum ModelInput {
    Relink(SourcePath),
    File(PathBuf),
    Cube,
    /// Build a part again. Without sizes it keeps the ones that it has.
    Part(Option<BTreeMap<String, f64>>),
}

/// Files that are written together. A record comes before its model, so an
/// interruption cannot leave a model that nothing describes.
pub(super) struct CopyPlan {
    files: Vec<PlannedFile>,
}

struct PlannedFile {
    path: SourcePath,
    bytes: Vec<u8>,
    /// What the file must still hold for it to be replaced, `None` for a new file.
    previous: Option<Vec<u8>>,
}

impl PlannedFile {
    fn new(path: SourcePath, bytes: Vec<u8>) -> Self {
        Self {
            path,
            bytes,
            previous: None,
        }
    }

    fn target(&self, project: &AuthoringProject) -> Result<PathBuf, EditorError> {
        let target = project.root.join(self.path.as_str());
        let folder = target
            .parent()
            .ok_or("model file has no folder")?
            .canonicalize()?;
        if !folder.starts_with(&project.root) {
            return Err("model file is outside the project".into());
        }
        Ok(target)
    }

    fn write(&self, project: &AuthoringProject) -> Result<(), EditorError> {
        let target = self.target(project)?;
        let limit = crate::import::SOURCE_BYTES;
        if let Some(previous) = &self.previous {
            if project.provider.read(&self.path.observation_id(), limit)? != *previous {
                return Err(
                    format!("{} was changed by another program", self.path.as_str()).into(),
                );
            }
            voxy_assets::save_atomic_file(&target, &self.bytes, limit)
        } else {
            voxy_assets::save_atomic_new_file(&target, &self.bytes, limit)
        }
        .map_err(|e| e.to_string().into())
    }

    /// Best effort, since it runs when writing has already failed.
    fn restore(&self, project: &AuthoringProject) {
        let Ok(target) = self.target(project) else {
            return;
        };
        // Another program may have written the file in the meantime.
        let limit = crate::import::SOURCE_BYTES;
        let now = project.provider.read(&self.path.observation_id(), limit);
        if !now.is_ok_and(|now| now == self.bytes) {
            return;
        }
        let result = match &self.previous {
            Some(previous) => {
                voxy_assets::save_atomic_file(&target, previous, crate::import::SOURCE_BYTES)
                    .map_err(|e| e.to_string())
            }
            None => std::fs::remove_file(&target).map_err(|e| e.to_string()),
        };
        if let Err(error) = result {
            eprintln!("MODEL FILE NOT RESTORED: {}: {error}", target.display());
        }
    }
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
            Err(e) if e.kind() == ErrorKind::NotFound => Ok((
                source.clone(),
                Some(Self {
                    files: vec![PlannedFile::new(source, bytes)],
                }),
            )),
            Err(error) => Err(error.into()),
        }
    }

    pub(super) fn read(&self, id: &AssetId, limit: usize) -> Option<Result<Vec<u8>, String>> {
        let mut files = self.files.iter();
        let model = files.find(|file| *id == file.path.observation_id())?;
        Some(if model.bytes.len() <= limit {
            Ok(model.bytes.clone())
        } else {
            Err("model source exceeds import budget".into())
        })
    }

    pub(super) fn publish(&self, project: &AuthoringProject) -> Result<(), EditorError> {
        for (index, file) in self.files.iter().enumerate() {
            if let Err(error) = file.write(project) {
                for written in self.files[..index].iter().rev() {
                    written.restore(project);
                }
                return Err(error);
            }
        }
        Ok(())
    }

    /// A part goes with its record and part file. Nothing refers to them when
    /// the model could not be published. A plain copy is reused by a retry.
    pub(super) fn withdraw(&self, project: &AuthoringProject) {
        if self.files.len() > 1 {
            for file in self.files.iter().rev() {
                file.restore(project);
            }
        }
    }

    /// Writes a new part next to its part file, or both into the project.
    fn new_part(
        project: &AuthoringProject,
        path: &std::path::Path,
        inside: Option<SourcePath>,
        stop: &CancellationToken,
    ) -> Result<(SourcePath, Option<Self>), EditorError> {
        let mut text = String::new();
        std::fs::File::open(path)?
            .take(voxy_part::SOURCE_BYTES as u64 + 1)
            .read_to_string(&mut text)?;
        let name: String = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default()
            .chars()
            .take(48)
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        let name = if name.is_empty() { "part" } else { &name };
        let free = |path: &SourcePath| {
            project
                .root
                .join(path.as_str())
                .symlink_metadata()
                .is_err_and(|e| e.kind() == ErrorKind::NotFound)
        };
        for number in 1..=999 {
            let name = if number == 1 {
                name.to_owned()
            } else {
                format!("{name}-{number}")
            };
            let near = |file: String| match &inside {
                Some(source) => source.sibling(&file),
                None => SourcePath::new(file),
            };
            let model = near(format!("{name}.glb"))?;
            let record = SourcePath::new(Record::path(model.as_str()))?;
            let source = match &inside {
                Some(source) => source.clone(),
                None => near(format!("{name}.r"))?,
            };
            if !free(&model) || !free(&record) || (inside.is_none() && !free(&source)) {
                continue;
            }
            let built = Record::build(source.as_str(), &text, BTreeMap::new(), stop)?;
            let mut files = vec![
                PlannedFile::new(record, built.record.to_json()),
                PlannedFile::new(model.clone(), built.glb),
            ];
            if inside.is_none() {
                files.push(PlannedFile::new(source, text.into_bytes()));
            }
            return Ok((model, Some(Self { files })));
        }
        Err("the project has too many parts with this name".into())
    }

    fn rebuilt_part(
        project: &AuthoringProject,
        model: SourcePath,
        changes: Option<BTreeMap<String, f64>>,
        stop: &CancellationToken,
    ) -> Result<(SourcePath, Option<Self>), EditorError> {
        let old_model = project
            .provider
            .read(&model.observation_id(), crate::import::SOURCE_BYTES)?;
        let path = SourcePath::new(Record::path(model.as_str()))?;
        let old_record = project
            .provider
            .read(&path.observation_id(), voxy_part::RECORD_BYTES)?;
        let record = Record::from_json(&old_record)?;
        if !record.describes(&old_model) && !record.was_interrupted(&old_model) {
            return Err(format!(
                "{} was changed by another program, so its sizes no longer apply",
                model.as_str()
            )
            .into());
        }
        let text = String::from_utf8(project.part_source(&record)?)
            .map_err(|_| "the part file is not text")?;
        let changes = changes.unwrap_or(record.changes);
        let mut built = Record::build(&record.source, &text, changes, stop)?;
        if !built.record.describes(&old_model) {
            built.record.replaces(&old_model);
        }
        let files = vec![
            PlannedFile {
                path,
                bytes: built.record.to_json(),
                previous: Some(old_record),
            },
            PlannedFile {
                path: model.clone(),
                bytes: built.glb,
                previous: Some(old_model),
            },
        ];
        Ok((model, Some(Self { files })))
    }
}

impl AuthoringProject {
    /// The record of a model that was built from a part file.
    pub(crate) fn part_record(&self, asset: &AssetId) -> Result<Option<Record>, EditorError> {
        let mut inputs = ImportInputs::new(1, 65_536);
        let locations = self.project_locations(&mut inputs)?;
        let model = Self::resolve_project_input(&asset.0, locations.as_ref())?;
        let path = SourcePath::new(Record::path(model.as_str()))?;
        self.provider
            .read_optional(&path.observation_id(), voxy_part::RECORD_BYTES)?
            .map(|bytes| Record::from_json(&bytes).map_err(EditorError::from))
            .transpose()
    }

    /// Whether the model does not have the sizes of its record, since writing
    /// it was interrupted.
    pub(crate) fn part_was_interrupted(
        &self,
        asset: &AssetId,
        record: &Record,
    ) -> Result<bool, EditorError> {
        let mut inputs = ImportInputs::new(1, 65_536);
        let locations = self.project_locations(&mut inputs)?;
        let model = Self::resolve_project_input(&asset.0, locations.as_ref())?;
        let limit = crate::import::SOURCE_BYTES;
        let model = self.provider.read(&model.observation_id(), limit)?;
        Ok(record.was_interrupted(&model))
    }

    pub(crate) fn part_source(&self, record: &Record) -> Result<Vec<u8>, EditorError> {
        let path = SourcePath::new(record.source.clone())?;
        self.provider
            .read(&path.observation_id(), voxy_part::SOURCE_BYTES)
            .map_err(|error| format!("{}: {error}", path.as_str()).into())
    }
}

/// Whether a file describes a part instead of holding a model.
fn is_part_file(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("r"))
}

impl ModelInput {
    pub(crate) fn label(&self) -> Option<String> {
        match self {
            Self::Relink(_) | Self::Part(_) => None,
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

    /// Whether the model comes from a part file.
    pub(crate) fn is_part(&self) -> bool {
        match self {
            Self::Part(_) => true,
            Self::File(path) => is_part_file(path),
            Self::Relink(_) | Self::Cube => false,
        }
    }

    pub(super) fn resolve(
        self,
        project: &AuthoringProject,
        current: Option<&SourcePath>,
        stop: &CancellationToken,
    ) -> Result<(SourcePath, Option<CopyPlan>), EditorError> {
        let path = match self {
            Self::Relink(source) => return Ok((source, None)),
            Self::Cube => {
                return CopyPlan::new(project, include_bytes!("../app/cube.glb").to_vec(), "glb");
            }
            Self::Part(changes) => {
                let model = current.ok_or("the project no longer has this part")?;
                return CopyPlan::rebuilt_part(project, model.clone(), changes, stop);
            }
            Self::File(path) => path.canonicalize()?,
        };
        let inside = path
            .strip_prefix(project.root())
            .ok()
            .map(|relative| {
                let relative = relative.to_str().ok_or("model path must be UTF-8")?;
                SourcePath::new(relative.replace(std::path::MAIN_SEPARATOR, "/"))
                    .map_err(EditorError::from)
            })
            .transpose()?;
        if is_part_file(&path) {
            return CopyPlan::new_part(project, &path, inside, stop);
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "obj" | "glb" | "gltf" | "vmodel") {
            return Err("choose a GLB, OBJ, glTF, VModel or part (.r) file".into());
        }
        let metadata = path.metadata()?;
        let limit = crate::import::SOURCE_BYTES;
        if !metadata.is_file() || metadata.len() > limit as u64 {
            return Err(format!("select a regular model file of at most {limit} bytes").into());
        }
        if let Some(source) = inside {
            return Ok((source, None));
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
