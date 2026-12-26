//! Project-local animation documents shared by the graph window and MCP.
//! Coordinated writers use the same authoring lock across replacement. As for
//! scene files, the project directory is trusted against racing path changes.
use crate::{autosave::lock_authoring_file, mcp::state::read_bounded};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use voxy_animation::StateMachineDocument;

pub(crate) const LIMIT: usize = 256 * 1024;

pub(crate) struct MachineFile {
    root: PathBuf,
    name: String,
    observed: Option<String>,
}

fn regular(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(true),
        Ok(_) => Err(format!("Expected a regular file at {}", path.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("Cannot read {}: {e}", path.display())),
    }
}

fn target(root: &Path, name: &str, extension: &str, create: bool) -> Result<PathBuf, String> {
    if name.is_empty()
        || name.len() > 1024
        || name.contains(['\\', ':'])
        || name.chars().any(char::is_control)
        || !name.to_ascii_lowercase().ends_with(extension)
        || name
            .split('/')
            .any(|part| matches!(part, "" | "." | "..") || part.ends_with(['.', ' ']))
    {
        return Err(format!("Use a relative project path ending in {extension}"));
    }
    let mut path = root.to_owned();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        if parts.peek().is_none() {
            break;
        }
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() => (),
            Ok(_) => return Err(format!("Expected a project folder at {}", path.display())),
            Err(e) if e.kind() == ErrorKind::NotFound => {
                if create {
                    fs::create_dir(&path).map_err(|e| e.to_string())?;
                }
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(path)
}

fn read(path: &Path) -> Result<Option<String>, String> {
    if !regular(path)? {
        return Ok(None);
    }
    let text = String::from_utf8(read_bounded(path, LIMIT)?).map_err(|e| e.to_string())?;
    StateMachineDocument::from_json(&text)
        .map_err(|e| format!("{} is not a valid state machine: {e}", path.display()))?;
    Ok(Some(text))
}

impl MachineFile {
    pub(crate) fn open(root: &Path, name: &str) -> Result<Self, String> {
        let path = target(root, name, ".json", false)?;
        Ok(Self {
            root: root.to_owned(),
            name: name.to_owned(),
            observed: read(&path)?,
        })
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn text(&self) -> Option<&str> {
        self.observed.as_deref()
    }

    pub(crate) fn document(&self) -> Result<StateMachineDocument, String> {
        StateMachineDocument::from_json(self.text().ok_or("State machine file missing")?)
            .map_err(|e| e.to_string())
    }

    pub(crate) fn save(&mut self, text: String) -> Result<(), String> {
        if text.len() > LIMIT {
            return Err("State machine document exceeds 256 KiB".into());
        }
        StateMachineDocument::from_json(&text).map_err(|e| e.to_string())?;
        let path = target(&self.root, &self.name, ".json", true)?;
        let _lock = lock_authoring_file(&path)?;
        if read(&path)? != self.observed {
            return Err("File changed on disk. Reload it or save a copy.".into());
        }
        let publish = if self.observed.is_some() {
            voxy_assets::save_atomic_file
        } else {
            voxy_assets::save_atomic_new_file
        };
        publish(&path, text.as_bytes(), LIMIT).map_err(|e| e.to_string())?;
        self.observed = Some(text);
        Ok(())
    }
}

pub(crate) fn export_svg(root: &Path, name: &str, svg: &str) -> Result<(), String> {
    let path = target(root, name, ".svg", true)?;
    let _lock = lock_authoring_file(&path)?;
    let publish = if regular(&path)? {
        voxy_assets::save_atomic_file
    } else {
        voxy_assets::save_atomic_new_file
    };
    publish(&path, svg.as_bytes(), 4 * 1024 * 1024).map_err(|e| e.to_string())
}

/// Only remove disconnected states. Indices after a deletion still need to
/// point at their original states, including wildcard targets and entry.
pub(crate) fn remove_unlinked(doc: &mut StateMachineDocument, index: usize) -> Result<(), String> {
    if doc.states.len() <= 1 || index >= doc.states.len() {
        return Err("Keep at least one state".into());
    }
    if doc
        .transitions
        .iter()
        .any(|t| t.from == Some(index) || t.to == index)
    {
        return Err("Remove attached transitions first".into());
    }
    doc.states.remove(index);
    let shift = |i: usize| i - usize::from(i > index);
    doc.entry = doc.entry.filter(|i| *i != index).map(shift);
    for t in &mut doc.transitions {
        t.from = t.from.map(shift);
        t.to = shift(t.to);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FIRST: &str = r#"{"states":[{"name":"idle","node":0}]}"#;
    const SECOND: &str = r#"{"states":[{"name":"jump","node":1}]}"#;
    const NAME: &str = "animations/player.vxsm.json";

    #[test]
    fn publication_rechecks_original_and_never_replaces_other_project_files() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-motion-{}-{}",
            std::process::id(),
            getrandom::u64().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        let mut author = MachineFile::open(&dir, NAME).unwrap();
        let mut sibling = MachineFile::open(&dir, NAME).unwrap();
        author.save(FIRST.into()).unwrap();
        assert!(sibling.save(SECOND.into()).is_err());
        let mut sibling = MachineFile::open(&dir, NAME).unwrap();
        let lock = lock_authoring_file(&dir.join(NAME)).unwrap();
        assert!(author.save(SECOND.into()).is_err());
        drop(lock);
        author.save(SECOND.into()).unwrap();
        assert!(sibling.save(FIRST.into()).is_err());
        assert_eq!(fs::read_to_string(dir.join(NAME)).unwrap(), SECOND);
        assert!(
            author
                .save(format!("{SECOND}{}", " ".repeat(LIMIT)))
                .is_err()
        );
        fs::write(dir.join(NAME), "{}").unwrap();
        assert!(author.save(FIRST.into()).is_err());
        assert!(MachineFile::open(&dir, NAME).is_err());
        assert_eq!(fs::read_to_string(dir.join(NAME)).unwrap(), "{}");
        for path in [
            "../game.json",
            "/game.json",
            "drive:c.json",
            "a//x.json",
            "./a.json",
            "g.svg",
            "a\\x.json",
        ] {
            assert!(MachineFile::open(&dir, path).is_err(), "{path}");
        }
        fs::write(dir.join(NAME), " ".repeat(LIMIT + 1)).unwrap();
        assert!(MachineFile::open(&dir, NAME).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn no_symlink_traversal_in_reads_writes_or_previews() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!(
            "voxy-motion-{}-{}",
            std::process::id(),
            getrandom::u64().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        let mut fresh = MachineFile::open(&dir, NAME).unwrap();
        symlink(&dir, dir.join("animations")).unwrap();
        assert!(fresh.save(FIRST.into()).is_err());
        assert!(MachineFile::open(&dir, NAME).is_err());
        assert!(export_svg(&dir, "animations/out.svg", "data").is_err());
        fs::write(dir.join("source.json"), FIRST).unwrap();
        symlink(dir.join("source.json"), dir.join("other.json")).unwrap();
        assert!(MachineFile::open(&dir, "other.json").is_err());
        assert!(!dir.join("player.vxsm.json").exists());
        assert!(!dir.join("out.svg").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn removing_an_unlinked_state_preserves_later_indices_and_node_ids() {
        let mut graph=StateMachineDocument::from_json(&json!({
            "states":[{"name":"a","node":7},{"name":"b","node":8},{"name":"c","node":4},{"name":"d","node":2}],
            "entry":2,
            "transitions":[{"from":2,"to":0,"condition":{"type":"always"}},{"to":2,"condition":{"type":"always"}}]
        }).to_string()).unwrap();
        let before = graph.clone();
        assert!(remove_unlinked(&mut graph, 2).is_err());
        assert_eq!(before, graph);
        remove_unlinked(&mut graph, 1).unwrap();
        assert_eq!(graph.entry, Some(1));
        assert_eq!(graph.states[1].name, "c");
        assert_eq!(graph.states[1].node, 4);
        assert_eq!(
            (graph.transitions[0].from, graph.transitions[0].to),
            (Some(1), 0)
        );
        assert_eq!(
            (graph.transitions[1].from, graph.transitions[1].to),
            (None, 1)
        );
        graph.validate().unwrap();
    }
}
