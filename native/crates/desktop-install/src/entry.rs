use std::path::Path;

use crate::{Locations, PRODUCT_NAME, PUBLISHER};

pub const UNINSTALL_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\GitHubDesktopNative";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryValue {
    Text(String),
    Number(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UninstallEntry {
    pub key: &'static str,
    pub values: Vec<(&'static str, RegistryValue)>,
}

impl UninstallEntry {
    pub fn value(&self, name: &str) -> Option<&RegistryValue> {
        self.values
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, value)| value)
    }
}

fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

fn text(value: impl Into<String>) -> RegistryValue {
    RegistryValue::Text(value.into())
}

pub fn uninstall_entry(locations: &Locations, version: &str, size_in_kib: u32) -> UninstallEntry {
    let uninstaller = quoted(&locations.uninstaller());
    UninstallEntry {
        key: UNINSTALL_KEY,
        values: vec![
            ("DisplayName", text(PRODUCT_NAME)),
            (
                "DisplayIcon",
                text(format!("{},0", locations.executable().display())),
            ),
            ("DisplayVersion", text(version)),
            ("Publisher", text(PUBLISHER)),
            (
                "InstallLocation",
                text(locations.install_root.display().to_string()),
            ),
            (
                "UninstallString",
                text(format!("{uninstaller} --uninstall")),
            ),
            (
                "QuietUninstallString",
                text(format!("{uninstaller} --uninstall --silent")),
            ),
            ("EstimatedSize", RegistryValue::Number(size_in_kib)),
            ("NoModify", RegistryValue::Number(1)),
            ("NoRepair", RegistryValue::Number(1)),
        ],
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{RegistryValue, UNINSTALL_KEY, UninstallEntry, uninstall_entry};
    use crate::Locations;

    const ROOT: &str = r"C:\Users\mona\AppData\Local\GitHubDesktopNative";

    fn locations() -> Locations {
        Locations {
            install_root: PathBuf::from(ROOT),
            programs: PathBuf::from(r"C:\Users\mona\Start Menu\Programs"),
            desktop: PathBuf::from(r"C:\Users\mona\Desktop"),
        }
    }

    fn text_of<'a>(entry: &'a UninstallEntry, name: &str) -> Option<&'a str> {
        match entry.value(name)? {
            RegistryValue::Text(text) => Some(text),
            RegistryValue::Number(_) => None,
        }
    }

    fn number_of(entry: &UninstallEntry, name: &str) -> Option<u32> {
        match entry.value(name)? {
            RegistryValue::Number(number) => Some(*number),
            RegistryValue::Text(_) => None,
        }
    }

    #[test]
    fn describes_the_installed_app() {
        let entry = uninstall_entry(&locations(), "0.1.0", 2048);
        assert_eq!(
            UNINSTALL_KEY,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\GitHubDesktopNative"
        );
        assert_eq!(entry.key, UNINSTALL_KEY);
        assert_eq!(
            text_of(&entry, "DisplayName"),
            Some("GitHub Desktop Native")
        );
        assert_eq!(
            text_of(&entry, "DisplayIcon"),
            Some(format!(r"{ROOT}\GitHub Desktop Native.exe,0").as_str())
        );
        assert_eq!(text_of(&entry, "DisplayVersion"), Some("0.1.0"));
        assert_eq!(text_of(&entry, "Publisher"), Some("GitHub, Inc."));
        assert_eq!(text_of(&entry, "InstallLocation"), Some(ROOT));
        assert_eq!(number_of(&entry, "EstimatedSize"), Some(2048));
        assert_eq!(number_of(&entry, "NoModify"), Some(1));
        assert_eq!(number_of(&entry, "NoRepair"), Some(1));
        assert_eq!(entry.value("Unknown"), None);
    }

    #[test]
    fn uninstalls_through_the_installed_uninstaller() {
        let entry = uninstall_entry(&locations(), "0.1.0", 0);
        assert_eq!(
            text_of(&entry, "UninstallString"),
            Some(format!(r#""{ROOT}\uninstall.exe" --uninstall"#).as_str())
        );
        assert_eq!(
            text_of(&entry, "QuietUninstallString"),
            Some(format!(r#""{ROOT}\uninstall.exe" --uninstall --silent"#).as_str())
        );
    }
}
