//! Writing a file whole or not at all: a launch that stops halfway through a write leaves the
//! file as it was, never half of it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Writes `content` to `file` whole or not at all: beside it first, then in its place. The
/// folder of `file` is made when it is missing.
pub fn write_atomically(file: &Path, content: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let beside = beside(file);
    std::fs::write(&beside, content)?;
    std::fs::rename(&beside, file)
}

/// Where `file` is written first: beside it, its name ending in `.part`.
fn beside(file: &Path) -> PathBuf {
    let mut name = OsString::from(file.as_os_str());
    name.push(".part");
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::test_folder::TestFolder;

    #[test]
    fn writes_the_file_in_a_folder_it_makes() {
        let folder = TestFolder::new("atomic-file-new-folder");
        let file = folder.path().join("nested").join("kept.json");

        write_atomically(&file, b"{}").expect("the file writes");

        assert_eq!(std::fs::read(&file).expect("the file reads"), b"{}");
    }

    #[test]
    fn leaves_nothing_beside_the_file_it_wrote() {
        let folder = TestFolder::new("atomic-file-nothing-beside");
        let file = folder.path().join("kept.json");

        write_atomically(&file, b"{}").expect("the file writes");

        assert!(!beside(&file).exists());
    }
}
