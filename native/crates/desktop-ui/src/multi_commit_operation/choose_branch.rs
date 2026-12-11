mod merge_button;
mod operation;
mod preview;
mod rows;

use std::rc::Rc;

use desktop_kit::{
    FilterList, FilterListEvent, HeaderSeparator, RowClick, Theme,
    tokens::{merge as metrics, toolbar},
};
use desktop_models::Branch;
use desktop_state::{ChooseBranchStep, Popup, RepositoryState, group_branches};
use gpui_kit::{
    AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Task, Window, div,
};

pub(crate) use self::merge_button::{MergeButton, MergeOption, OptionsPopover};
use self::{
    operation::option_of,
    preview::{BranchPreview, branch_preview},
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
    option: MergeOption,
    filter_list: Entity<FilterList>,
    selected: Option<Branch>,
    preview: Option<BranchPreview>,
    options: OptionsPopover,
    preview_task: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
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
                let option = option_of(&repository, cx);
                if option != this.option {
                    this.option = option;
                    let selected = this.selected.take();
                    this.select(selected, cx);
                }
                cx.notify();
            }),
            cx.subscribe(&filter_list, move |this, _, event, cx| {
                this.on_list_event(&rows, event, cx);
            }),
        ];
        let mut this = Self {
            shell: DialogShell::new(popup, cx),
            option: option_of(&repository, cx),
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
            self.preview = Some(operation::loading(self.option));
            self.load_preview(current, branch, cx);
        }
        cx.notify();
    }

    fn load_preview(&mut self, current: Branch, branch: Branch, cx: &mut Context<'_, Self>) {
        let repository = self.repository.read(cx).repository().clone();
        let work = operation::load_preview(self.option, repository, current, branch, cx);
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
        operation::can_start(
            self.selected.as_ref(),
            &self.step.current_branch,
            self.preview.as_ref(),
        )
    }

    fn start(&mut self, cx: &mut Context<'_, Self>) {
        if !self.can_start() {
            return;
        }
        let Some(branch) = self.selected.clone() else {
            return;
        };
        operation::start(
            self.option,
            &self.repository,
            branch,
            self.preview.as_ref(),
            cx,
        );
        if self.option != MergeOption::Rebase {
            self.shell.dismiss(cx);
        }
    }

    fn change_option(&mut self, option: MergeOption, cx: &mut Context<'_, Self>) {
        self.options = OptionsPopover::Closed;
        operation::change(option, &self.repository, self.selected.clone(), cx);
        cx.notify();
    }

    fn merge_button(&self, cx: &Context<'_, Self>) -> MergeButton {
        let tokens = Theme::tokens(cx);
        let entity = cx.weak_entity();
        let on_option = entity.clone();
        let on_options = entity.clone();
        MergeButton {
            checked: self.option,
            availability: availability_of(self.can_start()),
            tooltip: operation::tooltip(
                self.option,
                self.selected.as_ref(),
                &self.step.current_branch,
                self.preview.as_ref(),
            ),
            options: self.options,
            options_width: metrics::CHOOSE_BRANCH_DIALOG_WIDTH - tokens.spacing_double * 2.0,
            on_start: Rc::new(move |_window, cx| {
                entity.update(cx, Self::start).ok();
            }),
            on_option: Rc::new(move |option, _window, cx| {
                on_option
                    .update(cx, |this, cx| this.change_option(option, cx))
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
        let title = operation::title(self.option, self.step.current_branch.name.as_str());
        let footer = self.merge_button(cx);
        let preview = self
            .selected
            .as_ref()
            .zip(self.preview.as_ref())
            .map(|(branch, preview)| {
                branch_preview(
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
