//! Publish a complete, new file in the open project root. Existing files and
//! symbolic links are never overwritten, including in a concurrent save.
use super::{ResultOf, TerrainSession};
use crate::mcp::state::read_bounded;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use voxy_runtime::terrain_session::MAX_CHECKPOINT_BYTES;

fn path(root: &Path, file: &str) -> ResultOf<PathBuf> {
    let stem = file
        .strip_suffix(".vxt")
        .ok_or("terrain files end with .vxt")?;
    if stem.is_empty()
        || stem.len() > 80
        || !stem
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err(
            "use a short .vxt name in the project root with letters, digits, '-' or '_'".into(),
        );
    }
    Ok(root.join(file))
}

pub(super) fn open(root: &Path, name: &str) -> ResultOf<TerrainSession> {
    let p = path(root, name)?;
    if !fs::symlink_metadata(&p)?.is_file() {
        return Err("expected a regular project terrain file".into());
    }
    let data = read_bounded(&p, MAX_CHECKPOINT_BYTES)?;
    Ok(TerrainSession::restore(&data)?)
}

pub(super) fn save(root: &Path, name: &str, bytes: &[u8], token: &str) -> ResultOf<()> {
    let p = path(root, name)?;
    let pending = root.join(format!(".voxy-terrain-{token}.pending"));
    let mut file = fs::File::create_new(&pending)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let published = result.and_then(|()| fs::hard_link(&pending, &p));
    let _ = fs::remove_file(pending);
    published?;
    Ok(())
}
