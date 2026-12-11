use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

pub(crate) const LOGIN_SHELL_ARGUMENTS: &str = "-ilc";
pub(crate) const DEFAULT_PATH_EXTENSIONS: &str =
    ".COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC";
const GIT_FOR_WINDOWS_KEY: &str = r"SOFTWARE\GitForWindows";
const INSTALL_PATH_VALUE: &str = "InstallPath";
const CMD_GIT_SUFFIX: &str = r"\cmd\git.exe";
const MINGW_GIT_SUFFIX: &str = r"\mingw64\bin\git.exe";
const BASH_RELATIVE_PATH: [&str; 3] = ["usr", "bin", "bash.exe"];

fn bash_under(root: &Path) -> PathBuf {
    BASH_RELATIVE_PATH
        .iter()
        .fold(root.to_path_buf(), |path, part| path.join(part))
}

pub(crate) fn bash_next_to_git(git: &Path) -> Option<PathBuf> {
    let lowercase = git.to_string_lossy().to_lowercase();
    let levels = if lowercase.ends_with(CMD_GIT_SUFFIX) {
        2
    } else if lowercase.ends_with(MINGW_GIT_SUFFIX) {
        3
    } else {
        return None;
    };
    git.ancestors().nth(levels).map(bash_under)
}

pub(crate) fn find_on_path(name: &str, search_path: &OsStr, extensions: &str) -> Option<PathBuf> {
    std::env::split_paths(search_path)
        .filter(|directory| !directory.as_os_str().is_empty())
        .find_map(|directory| {
            extensions
                .split(';')
                .filter(|extension| !extension.is_empty())
                .map(|extension| directory.join(format!("{name}{}", extension.to_lowercase())))
                .find(|candidate| candidate.is_file())
        })
}

fn installed_git_for_windows() -> Option<PathBuf> {
    let key = windows_registry::LOCAL_MACHINE
        .open(GIT_FOR_WINDOWS_KEY)
        .ok()?;
    key.get_string(INSTALL_PATH_VALUE).ok().map(PathBuf::from)
}

pub(crate) fn find_git_bash() -> Option<PathBuf> {
    let search_path = std::env::var_os("PATH").unwrap_or_default();
    let extensions = std::env::var("PATHEXT").unwrap_or_else(|_| DEFAULT_PATH_EXTENSIONS.into());
    let bash = find_on_path("git", &search_path, &extensions)
        .and_then(|git| bash_next_to_git(&git))
        .or_else(|| installed_git_for_windows().map(|root| bash_under(&root)))?;
    bash.is_file().then_some(bash)
}

fn bash_escape(argument: &str) -> String {
    let mut escaped = String::with_capacity(argument.len());
    let mut characters = argument.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\0' | '\u{8}' | '\u{1b}' | '\u{9b}' => {}
            '\r' if characters.peek() != Some(&'\n') => {}
            '\'' => escaped.push_str(r"'\''"),
            other => escaped.push(other),
        }
    }
    escaped
}

pub(crate) fn quote_bash_command(arguments: &[&str]) -> String {
    arguments
        .iter()
        .map(|argument| format!("'{}'", bash_escape(argument)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn needs_msys2_quotes(argument: &str) -> bool {
    argument.chars().any(|character| {
        character.is_whitespace() || matches!(character, '\\' | '"' | '\'' | '{' | '?' | '*' | '~')
    })
}

pub(crate) fn quote_msys2_argument(argument: &str) -> String {
    if !needs_msys2_quotes(argument) {
        return argument.to_owned();
    }
    let mut quoted = String::with_capacity(argument.len() + 2);
    quoted.push('"');
    for character in argument.chars() {
        if matches!(character, '"' | '\\') {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use std::{ffi::OsString, fs, path::Path};

    use super::{bash_next_to_git, find_on_path, quote_bash_command, quote_msys2_argument};

    #[test]
    fn finds_bash_from_the_git_on_the_path() {
        assert_eq!(
            bash_next_to_git(Path::new(r"C:\Program Files\Git\cmd\git.exe")).unwrap(),
            Path::new(r"C:\Program Files\Git\usr\bin\bash.exe")
        );
        assert_eq!(
            bash_next_to_git(Path::new(r"C:\Program Files\Git\mingw64\bin\GIT.EXE")).unwrap(),
            Path::new(r"C:\Program Files\Git\usr\bin\bash.exe")
        );
        assert_eq!(bash_next_to_git(Path::new(r"C:\tools\git.exe")), None);
    }

    #[test]
    fn quotes_commands_for_bash_then_for_msys2() {
        let command = quote_bash_command(&[r"C:\Users\O'Neil\printenvz.exe"]);
        assert_eq!(command, r"'C:\Users\O'\''Neil\printenvz.exe'");
        assert_eq!(
            quote_msys2_argument(&command),
            r#""'C:\\Users\\O'\\''Neil\\printenvz.exe'""#
        );
        assert_eq!(quote_bash_command(&["a\u{1b}b\rc\r\nd"]), "'abc\r\nd'");
        assert_eq!(quote_msys2_argument("-ilc"), "-ilc");
    }

    #[test]
    fn looks_up_executables_with_their_extensions() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        fs::write(second.path().join("git.exe"), "").unwrap();
        let mut search_path = OsString::from(first.path());
        search_path.push(";;");
        search_path.push(second.path());
        assert_eq!(
            find_on_path("git", &search_path, ".COM;.EXE").unwrap(),
            second.path().join("git.exe")
        );
        assert_eq!(find_on_path("bash", &search_path, ".EXE"), None);
    }
}
