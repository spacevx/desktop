mod avatar_stack;
mod blank_slates;
mod commit_list;
mod commit_menu;
mod commit_row;
mod compare_form;
mod file_diff;
mod file_list;
mod file_menu;
mod pane;
mod sidebar;
mod summary;
mod summary_meta;

use gpui_kit::App;

pub(crate) use self::{pane::HistoryPane, sidebar::HistorySidebar};

pub(crate) const fn init(_cx: &mut App) {}
