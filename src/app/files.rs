//! Where the terminal's game keeps things: a file for each, in the folder the
//! platform has for a program's data.

use std::fs;
use std::io;
use std::path::PathBuf;

use etcetera::base_strategy::{BaseStrategy, choose_native_strategy};

use crate::game::{Item, Shelf};

/// A folder of files. When two programs keep their game in it, the last to write
/// wins.
#[derive(Debug)]
pub(super) struct Files {
    /// None when the platform names no home, and then nothing is kept.
    folder: Option<PathBuf>,
}

impl Files {
    /// This folder, or without one `sapien` where the platform keeps data, such as
    /// `~/.local/share/sapien`. It is made when something is first kept.
    pub fn new(folder: Option<PathBuf>) -> Self {
        let platform = || choose_native_strategy().ok();
        let usual = || platform().map(|platform| platform.data_dir().join("sapien"));
        Self {
            folder: folder.or_else(usual),
        }
    }

    /// The folder, if there is a place for one.
    pub fn folder(&self) -> Option<PathBuf> {
        self.folder.clone()
    }

    fn path(&self, item: Item) -> Option<PathBuf> {
        self.folder.as_ref().map(|folder| folder.join(item.name()))
    }

    /// Writes beside the old file and then takes its place, so a program that is
    /// stopped half way leaves the old one whole.
    fn replace(&self, item: Item, bytes: &[u8]) -> io::Result<()> {
        let folder = self.folder.as_ref().ok_or(io::ErrorKind::NotFound)?;
        fs::create_dir_all(folder)?;
        let path = folder.join(item.name());
        let beside = path.with_added_extension("new");
        fs::write(&beside, bytes)?;
        fs::rename(beside, path)
    }
}

impl Shelf for Files {
    fn read(&self, item: Item) -> Option<Vec<u8>> {
        fs::read(self.path(item)?).ok()
    }

    fn write(&mut self, item: Item, bytes: &[u8]) -> bool {
        self.replace(item, bytes).is_ok()
    }

    fn clear(&mut self, item: Item) {
        if let Some(path) = self.path(item) {
            // It fails when there is none, which is what was asked for.
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_kept_replaced_and_removed_in_a_folder_made_for_it() {
        let root = std::env::temp_dir().join(format!("sapien-test-{}", std::process::id()));
        let mut files = Files::new(Some(root.join("sapien")));
        assert_eq!(files.read(Item::Game), None);
        files.clear(Item::Game);
        for bytes in [&b"a longer one"[..], b"\0short"] {
            assert!(files.write(Item::Game, bytes));
            assert_eq!(files.read(Item::Game).as_deref(), Some(bytes));
        }
        assert!(files.write(Item::Settings, b"loud"));
        files.clear(Item::Game);
        assert_eq!(files.read(Item::Game), None);
        assert_eq!(files.read(Item::Settings).as_deref(), Some(&b"loud"[..]));
        let left: Vec<_> = fs::read_dir(root.join("sapien")).unwrap().collect();
        assert_eq!(left.len(), 1, "{left:?}");

        // Where a file is in the folder's place, and where there is no home.
        let blocked = Some(root.join("sapien/settings.ron"));
        for folder in [blocked, None] {
            let mut files = Files { folder };
            assert!(!files.write(Item::Game, b"lost"));
            assert_eq!(files.read(Item::Game), None);
        }
        fs::remove_dir_all(root).unwrap();
    }
}
