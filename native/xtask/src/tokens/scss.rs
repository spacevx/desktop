use std::{
    fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Result, anyhow};
use grass::{Fs, Options, OutputStyle};

const ENTRY: &str = "@import 'variables';\n@import 'themes/dark';\n";
const PACKAGE_ALIAS: &str = "~primer-support";

#[derive(Debug)]
struct PackageFileSystem<'a> {
    primer_support: &'a Path,
}

impl PackageFileSystem<'_> {
    fn resolve(&self, path: &Path) -> PathBuf {
        let mut components = path.components();
        while let Some(component) = components.next() {
            if component.as_os_str() == PACKAGE_ALIAS {
                return self.primer_support.join(components.as_path());
            }
        }
        path.to_path_buf()
    }
}

impl Fs for PackageFileSystem<'_> {
    fn is_dir(&self, path: &Path) -> bool {
        self.resolve(path).is_dir()
    }

    fn is_file(&self, path: &Path) -> bool {
        self.resolve(path).is_file()
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        fs::read(self.resolve(path))
    }
}

pub(crate) fn compile(styles: &Path, primer_support: &Path) -> Result<String> {
    let file_system = PackageFileSystem { primer_support };
    let options = Options::default()
        .fs(&file_system)
        .load_path(styles)
        .quiet(true)
        .style(OutputStyle::Expanded);
    grass::from_string(ENTRY, &options)
        .map_err(|error| anyhow!("cannot compile {}: {error}", styles.display()))
}
