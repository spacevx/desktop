use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

pub(crate) fn native_root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .context("the xtask crate has no parent directory")
}

pub(crate) fn repository_root() -> Result<PathBuf> {
    native_root()?
        .parent()
        .map(Path::to_path_buf)
        .context("the native workspace has no parent directory")
}
