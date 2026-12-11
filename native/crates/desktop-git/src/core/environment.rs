use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
};

#[derive(Clone, Debug, Default)]
pub struct EnvironmentMap {
    variables: BTreeMap<String, (OsString, OsString)>,
}

fn normalized(key: &OsStr) -> String {
    key.to_string_lossy().to_uppercase()
}

impl EnvironmentMap {
    pub fn from_process() -> Self {
        let mut map = Self::default();
        for (key, value) in std::env::vars_os() {
            map.set(key, value);
        }
        map
    }

    pub fn set(&mut self, key: impl Into<OsString>, value: impl Into<OsString>) {
        let key = key.into();
        self.variables.insert(normalized(&key), (key, value.into()));
    }

    pub fn remove(&mut self, key: impl AsRef<OsStr>) {
        self.variables.remove(&normalized(key.as_ref()));
    }

    pub fn get(&self, key: impl AsRef<OsStr>) -> Option<&OsStr> {
        self.variables
            .get(&normalized(key.as_ref()))
            .map(|(_, value)| value.as_os_str())
    }

    pub fn contains(&self, key: impl AsRef<OsStr>) -> bool {
        self.variables.contains_key(&normalized(key.as_ref()))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&OsStr, &OsStr)> {
        self.variables
            .values()
            .map(|(key, value)| (key.as_os_str(), value.as_os_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::EnvironmentMap;

    #[test]
    fn treats_names_as_case_insensitive() {
        let mut map = EnvironmentMap::default();
        map.set("Path", "first");
        map.set("PATH", "second");
        assert_eq!(map.iter().count(), 1);
        assert_eq!(map.get("path").unwrap(), "second");
        map.remove("pAtH");
        assert!(!map.contains("PATH"));
    }
}
