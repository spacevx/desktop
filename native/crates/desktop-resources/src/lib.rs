mod script;

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use thiserror::Error;

pub use script::{FileVersion, Manifest, ResourceDescription, resource_script};

pub const COMPANY_NAME: &str = "GitHub, Inc.";
pub const PRODUCT_NAME: &str = "GitHub Desktop Native";

#[derive(Debug, Error)]
pub enum ResourceError {
    #[error("the version `{0}` is not a MAJOR.MINOR.PATCH version")]
    InvalidVersion(String),
    #[error("the build script variable {0} is missing")]
    MissingVariable(&'static str),
    #[error("cannot write the resource script: {0}")]
    Io(#[from] io::Error),
    #[error("cannot compile the resource script: {0}")]
    Compilation(String),
}

fn variable(name: &'static str) -> Result<String, ResourceError> {
    std::env::var(name).map_err(|_| ResourceError::MissingVariable(name))
}

pub fn workspace_asset(name: &str) -> Result<PathBuf, ResourceError> {
    let manifest = PathBuf::from(variable("CARGO_MANIFEST_DIR")?);
    let workspace = manifest
        .ancestors()
        .nth(2)
        .ok_or(ResourceError::MissingVariable("CARGO_MANIFEST_DIR"))?;
    Ok(workspace.join("assets").join("windows").join(name))
}

pub fn package_version() -> Result<FileVersion, ResourceError> {
    FileVersion::parse(&variable("CARGO_PKG_VERSION")?)
}

pub fn out_directory() -> Result<PathBuf, ResourceError> {
    Ok(PathBuf::from(variable("OUT_DIR")?))
}

pub fn directive(text: &str) -> Result<(), ResourceError> {
    writeln!(io::stdout().lock(), "cargo:{text}")?;
    Ok(())
}

fn announce(path: &Path) -> Result<(), ResourceError> {
    directive(&format!("rerun-if-changed={}", path.display()))
}

pub fn embed(description: &ResourceDescription<'_>) -> Result<(), ResourceError> {
    let out_directory = out_directory()?;
    announce(description.icon)?;
    let script_path = out_directory.join("desktop-resources.rc");
    fs::write(&script_path, resource_script(description))?;
    if let Manifest::AsInvoker = description.manifest {
        let manifest_path = out_directory.join("desktop.manifest");
        fs::write(&manifest_path, script::AS_INVOKER_MANIFEST)?;
    }
    embed_resource::compile(&script_path, embed_resource::NONE)
        .manifest_optional()
        .map_err(|error| ResourceError::Compilation(error.to_string()))
}
