//! A folder of its own for a test that writes files, deleted when the test ends.

use std::path::{Path, PathBuf};

pub struct TestFolder(PathBuf);

impl TestFolder {
    /// An empty folder for the test `name`, which must be unique among the tests.
    pub fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("better-clickup-test-{}-{name}", std::process::id()));
        // Left over by a run that was killed.
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("the folder of the test is created");
        Self(folder)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        // The folder is in the temporary folder of the system, which is cleaned anyway.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
