use gpui_kit::{Context, Entity};

use super::AppState;
use crate::{
    Banner, BannerKind, OperationEvent, OperationPopup, Popup, RepositoryEvent, RepositoryState,
};

fn is_operation_popup(popup: &Popup) -> bool {
    matches!(popup, Popup::Operation(operation) if **operation == OperationPopup::MultiCommitOperation)
}

impl AppState {
    pub const fn banner(&self) -> Option<&Banner> {
        self.banner.as_ref()
    }

    pub fn set_banner(&mut self, banner: Banner, cx: &mut Context<'_, Self>) {
        self.banner = Some(banner);
        cx.notify();
    }

    pub fn clear_banner(&mut self, kind: Option<BannerKind>, cx: &mut Context<'_, Self>) {
        let is_matching = self
            .banner
            .as_ref()
            .is_some_and(|banner| kind.is_none_or(|kind| banner.kind() == kind));
        if is_matching {
            self.banner = None;
            cx.notify();
        }
    }

    pub fn dismiss_banner(&mut self, banner: &Banner, cx: &mut Context<'_, Self>) {
        if self.banner.as_ref() == Some(banner) {
            self.banner = None;
            cx.notify();
        }
    }

    pub fn open_conflicts_from_banner(&mut self, cx: &mut Context<'_, Self>) {
        self.clear_banner(None, cx);
        if let Some(repository) = self.selected_repository().cloned() {
            repository.update(cx, RepositoryState::reopen_conflicts);
        }
    }

    pub fn is_operation_popup_open(&self) -> bool {
        self.popups.iter().any(is_operation_popup)
    }

    pub fn close_operation_popup(&mut self, cx: &mut Context<'_, Self>) {
        let shown = self.popups.len();
        self.popups.retain(|popup| !is_operation_popup(popup));
        if self.popups.len() != shown {
            cx.notify();
        }
    }

    pub(super) fn on_repository_event(
        &mut self,
        repository: &Entity<RepositoryState>,
        event: &RepositoryEvent,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            RepositoryEvent::Error(notice) => self.show_popup(Popup::Error(notice.clone()), cx),
            RepositoryEvent::Committed => {}
            RepositoryEvent::ShowPopup(popup) => self.show_popup(popup.as_ref().clone(), cx),
            RepositoryEvent::Operation(event) => self.on_operation_event(repository, event, cx),
        }
    }

    fn on_operation_event(
        &mut self,
        repository: &Entity<RepositoryState>,
        event: &OperationEvent,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            OperationEvent::ConflictsFound => self.trigger_conflicts_flow(repository, cx),
            OperationEvent::ConflictsCleared => self.clear_conflicts_flow_visuals(repository, cx),
            OperationEvent::ShowBanner(banner) => self.set_banner(banner.clone(), cx),
            OperationEvent::CloseOperationPopup => self.close_operation_popup(cx),
        }
    }

    fn trigger_conflicts_flow(
        &mut self,
        repository: &Entity<RepositoryState>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.selected_repository() != Some(repository) {
            return;
        }
        let is_showing_banner = self
            .banner
            .as_ref()
            .is_some_and(|banner| banner.kind() == BannerKind::ConflictsFound);
        let is_popup_open = self.is_operation_popup_open();
        let is_in_flow = repository
            .read(cx)
            .multi_commit_operation()
            .is_some_and(|state| state.is_conflicts_flow(is_popup_open));
        if is_showing_banner || is_in_flow {
            return;
        }
        repository.update(cx, RepositoryState::show_conflicts);
    }

    fn clear_conflicts_flow_visuals(
        &mut self,
        repository: &Entity<RepositoryState>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.selected_repository() != Some(repository) {
            return;
        }
        let is_current = self.current_popup().is_some_and(is_operation_popup);
        let is_starting = repository
            .read(cx)
            .multi_commit_operation()
            .is_some_and(|state| state.is_user_starting(is_current));
        if is_starting {
            return;
        }
        self.close_operation_popup(cx);
        self.clear_banner(Some(BannerKind::ConflictsFound), cx);
        self.clear_banner(Some(BannerKind::MergeConflictsFound), cx);
    }
}
