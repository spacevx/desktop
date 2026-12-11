use std::path::PathBuf;

pub(crate) fn path_option(options: &[String], name: &str) -> Option<PathBuf> {
    let mut remaining = options.iter();
    while let Some(option) = remaining.next() {
        if option == name {
            return remaining.next().map(PathBuf::from);
        }
    }
    None
}
