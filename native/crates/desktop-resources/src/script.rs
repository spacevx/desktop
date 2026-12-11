use std::path::Path;

use crate::{COMPANY_NAME, PRODUCT_NAME, ResourceError};

pub(crate) const AS_INVOKER_MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
    <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
        <security>
            <requestedPrivileges>
                <requestedExecutionLevel level="asInvoker" uiAccess="false" />
            </requestedPrivileges>
        </security>
    </trustInfo>
    <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
        <application>
            <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}" />
        </application>
    </compatibility>
    <dependency>
        <dependentAssembly>
            <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" />
        </dependentAssembly>
    </dependency>
</assembly>
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl FileVersion {
    pub fn parse(version: &str) -> Result<Self, ResourceError> {
        let invalid = || ResourceError::InvalidVersion(version.to_owned());
        let core = version.split(['-', '+']).next().unwrap_or(version);
        let mut parts = core.split('.').map(str::parse::<u16>);
        let (Some(Ok(major)), Some(Ok(minor)), Some(Ok(patch)), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(invalid());
        };
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    fn numeric(self) -> String {
        format!("{},{},{},0", self.major, self.minor, self.patch)
    }

    fn text(self) -> String {
        format!("{}.{}.{}.0", self.major, self.minor, self.patch)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manifest {
    Inherited,
    AsInvoker,
}

#[derive(Clone, Copy, Debug)]
pub struct ResourceDescription<'a> {
    pub file_description: &'a str,
    pub original_filename: &'a str,
    pub icon: &'a Path,
    pub version: FileVersion,
    pub manifest: Manifest,
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\"\""))
}

fn string_value(name: &str, value: &str) -> String {
    format!("            VALUE {}, {}\n", quoted(name), quoted(value))
}

fn string_table(description: &ResourceDescription<'_>) -> String {
    let version = description.version.text();
    [
        ("CompanyName", COMPANY_NAME),
        ("FileDescription", description.file_description),
        ("FileVersion", version.as_str()),
        ("InternalName", PRODUCT_NAME),
        ("LegalCopyright", "Copyright \u{a9} GitHub, Inc."),
        ("OriginalFilename", description.original_filename),
        ("ProductName", PRODUCT_NAME),
        ("ProductVersion", version.as_str()),
    ]
    .into_iter()
    .map(|(name, value)| string_value(name, value))
    .collect()
}

pub fn resource_script(description: &ResourceDescription<'_>) -> String {
    let numeric = description.version.numeric();
    let icon = quoted(&description.icon.to_string_lossy());
    let manifest = match description.manifest {
        Manifest::Inherited => String::new(),
        Manifest::AsInvoker => "1 24 \"desktop.manifest\"\n".to_owned(),
    };
    format!(
        "#pragma code_page(65001)\n\
         1 ICON {icon}\n\
         {manifest}\
         1 VERSIONINFO\n\
         FILEVERSION {numeric}\n\
         PRODUCTVERSION {numeric}\n\
         FILEOS 0x40004\n\
         FILETYPE 0x1\n\
         BEGIN\n    \
             BLOCK \"StringFileInfo\"\n    \
             BEGIN\n        \
                 BLOCK \"040904b0\"\n        \
                 BEGIN\n\
         {strings}        \
                 END\n    \
             END\n    \
             BLOCK \"VarFileInfo\"\n    \
             BEGIN\n        \
                 VALUE \"Translation\", 0x409, 1200\n    \
             END\n\
         END\n",
        strings = string_table(description),
    )
}

#[cfg(test)]
mod tests;
