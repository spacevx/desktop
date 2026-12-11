use std::{
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

use windows_registry::{CLASSES_ROOT, CURRENT_USER, Key, LOCAL_MACHINE, Type, Value};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum RegistryRoot {
    CurrentUser,
    LocalMachine,
    ClassesRoot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RegistryData {
    String(String),
    ExpandString(String),
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RegistryValue {
    pub(crate) name: String,
    pub(crate) data: RegistryData,
}

impl RegistryValue {
    pub(crate) fn plain_string(&self) -> Option<&str> {
        match &self.data {
            RegistryData::String(text) => Some(text),
            RegistryData::ExpandString(_) | RegistryData::Other => None,
        }
    }
}

pub(crate) fn plain_string_of<'a>(values: &'a [RegistryValue], name: &str) -> Option<&'a str> {
    values
        .iter()
        .find(|value| value.name == name)
        .and_then(RegistryValue::plain_string)
}

pub(crate) trait Probe {
    fn values(&self, root: RegistryRoot, path: &str) -> Vec<RegistryValue>;

    fn subkeys(&self, root: RegistryRoot, path: &str) -> Vec<String>;

    fn exists(&self, path: &Path) -> bool;

    fn variable(&self, name: &str) -> Option<String>;

    fn succeeds(&self, program: &Path, arguments: &[&str]) -> bool;
}

pub(crate) struct SystemProbe;

const fn root_key(root: RegistryRoot) -> &'static Key {
    match root {
        RegistryRoot::CurrentUser => CURRENT_USER,
        RegistryRoot::LocalMachine => LOCAL_MACHINE,
        RegistryRoot::ClassesRoot => CLASSES_ROOT,
    }
}

fn registry_data(value: Value) -> RegistryData {
    match value.ty() {
        Type::String => String::try_from(value).map_or(RegistryData::Other, RegistryData::String),
        Type::ExpandString => {
            String::try_from(value).map_or(RegistryData::Other, RegistryData::ExpandString)
        }
        Type::U32 | Type::U64 | Type::MultiString | Type::Bytes | Type::Other(_) => {
            RegistryData::Other
        }
    }
}

impl Probe for SystemProbe {
    fn values(&self, root: RegistryRoot, path: &str) -> Vec<RegistryValue> {
        let Ok(key) = root_key(root).open(path) else {
            return Vec::new();
        };
        let Ok(values) = key.values() else {
            return Vec::new();
        };
        values
            .map(|(name, value)| RegistryValue {
                name,
                data: registry_data(value),
            })
            .collect()
    }

    fn subkeys(&self, root: RegistryRoot, path: &str) -> Vec<String> {
        root_key(root)
            .open(path)
            .and_then(|key| key.keys().map(Iterator::collect))
            .unwrap_or_default()
    }

    fn exists(&self, path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok()
    }

    fn variable(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|value| !value.is_empty())
    }

    fn succeeds(&self, program: &Path, arguments: &[&str]) -> bool {
        Command::new(program)
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .is_ok_and(|status| status.success())
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use std::{
        collections::{HashMap, HashSet},
        path::{Path, PathBuf},
    };

    use super::{Probe, RegistryData, RegistryRoot, RegistryValue};

    #[derive(Default)]
    pub(crate) struct FakeProbe {
        pub(crate) values: HashMap<(RegistryRoot, String), Vec<RegistryValue>>,
        pub(crate) subkeys: HashMap<(RegistryRoot, String), Vec<String>>,
        pub(crate) files: HashSet<PathBuf>,
        pub(crate) variables: HashMap<String, String>,
        pub(crate) successful: HashSet<PathBuf>,
    }

    impl FakeProbe {
        pub(crate) fn key(&mut self, root: RegistryRoot, path: &str, values: &[(&str, &str)]) {
            let values = values
                .iter()
                .map(|(name, data)| RegistryValue {
                    name: (*name).to_owned(),
                    data: RegistryData::String((*data).to_owned()),
                })
                .collect();
            self.values.insert((root, path.to_owned()), values);
        }

        pub(crate) fn file(&mut self, path: &str) {
            self.files.insert(PathBuf::from(path));
        }

        pub(crate) fn set_variable(&mut self, name: &str, value: &str) {
            self.variables.insert(name.to_owned(), value.to_owned());
        }
    }

    impl Probe for FakeProbe {
        fn values(&self, root: RegistryRoot, path: &str) -> Vec<RegistryValue> {
            self.values
                .get(&(root, path.to_owned()))
                .cloned()
                .unwrap_or_default()
        }

        fn subkeys(&self, root: RegistryRoot, path: &str) -> Vec<String> {
            self.subkeys
                .get(&(root, path.to_owned()))
                .cloned()
                .unwrap_or_default()
        }

        fn exists(&self, path: &Path) -> bool {
            self.files.contains(path)
        }

        fn variable(&self, name: &str) -> Option<String> {
            self.variables.get(name).cloned()
        }

        fn succeeds(&self, program: &Path, _arguments: &[&str]) -> bool {
            self.successful.contains(program)
        }
    }
}
