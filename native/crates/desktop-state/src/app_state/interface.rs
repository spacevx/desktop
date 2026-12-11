use desktop_storage::preferences;
use gpui_kit::Context;

use super::{AppState, DEFAULT_SIDEBAR_WIDTH};
use crate::{ErrorNotice, Foldout, Popup, StateError, Storage};

const SIDEBAR_WIDTH_KEY: &str = "sidebar-width";

pub(super) fn stored_sidebar_width(storage: &Storage) -> Result<Option<f32>, StateError> {
    let width = storage.run(|database| preferences::get_string(database, SIDEBAR_WIDTH_KEY))?;
    Ok(width.and_then(|width| width.parse().ok()))
}

impl AppState {
    pub const fn foldout(&self) -> Option<Foldout> {
        self.foldout
    }

    pub fn show_foldout(&mut self, foldout: Foldout, cx: &mut Context<'_, Self>) {
        if self.foldout != Some(foldout) {
            self.foldout = Some(foldout);
            cx.notify();
        }
    }

    pub fn close_foldout(&mut self, foldout: Foldout, cx: &mut Context<'_, Self>) {
        if self.foldout == Some(foldout) {
            self.foldout = None;
            cx.notify();
        }
    }

    pub fn toggle_foldout(&mut self, foldout: Foldout, cx: &mut Context<'_, Self>) {
        if self.foldout == Some(foldout) {
            self.close_foldout(foldout, cx);
        } else {
            self.show_foldout(foldout, cx);
        }
    }

    pub fn current_popup(&self) -> Option<&Popup> {
        self.popups.last()
    }

    pub fn show_popup(&mut self, popup: Popup, cx: &mut Context<'_, Self>) {
        self.foldout = None;
        self.popups.retain(|existing| existing != &popup);
        self.popups.push(popup);
        cx.notify();
    }

    pub fn close_popup(&mut self, cx: &mut Context<'_, Self>) {
        if self.popups.pop().is_some() {
            cx.notify();
        }
    }

    pub fn report_error(&mut self, error: impl Into<ErrorNotice>, cx: &mut Context<'_, Self>) {
        self.show_popup(Popup::Error(error.into()), cx);
    }

    pub const fn sidebar_width(&self) -> f32 {
        self.sidebar_width
    }

    pub fn set_sidebar_width(&mut self, width: f32, cx: &mut Context<'_, Self>) {
        self.sidebar_width = width;
        cx.notify();
        self.persist(cx, move |storage| {
            storage.run(|database| {
                preferences::set_string(database, SIDEBAR_WIDTH_KEY, &width.to_string())
            })
        });
    }

    pub fn reset_sidebar_width(&mut self, cx: &mut Context<'_, Self>) {
        self.sidebar_width = DEFAULT_SIDEBAR_WIDTH;
        cx.notify();
        self.persist(cx, |storage| {
            storage.run(|database| preferences::remove(database, SIDEBAR_WIDTH_KEY))
        });
    }
}
