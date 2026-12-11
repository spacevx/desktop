use std::path::{Path, PathBuf, absolute};

const APPLICATION_DATA_VARIABLE: &str = "APPDATA";
const HOME_LOCATIONS: [&[&str]; 5] = [
    &[".ssh"],
    &[".gnupg"],
    &[".config"],
    &[".config", "git"],
    &[".gitconfig"],
];
const APPLICATION_DATA_LOCATIONS: [&[&str]; 2] = [&[], &["gnupg"]];

fn lowercased(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().to_lowercase())
}

fn resolved(path: &Path) -> PathBuf {
    let absolute_path = absolute(path).unwrap_or_else(|_| path.to_path_buf());
    lowercased(&absolute_path.components().collect::<PathBuf>())
}

fn joined(base: &Path, components: &[&str]) -> PathBuf {
    components
        .iter()
        .fold(base.to_path_buf(), |path, component| path.join(component))
}

pub(crate) fn is_sensitive_destination(
    destination: &Path,
    home: Option<&Path>,
    application_data: Option<&Path>,
) -> bool {
    let destination = resolved(destination);
    let home = home.map(resolved);
    if home.as_ref() == Some(&destination) {
        return true;
    }
    let home_locations = home.iter().flat_map(|home| {
        HOME_LOCATIONS
            .iter()
            .map(move |components| joined(home, components))
    });
    let application_data = application_data.map(lowercased);
    let application_data_locations = application_data.iter().flat_map(|application_data| {
        APPLICATION_DATA_LOCATIONS
            .iter()
            .map(move |components| joined(application_data, components))
    });
    home_locations
        .chain(application_data_locations)
        .any(|sensitive| destination.starts_with(sensitive))
}

pub(crate) fn is_clone_path_sensitive(destination: &Path) -> bool {
    let home = std::env::home_dir();
    let application_data = std::env::var_os(APPLICATION_DATA_VARIABLE)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    is_sensitive_destination(destination, home.as_deref(), application_data.as_deref())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::is_sensitive_destination;

    const HOME: &str = r"C:\Users\Victim";
    const APPLICATION_DATA: &str = r"C:\Users\Victim\AppData\Roaming";

    fn is_sensitive(destination: &str) -> bool {
        is_sensitive_destination(
            Path::new(destination),
            Some(Path::new(HOME)),
            Some(Path::new(APPLICATION_DATA)),
        )
    }

    #[test]
    fn rejects_the_home_directory_itself_but_not_its_other_children() {
        assert!(is_sensitive(r"C:\Users\Victim"));
        assert!(is_sensitive(r"c:\users\victim\"));
        assert!(!is_sensitive(r"C:\Users\Victim\Documents\GitHub\desktop"));
    }

    #[test]
    fn rejects_credential_and_configuration_directories() {
        assert!(is_sensitive(r"C:\Users\Victim\.ssh"));
        assert!(is_sensitive(r"C:\Users\Victim\.SSH\malicious-clone"));
        assert!(is_sensitive(r"C:\Users\Victim\.gnupg\keys"));
        assert!(is_sensitive(r"C:\Users\Victim\.config"));
        assert!(is_sensitive(r"C:\Users\Victim\.config\git"));
        assert!(is_sensitive(r"C:\Users\Victim\.gitconfig"));
        assert!(!is_sensitive(r"C:\Users\Victim\.ssh-backup"));
    }

    #[test]
    fn rejects_the_application_data_directory() {
        assert!(is_sensitive(r"C:\Users\Victim\AppData\Roaming"));
        assert!(is_sensitive(r"C:\Users\Victim\AppData\Roaming\gnupg\x"));
        assert!(!is_sensitive(r"C:\Users\Victim\AppData\Local\clone"));
    }

    #[test]
    fn resolves_traversal_segments_before_comparing() {
        assert!(is_sensitive(r"C:\Users\Victim\Documents\..\.ssh\clone"));
        assert!(is_sensitive(r"C:/Users/Victim/Documents/../.ssh"));
    }
}
