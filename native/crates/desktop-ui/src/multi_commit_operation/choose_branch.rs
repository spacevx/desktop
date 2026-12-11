mod merge_button;
mod preview;
mod rows;

use std::rc::Rc;

use desktop_git::MergeMethod;
use desktop_kit::{
    FilterList, FilterListEvent, HeaderSeparator, RowClick, Theme,
    tokens::{merge as metrics, toolbar},
};
use desktop_models::Branch;
use desktop_state::{
    ChooseBranchStep, MergePreview, Popup, RepositoryState, Services, can_start_merge,
    choose_branch_title, group_branches, load_merge_preview,
};
use gpui_kit::{
    AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Task, Window, div,
};

pub(crate) use self::merge_button::{MergeButton, OptionsPopover};
use self::{
    preview::merge_preview,
    rows::{BranchRows, SharedRows, branch_id, filter_groups, row},
};
use super::availability_of;
use crate::{
    dialogs::{DialogShell, PopupDialog, action},
    rich_text::{plain_text, rich_text},
};

const FILTER_PLACEHOLDER: &str = "Filter";

pub(crate) struct MergeChooseBranchDialog {
    shell: DialogShell,
    repository: Entity<RepositoryState>,
    step: ChooseBranchStep,
    method: MergeMethod,
    filter_list: Entity<FilterList>,
    selected: Option<Branch>,
    preview: Option<MergePreview>,
    options: OptionsPopover,
    preview_task: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

fn method_of(repository: &Entity<RepositoryState>, cx: &gpui_kit::App) -> MergeMethod {
    repository
        .read(cx)
        .multi_commit_operation()
        .and_then(|state| state.detail.merge_method())
        .unwrap_or(MergeMethod::MergeCommit)
}

impl MergeChooseBranchDialog {
    pub(crate) fn new(
        popup: Popup,
        repository: Entity<RepositoryState>,
        step: ChooseBranchStep,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let filter_list = cx
            .new(|cx| FilterList::new(FILTER_PLACEHOLDER, toolbar::BRANCH_ROW_HEIGHT, window, cx));
        let rows = Self::fill(&filter_list, &step, cx);
        let shown_rows = Rc::clone(&rows);
        filter_list.update(cx, |list, _| {
            list.set_row_click(RowClick::Selects);
            list.set_item_renderer(move |filtered, context, _, cx| {
                row(&shown_rows.borrow(), filtered, context, Theme::tokens(cx))
            });
        });
        let subscriptions = [
            cx.observe(&repository, |this, repository, cx| {
                this.method = method_of(&repository, cx);
                cx.notify();
            }),
            cx.subscribe(&filter_list, move |this, _, event, cx| {
                this.on_list_event(&rows, event, cx);
            }),
        ];
        let mut this = Self {
            shell: DialogShell::new(popup, cx),
            method: method_of(&repository, cx),
            repository,
            filter_list,
            selected: None,
            preview: None,
            options: OptionsPopover::Closed,
            preview_task: None,
            _subscriptions: subscriptions,
            step,
        };
        if let Some(initial) = this.step.initial_selection().cloned() {
            let id = branch_id(&initial);
            this.filter_list
                .update(cx, |list, cx| list.select_item(&id, cx));
            this.select(Some(initial), cx);
        }
        this
    }

    fn fill(
        filter_list: &Entity<FilterList>,
        step: &ChooseBranchStep,
        cx: &mut Context<'_, Self>,
    ) -> SharedRows {
        let groups = group_branches(
            step.default_branch.as_ref(),
            &step.all_branches,
            &step.recent_branches,
        );
        let rows = BranchRows {
            branches: groups
                .iter()
                .flat_map(|group| &group.branches)
                .map(|branch| (branch_id(branch), branch.clone()))
                .collect(),
            current: Some(step.current_branch.clone()),
        };
        filter_list.update(cx, |list, cx| list.set_groups(filter_groups(&groups), cx));
        SharedRows::new(rows.into())
    }

    fn on_list_event(
        &mut self,
        rows: &SharedRows,
        event: &FilterListEvent,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            FilterListEvent::SelectionChanged(id) => {
                let branch = id
                    .as_ref()
                    .and_then(|id| rows.borrow().branches.get(id).cloned());
                self.select(branch, cx);
            }
            FilterListEvent::ItemClicked(id) => {
                let is_selected = self
                    .selected
                    .as_ref()
                    .is_some_and(|selected| &branch_id(selected) == id);
                if is_selected {
                    self.start(cx);
                }
            }
        }
    }

