//! Named places for saves, all in one folder.

use crate::rebind::folder_name;
use crate::save::{SaveInfo, open_save};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use v2_assets::replace_file;

/// How many saves a game may have, and how many bytes each of them.
pub const MAX_SLOTS: usize = 16;
pub const MAX_SAVE: usize = 16 << 20;
const MAX_NAME: usize = 64;
const SUFFIX: &str = ".v2save";
/// Held while somebody writes or deletes.
const LOCK_FILE: &str = "saves.lock";

/// Folder for the saves of all games of this user, given the variables of the system.
pub fn slot_root(env: impl Fn(&str) -> Option<PathBuf>, os: &str) -> Option<PathBuf> {
    let folder = |name: &str| env(name).filter(|p| p.is_absolute() || os == "windows");
    let home = |below: &str| folder("HOME").map(|home| home.join(below));
    match os {
        "windows" => folder("LOCALAPPDATA").filter(|p| !p.as_os_str().is_empty()),
        "macos" | "ios" => home("Library/Application Support"),
        _ => folder("XDG_DATA_HOME").or_else(|| home(".local/share")),
    }
}

/// Where the player's saves of a game are kept.
pub fn saves_path(game: &str) -> Option<PathBuf> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let root = slot_root(env, std::env::consts::OS)?;
    Some(root.join("Voxy2").join(folder_name(game)).join("saves"))
}

/// Names that are files everywhere, also on Windows.
fn check_name(name: &str) -> Result<(), String> {
    let fits = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    if !(1..=MAX_NAME).contains(&name.len()) || !name.chars().all(fits) {
        return Err(format!(
            "a save has a name of 1 to {MAX_NAME} letters, digits, `-` or `_`, not `{name}`"
        ));
    }
    let small = name.to_ascii_lowercase();
    let is_port = |port: &str| {
        let number = small.strip_prefix(port);
        number.is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
    };
    if ["con", "prn", "aux", "nul"].contains(&&*small) || is_port("com") || is_port("lpt") {
        return Err(format!("`{name}` is a device on Windows and not a file"));
    }
    Ok(())
}

/// The saves of one game.
#[derive(Clone, Debug)]
pub struct SlotStore {
    dir: PathBuf,
}

