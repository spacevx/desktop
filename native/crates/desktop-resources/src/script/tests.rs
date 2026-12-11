use std::path::Path;

use super::{FileVersion, Manifest, ResourceDescription, resource_script};

fn description(manifest: Manifest) -> ResourceDescription<'static> {
    ResourceDescription {
        file_description: "GitHub Desktop Native",
        original_filename: "GitHub Desktop Native.exe",
        icon: Path::new(r"C:\work\assets\windows\icon-logo.ico"),
        version: FileVersion::parse("1.2.3").unwrap(),
        manifest,
    }
}

#[test]
fn parses_the_package_version() {
    assert_eq!(
        FileVersion::parse("0.1.0").unwrap(),
        FileVersion {
            major: 0,
            minor: 1,
            patch: 0
        }
    );
    assert_eq!(
        FileVersion::parse("2.10.4-beta.1").unwrap(),
        FileVersion {
            major: 2,
            minor: 10,
            patch: 4
        }
    );
    assert!(FileVersion::parse("1.2").is_err());
    assert!(FileVersion::parse("1.2.3.4").is_err());
    assert!(FileVersion::parse("1.x.3").is_err());
}

#[test]
fn describes_the_icon_and_the_version() {
    let script = resource_script(&description(Manifest::Inherited));
    assert!(script.contains(r#"1 ICON "C:\\work\\assets\\windows\\icon-logo.ico""#));
    assert!(script.contains("FILEVERSION 1,2,3,0\n"));
    assert!(script.contains("PRODUCTVERSION 1,2,3,0\n"));
    assert!(script.contains(r#"VALUE "ProductName", "GitHub Desktop Native""#));
    assert!(script.contains(r#"VALUE "CompanyName", "GitHub, Inc.""#));
    assert!(script.contains(r#"VALUE "FileVersion", "1.2.3.0""#));
    assert!(script.contains(r#"VALUE "OriginalFilename", "GitHub Desktop Native.exe""#));
    assert!(script.contains(r#"VALUE "Translation", 0x409, 1200"#));
    assert!(!script.contains("desktop.manifest"));
}

#[test]
fn adds_a_manifest_only_when_asked() {
    let script = resource_script(&description(Manifest::AsInvoker));
    assert!(script.contains("1 24 \"desktop.manifest\"\n"));
}
