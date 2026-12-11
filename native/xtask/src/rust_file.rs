use std::{fs, path::Path, process::Command};

use anyhow::{Context, Result, bail};

pub(crate) fn write_formatted(path: &Path, source: &str) -> Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)
            .with_context(|| format!("cannot create {}", directory.display()))?;
    }
    fs::write(path, source).with_context(|| format!("cannot write {}", path.display()))?;
    let status = Command::new("rustfmt")
        .args(["--edition", "2024"])
        .arg(path)
        .status()
        .context("cannot run rustfmt")?;
    if !status.success() {
        bail!("rustfmt failed on {}", path.display());
    }
    Ok(())
}