impl SlotStore {
    /// The folder is made with the first save.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}{SUFFIX}"))
    }

    fn problem(&self, e: impl std::fmt::Display) -> String {
        format!("saves in `{}`: {e}", self.dir.display())
    }

    /// Keeps other games out until the file is dropped.
    fn lock(&self) -> Result<File, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| self.problem(e))?;
        let mut options = OpenOptions::new();
        let file = options.create(true).truncate(false).write(true);
        let file = file.open(self.dir.join(LOCK_FILE));
        let file = file.map_err(|e| self.problem(e))?;
        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(TryLockError::WouldBlock) => Err(self.problem("another game is saving")),
            Err(TryLockError::Error(e)) => Err(self.problem(e)),
        }
    }

    /// Names of all saves, sorted.
    pub fn names(&self) -> Result<Vec<String>, String> {
        let entries = match std::fs::read_dir(&self.dir) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(|e| self.problem(e))?,
        };
        let mut names = Vec::new();
        for entry in entries {
            let file = entry.map_err(|e| self.problem(e))?.file_name();
            let name = file.to_str().and_then(|f| f.strip_suffix(SUFFIX));
            names.extend(name.filter(|n| check_name(n).is_ok()).map(String::from));
        }
        names.sort();
        Ok(names)
    }

    /// Writes a save in place of the one with this name. That one stays when anything fails.
    pub fn write(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        check_name(name)?;
        if bytes.len() > MAX_SAVE {
            let size = bytes.len() >> 20;
            return Err(format!(
                "the save has {size} MiB, more than {}",
                MAX_SAVE >> 20
            ));
        }
        let _lock = self.lock()?;
        let names = self.names()?;
        if !names.iter().any(|n| n == name) {
            if let Some(other) = names.iter().find(|n| n.eq_ignore_ascii_case(name)) {
                return Err(format!(
                    "`{name}` and `{other}` are one file on many systems"
                ));
            }
            if names.len() >= MAX_SLOTS {
                return Err(format!("there are {MAX_SLOTS} saves already"));
            }
        }
        replace_file(&self.file(name), bytes).map_err(|e| self.problem(e))
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        check_name(name)?;
        if !self.names()?.iter().any(|n| n == name) {
            return Err(format!("there is no save `{name}`"));
        }
        let mut bytes = Vec::new();
        File::open(self.file(name))
            .and_then(|file| file.take(MAX_SAVE as u64 + 1).read_to_end(&mut bytes))
            .map_err(|e| self.problem(e))?;
        if bytes.len() > MAX_SAVE {
            return Err(format!("the save `{name}` is too large"));
        }
        Ok(bytes)
    }

    /// Every save with what it says about itself. A damaged one is there too, and tells why.
    #[allow(clippy::type_complexity)]
    pub fn list(&self) -> Result<Vec<(String, Result<SaveInfo, String>)>, String> {
        let info = |name: String| {
            let bytes = self.read(&name);
            let info = bytes.and_then(|bytes| Ok(open_save(&bytes)?.0));
            (name, info)
        };
        Ok(self.names()?.into_iter().map(info).collect())
    }

    /// Returns whether there was one.
    pub fn delete(&self, name: &str) -> Result<bool, String> {
        check_name(name)?;
        if !self.names()?.iter().any(|n| n == name) {
            return Ok(false);
        }
        let _lock = self.lock()?;
        std::fs::remove_file(self.file(name)).map_err(|e| self.problem(e))?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own that is gone in the end.
    struct Folder(SlotStore);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("voxy2-slots-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&dir);
            Self(SlotStore::new(dir))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0.dir);
        }
    }

    #[test]
    fn slot_names() {
        let folder = Folder::new("names");
        let long = "x".repeat(65);
        for bad in [
            "", "CON", "nul", "Com1", "lpt9", "a/b", "..", "a.b", "a b", "\u{e9}", &long,
        ] {
            assert!(folder.0.write(bad, b"x").is_err(), "{bad}");
            assert!(folder.0.read(bad).is_err(), "{bad}");
            assert!(folder.0.delete(bad).is_err(), "{bad}");
        }
        // Nobody has made the folder for them.
        assert!(!folder.0.dir.exists());
        for good in ["quick", "com0", "com10", "console", "A-1_b", &long[1..]] {
            folder.0.write(good, good.as_bytes()).unwrap();
            assert_eq!(folder.0.read(good).unwrap(), good.as_bytes());
        }
        let e = folder.0.write("Quick", b"x").unwrap_err();
        assert!(e.contains("`quick`"), "{e}");
        assert!(folder.0.read("Quick").is_err());
        assert_eq!(folder.0.delete("Quick"), Ok(false));
        assert_eq!(folder.0.read("quick").unwrap(), b"quick");
        assert_eq!(folder.0.delete("quick"), Ok(true));
        assert_eq!(folder.0.delete("quick"), Ok(false));
    }

    #[test]
    fn the_17th_slot_is_refused_but_a_replacement_is_not() {
        let folder = Folder::new("full");
        for i in (0..MAX_SLOTS).rev() {
            folder.0.write(&format!("s{i:02}"), b"old").unwrap();
        }
        assert!(folder.0.write("more", b"x").is_err());
        folder.0.write("s07", b"new").unwrap();
        assert_eq!(folder.0.read("s07").unwrap(), b"new");
        let names = folder.0.names().unwrap();
        assert!(names.is_sorted() && names.len() == MAX_SLOTS);
        folder.0.delete("s03").unwrap();
        folder.0.write("more", b"x").unwrap();
        assert!(folder.0.write("s07", &vec![0; MAX_SAVE + 1]).is_err());
        assert_eq!(folder.0.read("s07").unwrap(), b"new");
        folder.0.write("s07", &vec![0; MAX_SAVE]).unwrap();
        std::fs::write(folder.0.file("s07"), vec![0; MAX_SAVE + 1]).unwrap();
        assert!(folder.0.read("s07").is_err());
    }

    #[test]
    fn a_leftover_tmp_is_ignored() {
        let folder = Folder::new("tmp");
        assert_eq!(folder.0.names(), Ok(Vec::new()));
        folder.0.write("one", b"x").unwrap();
        for other in [
            "one.v2save.tmp",
            "two.v2save.tmp",
            "notes.txt",
            "a b.v2save",
        ] {
            std::fs::write(folder.0.dir.join(other), b"half").unwrap();
        }
        assert_eq!(folder.0.names(), Ok(vec!["one".to_string()]));
        folder.0.write("one", b"y").unwrap();
        assert_eq!(folder.0.read("one").unwrap(), b"y");
    }

    #[test]
    fn two_games_do_not_write_at_once() {
        let folder = Folder::new("lock");
        folder.0.write("one", b"x").unwrap();
        let lock = folder.0.lock().unwrap();
        assert!(folder.0.write("one", b"y").unwrap_err().contains("another"));
        assert!(folder.0.delete("one").is_err());
        assert_eq!(folder.0.read("one").unwrap(), b"x");
        drop(lock);
        folder.0.write("one", b"y").unwrap();
    }

    #[test]
    fn every_system_has_its_folder() {
        let root = |os: &str, set: &[(&str, &str)]| {
            let find = |name: &str| set.iter().find(|v| v.0 == name);
            slot_root(|name| find(name).map(|v| PathBuf::from(v.1)), os)
        };
        let is = |path: &str| Some(PathBuf::from(path));
        let home = ("HOME", "/u");
        let mac = is("/u/Library/Application Support");
        assert_eq!(root("macos", &[home, ("XDG_DATA_HOME", "/x")]), mac);
        assert_eq!(root("linux", &[home]), is("/u/.local/share"));
        assert_eq!(root("linux", &[home, ("XDG_DATA_HOME", "/x")]), is("/x"));
        // A relative one does not count there.
        let odd = [home, ("XDG_DATA_HOME", "x")];
        assert_eq!(root("linux", &odd), is("/u/.local/share"));
        let windows = [home, ("LOCALAPPDATA", r"C:\Users\u\AppData\Local")];
        assert_eq!(root("windows", &windows), is(windows[1].1));
        assert_eq!(root("windows", &[home, ("LOCALAPPDATA", "")]), None);
        assert_eq!(root("linux", &[]), None);
    }
}
