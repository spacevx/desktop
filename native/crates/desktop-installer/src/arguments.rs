use desktop_install::DesktopShortcut;

const SILENT: &str = "--silent";
const NO_DESKTOP_SHORTCUT: &str = "--no-desktop-shortcut";
const NO_LAUNCH: &str = "--no-launch";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Interaction {
    #[default]
    Splash,
    Silent,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Launch {
    #[default]
    AfterInstall,
    Never,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SetupOptions {
    pub(crate) interaction: Interaction,
    pub(crate) desktop_shortcut: DesktopShortcut,
    pub(crate) launch: Launch,
}

pub(crate) fn parse(arguments: impl IntoIterator<Item = String>) -> SetupOptions {
    arguments.into_iter().fold(
        SetupOptions::default(),
        |options, argument| match argument.as_str() {
            SILENT => SetupOptions {
                interaction: Interaction::Silent,
                ..options
            },
            NO_DESKTOP_SHORTCUT => SetupOptions {
                desktop_shortcut: DesktopShortcut::Skip,
                ..options
            },
            NO_LAUNCH => SetupOptions {
                launch: Launch::Never,
                ..options
            },
            _ => options,
        },
    )
}

#[cfg(test)]
mod tests {
    use desktop_install::DesktopShortcut;

    use super::{Interaction, Launch, SetupOptions, parse};

    fn arguments(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn installs_with_the_splash_by_default() {
        assert_eq!(
            parse(Vec::new()),
            SetupOptions {
                interaction: Interaction::Splash,
                desktop_shortcut: DesktopShortcut::Create,
                launch: Launch::AfterInstall,
            }
        );
    }

    #[test]
    fn reads_the_flags() {
        assert_eq!(
            parse(arguments(&[
                "--silent",
                "--no-desktop-shortcut",
                "--no-launch",
                "--other"
            ])),
            SetupOptions {
                interaction: Interaction::Silent,
                desktop_shortcut: DesktopShortcut::Skip,
                launch: Launch::Never,
            }
        );
    }
}
