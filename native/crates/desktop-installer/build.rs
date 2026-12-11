use std::{fs, path::PathBuf};

use desktop_resources::{
    Manifest, ResourceDescription, ResourceError, directive, embed, out_directory, package_version,
    workspace_asset,
};

const PAYLOAD_VARIABLE: &str = "DESKTOP_INSTALLER_PAYLOAD";

fn payload() -> Result<PathBuf, ResourceError> {
    directive(&format!("rerun-if-env-changed={PAYLOAD_VARIABLE}"))?;
    if let Some(path) = std::env::var_os(PAYLOAD_VARIABLE) {
        return Ok(PathBuf::from(path));
    }
    let empty = out_directory()?.join("empty-payload.tar.gz");
    fs::write(&empty, [])?;
    Ok(empty)
}

fn main() -> Result<(), ResourceError> {
    let payload = payload()?;
    directive(&format!("rerun-if-changed={}", payload.display()))?;
    directive(&format!(
        "rustc-env=DESKTOP_INSTALLER_PAYLOAD_PATH={}",
        payload.display()
    ))?;
    let splash = workspace_asset("installer-splash.gif")?;
    directive(&format!("rerun-if-changed={}", splash.display()))?;
    directive(&format!(
        "rustc-env=DESKTOP_INSTALLER_SPLASH_PATH={}",
        splash.display()
    ))?;
    let icon = workspace_asset("icon-logo.ico")?;
    embed(&ResourceDescription {
        file_description: "GitHub Desktop Native Setup",
        original_filename: "GitHub Desktop Native Setup.exe",
        icon: &icon,
        version: package_version()?,
        manifest: Manifest::Inherited,
    })
}
