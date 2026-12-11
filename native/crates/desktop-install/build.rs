use desktop_resources::{
    Manifest, ResourceDescription, ResourceError, embed, package_version, workspace_asset,
};

fn main() -> Result<(), ResourceError> {
    let icon = workspace_asset("icon-logo.ico")?;
    embed(&ResourceDescription {
        file_description: "GitHub Desktop Native Uninstaller",
        original_filename: "uninstall.exe",
        icon: &icon,
        version: package_version()?,
        manifest: Manifest::AsInvoker,
    })
}
