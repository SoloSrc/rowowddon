//! Helpers shared by the unit tests of several modules.

use std::fs;
use std::path::PathBuf;

/// A fresh, empty temporary folder that is deleted when dropped.
pub struct TempDir(pub PathBuf);

impl TempDir {
    /// `name` must be unique among tests, because tests run in parallel.
    pub fn new(name: &str) -> TempDir {
        let path =
            std::env::temp_dir().join(format!("rowowddon-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
