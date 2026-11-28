//! A folder of its own for each test that touches files, removed when the test ends.

use std::path::{Path, PathBuf};

#[derive(Debug)]
pub(crate) struct TestFolder(PathBuf);

impl TestFolder {
    /// Named after the process and the test, which nextest runs one per process; a test makes one folder.
    pub(crate) fn new() -> Self {
        let thread = std::thread::current();
        let test: String = thread
            .name()
            .unwrap_or("test")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' })
            .collect();
        let path = std::env::temp_dir().join(format!("jda-{}-{test}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    pub(crate) fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub(crate) fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        // A folder left behind by a failed test is harmless in the temp folder.
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            tracing::debug!(error = %error, "test folder not removed");
        }
    }
}
