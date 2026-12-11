#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arguments;
mod relaunch;

use std::{process::ExitCode, time::Duration};

use desktop_install::{InstallError, Locations, PRODUCT_NAME, WindowsShell, uninstall};
use desktop_win::message_box::{MessageAnswer, MessageKind, show_message};

use crate::arguments::{Command, Interaction};

const CONFIRMATION: &str = "Are you sure you want to uninstall GitHub Desktop Native?\n\nYour settings and the list of your repositories are kept, and your repositories are not touched.";
const UNINSTALLED: &str = "GitHub Desktop Native was uninstalled.";
const USAGE: &str =
    "Run this program from the list of installed apps to uninstall GitHub Desktop Native.";
const PATIENCE: Duration = Duration::from_secs(10);

fn tell(interaction: Interaction, text: &str, kind: MessageKind) {
    if interaction == Interaction::Interactive {
        show_message(PRODUCT_NAME, text, kind);
    }
}

fn finish(root: &std::path::Path) -> Result<(), InstallError> {
    let locations = Locations::of_current_user()?.with_install_root(root);
    uninstall(&locations, &WindowsShell, PATIENCE)
}

fn run(command: Command) -> Result<(), InstallError> {
    match command {
        Command::Start(interaction) => {
            if interaction == Interaction::Interactive
                && show_message(PRODUCT_NAME, CONFIRMATION, MessageKind::Question)
                    == MessageAnswer::Declined
            {
                return Ok(());
            }
            relaunch::from_temporary_copy(interaction)
        }
        Command::Finish { root, interaction } => {
            let result = finish(&root);
            if result.is_ok() {
                tell(interaction, UNINSTALLED, MessageKind::Information);
            }
            relaunch::delete_temporary_copy();
            result
        }
        Command::Usage => {
            tell(Interaction::Interactive, USAGE, MessageKind::Information);
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    let command = arguments::parse(std::env::args().skip(1));
    let interaction = command.interaction();
    match run(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tell(interaction, &error.to_string(), MessageKind::Error);
            ExitCode::FAILURE
        }
    }
}
