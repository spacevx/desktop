mod advanced;
mod appearance;
mod controls;
mod dialog;
mod git;
mod git_view;
mod integrations;
mod layout;
mod prompts;
mod save;
mod theme;
mod view;

pub use self::theme::apply_theme;
pub(crate) use self::{dialog::PreferencesDialog, theme::init};
