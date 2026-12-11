use std::path::PathBuf;

const UNINSTALL: &str = "--uninstall";
const FINISH: &str = "--finish-uninstall";
const SILENT: &str = "--silent";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Interaction {
    Interactive,
    Silent,
}

impl Interaction {
    pub(crate) const fn flag(self) -> Option<&'static str> {
        match self {
            Self::Interactive => None,
            Self::Silent => Some(SILENT),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Start(Interaction),
    Finish {
        root: PathBuf,
        interaction: Interaction,
    },
    Usage,
}

impl Command {
    pub(crate) const fn interaction(&self) -> Interaction {
        match self {
            Self::Start(interaction) | Self::Finish { interaction, .. } => *interaction,
            Self::Usage => Interaction::Interactive,
        }
    }
}

pub(crate) const fn finish_flag() -> &'static str {
    FINISH
}

pub(crate) fn parse(arguments: impl IntoIterator<Item = String>) -> Command {
    let arguments: Vec<String> = arguments.into_iter().collect();
    let interaction = if arguments.iter().any(|argument| argument == SILENT) {
        Interaction::Silent
    } else {
        Interaction::Interactive
    };
    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        match argument.as_str() {
            UNINSTALL => return Command::Start(interaction),
            FINISH => {
                return remaining
                    .next()
                    .map_or(Command::Usage, |root| Command::Finish {
                        root: PathBuf::from(root),
                        interaction,
                    });
            }
            _ => {}
        }
    }
    Command::Usage
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Command, Interaction, parse};

    fn arguments(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn starts_an_interactive_or_silent_uninstall() {
        assert_eq!(
            parse(arguments(&["--uninstall"])),
            Command::Start(Interaction::Interactive)
        );
        assert_eq!(
            parse(arguments(&["--uninstall", "--silent"])),
            Command::Start(Interaction::Silent)
        );
    }

    #[test]
    fn finishes_from_the_temporary_copy() {
        assert_eq!(
            parse(arguments(&[
                "--finish-uninstall",
                r"C:\Users\mona\AppData\Local\GitHubDesktopNative"
            ])),
            Command::Finish {
                root: PathBuf::from(r"C:\Users\mona\AppData\Local\GitHubDesktopNative"),
                interaction: Interaction::Interactive,
            }
        );
        assert_eq!(parse(arguments(&["--finish-uninstall"])), Command::Usage);
    }

    #[test]
    fn explains_itself_without_arguments() {
        assert_eq!(parse(Vec::new()), Command::Usage);
        assert_eq!(parse(arguments(&["--help"])), Command::Usage);
    }
}
