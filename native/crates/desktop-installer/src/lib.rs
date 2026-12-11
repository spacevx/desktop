mod arguments;
mod setup;
mod splash;

use std::process::ExitCode;

use crate::arguments::Interaction;

pub use splash::preview;

fn install_silently(options: arguments::SetupOptions) -> ExitCode {
    match setup::perform(options).and_then(|executable| setup::launch(&executable, options.launch))
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log::error!("cannot install GitHub Desktop Native: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn run(arguments: impl IntoIterator<Item = String>) -> ExitCode {
    let options = arguments::parse(arguments);
    match options.interaction {
        Interaction::Splash => splash::run(options),
        Interaction::Silent => install_silently(options),
    }
}