    fn select(&mut self, branch: Option<Branch>, cx: &mut Context<'_, Self>) {
        if branch == self.selected {
            return;
        }
        self.selected.clone_from(&branch);
        self.preview = None;
        self.preview_task = None;
        let current = self.step.current_branch.clone();
        if let Some(branch) = branch.filter(|branch| branch.name != current.name) {
            self.preview = Some(MergePreview::Loading);
            self.load_preview(current, branch, cx);
        }
        cx.notify();
    }

    fn load_preview(&mut self, current: Branch, branch: Branch, cx: &mut Context<'_, Self>) {
        let git = Services::get(cx).git;
        let repository = self.repository.read(cx).repository().clone();
        let work = cx.background_spawn(async move {
            load_merge_preview(&git, &repository, &current, &branch).await
        });
        self.preview_task = Some(cx.spawn(async move |this, cx| {
            let preview = work.await;
            this.update(cx, |this, cx| {
                this.preview = Some(preview);
                cx.notify();
            })
            .ok();
        }));
    }

    fn can_start(&self) -> bool {
        can_start_merge(
            self.selected.as_ref(),
            &self.step.current_branch,
            self.preview,
        )
    }

    fn start(&mut self, cx: &mut Context<'_, Self>) {
        if !self.can_start() {
            return;
        }
        let Some(branch) = self.selected.clone() else {
            return;
        };
        let method = self.method;
        self.repository.update(cx, |repository, cx| {
            repository.merge_branch(branch, method, cx);
        });
        self.shell.dismiss(cx);
    }

    fn change_method(&mut self, method: MergeMethod, cx: &mut Context<'_, Self>) {
        self.options = OptionsPopover::Closed;
        let selected = self.selected.clone();
        self.repository.update(cx, |repository, cx| {
            repository.start_merge_operation(method, selected, cx);
        });
        cx.notify();
    }

    fn merge_button(&self, cx: &Context<'_, Self>) -> MergeButton {
        let tokens = Theme::tokens(cx);
        let entity = cx.weak_entity();
        let on_method = entity.clone();
        let on_options = entity.clone();
        MergeButton {
            method: self.method,
            availability: availability_of(self.can_start()),
            options: self.options,
            options_width: metrics::CHOOSE_BRANCH_DIALOG_WIDTH - tokens.spacing_double * 2.0,
            on_start: Rc::new(move |_window, cx| {
                entity.update(cx, Self::start).ok();
            }),
            on_method: Rc::new(move |method, _window, cx| {
                on_method
                    .update(cx, |this, cx| this.change_method(method, cx))
                    .ok();
            }),
            on_options: Rc::new(move |options, _window, cx| {
                on_options
                    .update(cx, |this, cx| {
                        this.options = options;
                        cx.notify();
                    })
                    .ok();
            }),
        }
    }

    fn dismiss(&mut self, cx: &mut Context<'_, Self>) {
        self.repository
            .update(cx, RepositoryState::end_operation_flow);
    }
}

impl PopupDialog for MergeChooseBranchDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.filter_list
            .update(cx, |list, cx| list.focus_filter(window, cx));
    }
}

impl Render for MergeChooseBranchDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let title = choose_branch_title(self.method, self.step.current_branch.name.as_str());
        let footer = self.merge_button(cx);
        let preview = self
            .selected
            .as_ref()
            .zip(self.preview)
            .map(|(branch, preview)| {
                merge_preview(
                    preview,
                    branch.name.as_str(),
                    self.step.current_branch.name.as_str(),
                    tokens,
                )
            });
        self.shell
            .dialog("choose-branch", SharedString::from(plain_text(&title)))
            .title_content(
                div()
                    .truncate()
                    .font_weight(FontWeight(f32::from(tokens.font_weight_light)))
                    .child(rich_text(&title)),
            )
            .header_separator(HeaderSeparator::None)
            .width(metrics::CHOOSE_BRANCH_DIALOG_WIDTH)
            .on_submit(action(cx, |this, _, cx| this.start(cx)))
            .on_dismissed(action(cx, |this, _, cx| this.dismiss(cx)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .h(metrics::BRANCH_LIST_HEIGHT)
                    .child(self.filter_list.clone()),
            )
            .footer(div().flex().flex_col().children(preview).child(footer))
    }
}
