mod view;

use desktop_models::{Branch, StartPoint};
use desktop_state::{
    BranchBase, Popup, RepositoryState, TargetCommit, branch_base, branch_creation,
    can_create_branch, existing_branch_error, exists_on_remote, initial_start_point,
};
use gpui_kit::{
    App, Context, Entity, Subscription, Task, Window,
    base::input::{InputEvent, InputState},
};

use super::{
    ref_name::{ref_name_input, sanitized_value},
    selected_repository,
};
use crate::dialogs::{DialogShell, PopupDialog};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CreateBranchPurpose {
    #[default]
    Branch,
    CherryPick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    Editing,
    Creating,
}

pub(crate) struct CreateBranchDialog {
    shell: DialogShell,
    repository: Option<Entity<RepositoryState>>,
    name: Entity<InputState>,
    target: Option<TargetCommit>,
    start_point: StartPoint,
    failure: Option<String>,
    frozen_base: Option<BranchBase>,
    progress: Progress,
    purpose: CreateBranchPurpose,
    creation: Option<Task<()>>,
    _subscription: Subscription,
}

struct Validation {
    name: String,
    error: Option<String>,
    has_remote_namesake: bool,
}

impl CreateBranchDialog {
    pub(crate) fn new(
        popup: Popup,
        initial_name: &str,
        target: Option<TargetCommit>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let repository = selected_repository(cx);
        let start_point = repository.as_ref().map_or(StartPoint::Head, |repository| {
            let repository = repository.read(cx);
            initial_start_point(repository.tip(), repository.default_branch())
        });
        if let Some(repository) = &repository {
            cx.observe(repository, |_, _, cx| cx.notify()).detach();
        }
        let name = ref_name_input(initial_name, window, cx);
        let subscription = cx.subscribe_in(&name, window, Self::name_event);
        Self {
            shell: DialogShell::new(popup, cx),
            repository,
            name,
            target,
            start_point,
            failure: None,
            frozen_base: None,
            progress: Progress::Editing,
            purpose: CreateBranchPurpose::Branch,
            creation: None,
            _subscription: subscription,
        }
    }

    pub(crate) const fn with_purpose(mut self, purpose: CreateBranchPurpose) -> Self {
        self.purpose = purpose;
        self
    }

    fn dismiss(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        match (self.purpose, &self.repository) {
            (CreateBranchPurpose::CherryPick, Some(repository)) => {
                repository.update(cx, RepositoryState::end_operation_flow);
            }
            (CreateBranchPurpose::CherryPick, None) | (CreateBranchPurpose::Branch, _) => {
                self.shell.dismiss(cx);
            }
        }
    }

    fn name_event(
        &mut self,
        _input: &Entity<InputState>,
        event: &InputEvent,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            InputEvent::Change => {
                self.failure = None;
                cx.notify();
            }
            InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn branches<'a>(&self, cx: &'a App) -> &'a [Branch] {
        self.repository
            .as_ref()
            .map_or(&[], |repository| repository.read(cx).branches())
    }

    fn validation(&self, cx: &App) -> Validation {
        let name = sanitized_value(&self.name, cx);
        let branches = self.branches(cx);
        let error = self
            .failure
            .clone()
            .or_else(|| existing_branch_error(&name, branches));
        let has_remote_namesake = exists_on_remote(&name, branches);
        Validation {
            name,
            error,
            has_remote_namesake,
        }
    }

    fn base(&self, cx: &App) -> Option<BranchBase> {
        if let Some(frozen) = &self.frozen_base {
            return Some(frozen.clone());
        }
        let repository = self.repository.as_ref()?.read(cx);
        branch_base(
            repository.tip(),
            repository.default_branch(),
            self.target.as_ref(),
        )
    }

    fn choose_start_point(&mut self, start_point: StartPoint, cx: &mut Context<'_, Self>) {
        self.start_point = start_point;
        cx.notify();
    }

    fn create(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let validation = self.validation(cx);
        let is_ready = self.progress == Progress::Editing
            && can_create_branch(&validation.name, validation.error.as_deref());
        let Some(repository) = self.repository.clone().filter(|_| is_ready) else {
            return;
        };
        let default_branch = repository.read(cx).default_branch().cloned();
        let creation = branch_creation(
            &validation.name,
            self.start_point,
            self.target.as_ref(),
            default_branch.as_ref(),
        );
        let creation = match creation {
            Ok(creation) => creation,
            Err(error) => {
                self.failure = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        self.frozen_base = self.base(cx);
        self.progress = Progress::Creating;
        cx.notify();
        if self.purpose == CreateBranchPurpose::CherryPick {
            repository.update(cx, |repository, cx| {
                repository.create_branch_and_cherry_pick(creation, cx);
            });
            return;
        }
        let task = repository.update(cx, |repository, cx| repository.create_branch(creation, cx));
        self.creation = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }
}

impl PopupDialog for CreateBranchDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }
}
