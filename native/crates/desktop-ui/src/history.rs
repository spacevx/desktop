mod avatar_stack;
mod blank_slates;
mod commit_drag;
mod commit_list;
mod commit_menu;
mod commit_row;
mod compare;
mod compare_empty;
mod compare_tabs;
mod file_diff;
mod file_list;
mod file_menu;
mod merge_call_to_action;
mod pane;
mod sidebar;
mod summary;
mod summary_meta;

use gpui_kit::App;

pub(crate) use self::{pane::HistoryPane, sidebar::HistorySidebar};

pub(crate) const fn init(_cx: &mut App) {}
