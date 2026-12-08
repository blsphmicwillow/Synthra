//! Library half of `cargo xtask`, so each tool is unit-tested.

pub mod docs;
pub mod feed;
pub mod plugins;
pub mod sign;
pub mod wav;

use std::path::{Path, PathBuf};

/// The repository root (two levels above this crate).
pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

/// `--flag value` pairs and positional arguments. Every `--flag` takes a value.
pub struct Args(Vec<String>);

impl Args {
    pub fn new(args: Vec<String>) -> Self {
        Self(args)
    }

    pub fn value(&self, flag: &str) -> Option<&str> {
        let i = self.0.iter().position(|a| a == flag)?;
        self.0.get(i + 1).map(String::as_str)
    }

    pub fn positional(&self) -> Vec<&str> {
        let mut out = Vec::new();
        let mut it = self.0.iter();
        while let Some(a) = it.next() {
            if a.starts_with("--") {
                it.next();
            } else {
                out.push(a.as_str());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_flags_and_positionals() {
        let a = Args::new(
            ["a.gz", "--app-version", "1.2.0", "b.gz"]
                .map(String::from)
                .to_vec(),
        );
        assert_eq!(a.value("--app-version"), Some("1.2.0"));
        assert_eq!(a.value("--pubkey"), None);
        assert_eq!(a.positional(), vec!["a.gz", "b.gz"]);
    }
}
