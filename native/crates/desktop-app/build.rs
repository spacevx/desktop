use desktop_resources::{
    Manifest, PRODUCT_NAME, ResourceDescription, ResourceError, embed, package_version,
    workspace_asset,
};

fn main() -> Result<(), ResourceError> {
    let icon = workspace_asset("icon-logo.ico")?;
    embed(&ResourceDescription {
        file_description: PRODUCT_NAME,
        original_filename: "GitHub Desktop Native.exe",
        icon: &icon,
        version: package_version()?,
        manifest: Manifest::Inherited,
    })
}
