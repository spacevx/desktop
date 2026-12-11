use std::num::NonZeroIsize;

use muda::{CheckMenuItem, ContextMenu, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ContextMenuError {
    #[error("the window handle is unavailable")]
    HandleUnavailable(#[from] HandleError),
    #[error("the window is not a Win32 window")]
    NotWin32Window,
    #[error("cannot build the menu")]
    Build(#[from] muda::Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    Enabled,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Checked,
    Unchecked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Separator,
    Item {
        label: String,
        availability: Availability,
    },
    Checkbox {
        label: String,
        availability: Availability,
        state: CheckState,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuOwner(NonZeroIsize);

impl MenuOwner {
    pub fn of(window: &impl HasWindowHandle) -> Result<Self, ContextMenuError> {
        let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
            return Err(ContextMenuError::NotWin32Window);
        };
        Ok(Self(handle.hwnd))
    }
}

pub fn show(owner: MenuOwner, entries: &[Entry]) -> Result<Option<usize>, ContextMenuError> {
    let menu = Menu::new();
    for (index, entry) in entries.iter().enumerate() {
        match entry {
            Entry::Separator => menu.append(&PredefinedMenuItem::separator())?,
            Entry::Item {
                label,
                availability,
            } => menu.append(&MenuItem::with_id(
                index.to_string(),
                label,
                *availability == Availability::Enabled,
                None,
            ))?,
            Entry::Checkbox {
                label,
                availability,
                state,
            } => menu.append(&CheckMenuItem::with_id(
                index.to_string(),
                label,
                *availability == Availability::Enabled,
                *state == CheckState::Checked,
                None,
            ))?,
        }
    }

    let selections = MenuEvent::receiver();
    while selections.try_recv().is_ok() {}
    if !track(&menu, owner) {
        return Ok(None);
    }
    Ok(selections
        .try_recv()
        .ok()
        .and_then(|selection| selection.id.0.parse().ok()))
}

#[expect(
    unsafe_code,
    reason = "Win32 validates window handles, so a handle that went stale makes the menu fail to open instead of causing undefined behaviour"
)]
fn track(menu: &Menu, owner: MenuOwner) -> bool {
    unsafe { menu.show_context_menu_for_hwnd(owner.0.get(), None) }
}
