mod catalog;
mod lookup;

use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub use self::lookup::{
    FoundEditor, SelectedEditor, find_editor_or_default, selected_editor_after_detection,
};
use super::{
    paths::join_normalized,
    probe::{Probe, RegistryRoot, RegistryValue, plain_string_of},
};

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const WOW64_UNINSTALL: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
const DISPLAY_NAME: &str = "DisplayName";
const PUBLISHER: &str = "Publisher";
const TOOLBOX_PREFIX: &str = "JetBrains Toolbox (";
const TOOLBOX_PUBLISHER: &str = "JetBrains s.r.o.";
const JETBRAINS_YEARS: i64 = 2;
const JETBRAINS_MAJOR_RELEASES: u32 = 5;
const JETBRAINS_MINOR_RELEASES: u32 = 5;
const SECONDS_PER_DAY: u64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyScope {
    CurrentUser,
    LocalMachine,
    Wow64LocalMachine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct UninstallKey(KeyScope, &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeySource {
    Fixed(&'static [UninstallKey]),
    JetBrains(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExecutableSource {
    InstallLocation(&'static [&'static [&'static str]]),
    UninstallString(&'static [&'static [&'static str]]),
    DisplayIcon,
}

impl ExecutableSource {
    const fn value_name(self) -> &'static str {
        match self {
            Self::InstallLocation(_) => "InstallLocation",
            Self::UninstallString(_) => "UninstallString",
            Self::DisplayIcon => "DisplayIcon",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EditorDefinition {
    name: &'static str,
    keys: KeySource,
    location: ExecutableSource,
    display_names: &'static [&'static str],
    publishers: &'static [&'static str],
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RegistryKey {
    root: RegistryRoot,
    path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Candidate {
    name: String,
    keys: Vec<RegistryKey>,
    location: ExecutableSource,
    display_names: Vec<String>,
    publishers: Vec<String>,
}

fn uninstall_key(UninstallKey(scope, name): UninstallKey) -> RegistryKey {
    let (root, parent) = match scope {
        KeyScope::CurrentUser => (RegistryRoot::CurrentUser, UNINSTALL),
        KeyScope::LocalMachine => (RegistryRoot::LocalMachine, UNINSTALL),
        KeyScope::Wow64LocalMachine => (RegistryRoot::LocalMachine, WOW64_UNINSTALL),
    };
    RegistryKey {
        root,
        path: format!(r"{parent}\{name}"),
    }
}

fn jetbrains_keys(product: &str, year: i64) -> Vec<RegistryKey> {
    let mut keys = Vec::new();
    for release_year in year - JETBRAINS_YEARS..=year {
        for major in 1..=JETBRAINS_MAJOR_RELEASES {
            for minor in 0..=JETBRAINS_MINOR_RELEASES {
                let name = if minor > 0 {
                    format!("{product} {release_year}.{major}.{minor}")
                } else {
                    format!("{product} {release_year}.{major}")
                };
                keys.push(RegistryKey {
                    root: RegistryRoot::LocalMachine,
                    path: format!(r"{WOW64_UNINSTALL}\{name}"),
                });
                keys.push(RegistryKey {
                    root: RegistryRoot::CurrentUser,
                    path: format!(r"{UNINSTALL}\{name}"),
                });
            }
        }
    }
    keys.reverse();
    keys
}

fn year_of_days(days: i64) -> i64 {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let year = year_of_era + era * 400;
    if month_index >= 10 { year + 1 } else { year }
}

fn current_year() -> i64 {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    year_of_days(i64::try_from(seconds / SECONDS_PER_DAY).unwrap_or_default())
}

fn candidate(definition: &EditorDefinition, year: i64) -> Candidate {
    let keys = match definition.keys {
        KeySource::Fixed(keys) => keys.iter().copied().map(uninstall_key).collect(),
        KeySource::JetBrains(product) => jetbrains_keys(product, year),
    };
    Candidate {
        name: definition.name.to_owned(),
        keys,
        location: definition.location,
        display_names: definition
            .display_names
            .iter()
            .map(|name| (*name).to_owned())
            .collect(),
        publishers: definition
            .publishers
            .iter()
            .map(|name| (*name).to_owned())
            .collect(),
    }
}

fn toolbox_name(key: &str) -> Option<&str> {
    let after_prefix = key.strip_prefix(TOOLBOX_PREFIX)?;
    let closing = after_prefix.rfind(')')?;
    key.get(..TOOLBOX_PREFIX.len() + closing + 1)
}

fn toolbox_candidates(probe: &dyn Probe) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    for parent in [UNINSTALL, WOW64_UNINSTALL] {
        for key in probe.subkeys(RegistryRoot::CurrentUser, parent) {
            let Some(name) = toolbox_name(&key) else {
                continue;
            };
            let path = format!(r"{parent}\{key}");
            let values = probe.values(RegistryRoot::CurrentUser, &path);
            let Some(display_name) = plain_string_of(&values, DISPLAY_NAME)
                .filter(|display_name| !display_name.is_empty())
            else {
                log::debug!("Missing DisplayName for registry key {path}");
                continue;
            };
            candidates.push(Candidate {
                name: name.to_owned(),
                keys: vec![RegistryKey {
                    root: RegistryRoot::CurrentUser,
                    path,
                }],
                location: ExecutableSource::DisplayIcon,
                display_names: vec![display_name.to_owned()],
                publishers: vec![TOOLBOX_PUBLISHER.to_owned()],
            });
        }
    }
    candidates
}

fn executable_from_display_icon(value: &str) -> PathBuf {
    let path = value.split(',').next().unwrap_or_default();
    PathBuf::from(path.replace('"', ""))
}

fn executable_paths(location: ExecutableSource, value: &str) -> Vec<PathBuf> {
    match location {
        ExecutableSource::DisplayIcon => vec![executable_from_display_icon(value)],
        ExecutableSource::InstallLocation(paths) | ExecutableSource::UninstallString(paths) => {
            paths
                .iter()
                .map(|parts| join_normalized(value, parts))
                .collect()
        }
    }
}

fn value_or_empty<'a>(values: &'a [RegistryValue], name: &str) -> &'a str {
    plain_string_of(values, name).unwrap_or_default()
}

fn find_application(probe: &dyn Probe, candidate: &Candidate) -> Option<PathBuf> {
    for key in &candidate.keys {
        let values = probe.values(key.root, &key.path);
        if values.is_empty() {
            continue;
        }
        let display_name = value_or_empty(&values, DISPLAY_NAME);
        let publisher = value_or_empty(&values, PUBLISHER);
        let is_expected = candidate
            .display_names
            .iter()
            .any(|prefix| display_name.starts_with(prefix.as_str()))
            && candidate.publishers.iter().any(|name| name == publisher);
        if !is_expected {
            log::debug!("Unexpected registry entries for {}", candidate.name);
            continue;
        }
        let location = value_or_empty(&values, candidate.location.value_name());
        for path in executable_paths(candidate.location, location) {
            if probe.exists(&path) {
                return Some(path);
            }
            log::debug!(
                "Executable for {} not found at '{}'",
                candidate.name,
                path.display()
            );
        }
    }
    None
}

pub(crate) fn detect_editors(probe: &dyn Probe) -> Vec<FoundEditor> {
    let year = current_year();
    catalog::editors()
        .map(|definition| candidate(definition, year))
        .chain(toolbox_candidates(probe))
        .filter_map(|candidate| {
            find_application(probe, &candidate).map(|path| FoundEditor {
                editor: candidate.name,
                path,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
