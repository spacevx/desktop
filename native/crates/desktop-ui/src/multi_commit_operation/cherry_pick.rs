mod rows;
mod submit_button;

use std::rc::Rc;

use desktop_kit::{
    Button, FilterList, FilterListEvent, HeaderSeparator, RowClick, Theme,
    tokens::{cherry_pick as metrics, toolbar},
};
use desktop_models::{Branch, CommitSha};
use desktop_state::{
    ChooseBranchStep, OperationDetail, Popup, RepositoryState, Services, can_cherry_pick_onto,
    cherry_pick_button_text, create_branch_button_text, group_branches, load_branch_tip_dates,
    same_branch_tooltip, target_branch_dialog_title, unique_tips,
};
use gpui_kit::{
    App, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, Render, Styled,
    Subscription, Task, Window, div,
};

use self::{
    rows::{RowData, SharedRows, branch_id, filter_groups, no_branches, row},
    submit_button::submit_button,
};
use super::availability_of;
use crate::{
    dialogs::{DialogShell, PopupDialog, action},
    rich_text::text,
};

const FILTER_PLACEHOLDER: &str = "Filter";
const NEW_BRANCH_LABEL: &str = "New branch";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Results {
    Branches,
    CreateBranch,
}

pub(crate) struct CherryPickChooseBranchDialog {
    shell: DialogShell,
    repository: Entity<RepositoryState>,
    step: ChooseBranchStep,
    commit_count: usize,
    filter_list: Entity<FilterList>,
    rows: SharedRows,
    selected: Option<Branch>,
    results: Results,
    dates_task: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

fn commit_count(repository: &Entity<RepositoryState>, cx: &App) -> usize {
    match repository
        .read(cx)
        .multi_commit_operation()
        .map(|state| &state.detail)
    {
        Some(OperationDetail::CherryPick { commits, .. }) => commits.len(),
        Some(
            OperationDetail::Rebase { .. }
            | OperationDetail::Squash { .. }
            | OperationDetail::Reorder { .. }
            | OperationDetail::Merge { .. },
        )
        | None => 0,
    }
}

impl CherryPickChooseBranchDialog {
    pub(crate) fn new(
        popup: Popup,
        repository: Entity<RepositoryState>,
        step: ChooseBranchStep,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let filter_list = cx
            .new(|cx| FilterList::new(FILTER_PLACEHOLDER, toolbar::BRANCH_ROW_HEIGHT, window, cx));
        let rows = SharedRows::default();
        Self::configure(&filter_list, &rows, cx);
        let subscriptions = [
            cx.observe(&filter_list, |this, list, cx| this.on_results(&list, cx)),
            cx.subscribe(&filter_list, Self::on_list_event),
        ];
        let results = if step.all_branches.is_empty() {
            Results::CreateBranch
        } else {
            Results::Branches
        };
        let mut this = Self {
            shell: DialogShell::new(popup, cx),
            commit_count: commit_count(&repository, cx),
            repository,
            filter_list,
            rows,
            selected: None,
            results,
            dates_task: None,
            _subscriptions: subscriptions,
            step,
        };
        this.fill(cx);
        this
    }

    fn configure(filter_list: &Entity<FilterList>, rows: &SharedRows, cx: &mut Context<'_, Self>) {
        let shown_rows = Rc::clone(rows);
        let dialog = cx.weak_entity();
        filter_list.update(cx, |list, _| {
            list.set_row_click(RowClick::Selects);
            list.set_item_renderer(move |filtered, context, _, cx| {
                row(&shown_rows.borrow(), filtered, context, Theme::tokens(cx))
            });
            list.set_no_results_renderer(|_, cx| no_branches(Theme::tokens(cx)));
            list.set_post_filter(move |_, _| {
                let dialog = dialog.clone();
                Button::new("new-branch-button", NEW_BRANCH_LABEL)
                    .on_click(move |_, _, cx| {
                        dialog.update(cx, Self::create_new_branch).ok();
                    })
                    .into_any_element()
            });
        });
    }

    fn fill(&mut self, cx: &mut Context<'_, Self>) {
        let step = &self.step;
        let groups = group_branches(
            step.default_branch.as_ref(),
            &step.all_branches,
            &step.recent_branches,
        );
        {
            let mut rows = self.rows.borrow_mut();
            *rows = RowData {
                branches: groups
                    .iter()
                    .flat_map(|group| &group.branches)
                    .map(|branch| (branch_id(branch), branch.clone()))
                    .collect(),
                current: Some(step.current_branch.clone()),
                dates: rows.dates.clone(),
            };
        }
        self.filter_list
            .update(cx, |list, cx| list.set_groups(filter_groups(&groups), cx));
        let tips: Vec<CommitSha> = unique_tips(&step.all_branches);
        self.load_dates(tips, cx);
    }

    fn load_dates(&mut self, tips: Vec<CommitSha>, cx: &mut Context<'_, Self>) {
        let git = Services::get(cx).git;
        let repository = self.repository.read(cx).repository().clone();
        let work = cx
            .background_spawn(async move { load_branch_tip_dates(&git, &repository, &tips).await });
        self.dates_task = Some(cx.spawn(async move |this, cx| {
            let loaded = work.await;
            this.update(cx, |this, cx| match loaded {
                Ok(dates) => {
                    this.rows.borrow_mut().dates = dates;
                    this.filter_list.update(cx, |_, cx| cx.notify());
                }
                Err(error) => log::warn!("cannot date the branch tips: {error}"),
            })
            .ok();
        }));
    }

    fn on_results(&mut self, list: &Entity<FilterList>, cx: &mut Context<'_, Self>) {
        let results = if list.read(cx).item_count() == 0 {
            Results::CreateBranch
        } else {
            Results::Branches
        };
        if results != self.results {
            self.results = results;
            cx.notify();
        }
    }

    fn on_list_event(
        &mut self,
        _list: Entity<FilterList>,
        event: &FilterListEvent,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            FilterListEvent::SelectionChanged(id) => {
                let branch = id
                    .as_ref()
                    .and_then(|id| self.rows.borrow().branches.get(id).cloned());
                self.selected = branch;
                cx.notify();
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

    fn can_start(&self) -> bool {
        can_cherry_pick_onto(
            self.selected.as_ref(),
            &self.step.current_branch,
            self.results == Results::CreateBranch,
        )
    }

    fn start(&mut self, cx: &mut Context<'_, Self>) {
        let Some(branch) = self.selected.clone().filter(|_| self.can_start()) else {
            return;
        };
        self.repository.update(cx, |repository, cx| {
            repository.cherry_pick_onto_branch(branch, cx);
        });
    }

    fn submit(&mut self, cx: &mut Context<'_, Self>) {
        match self.results {
            Results::CreateBranch => self.create_new_branch(cx),
            Results::Branches => self.start(cx),
        }
    }

    fn create_new_branch(&mut self, cx: &mut Context<'_, Self>) {
        let name = self.filter_list.read(cx).filter_text(cx).to_string();
        self.repository.update(cx, |repository, cx| {
            repository.show_cherry_pick_create_branch(name, cx);
        });
    }

    fn dismiss(&mut self, cx: &mut Context<'_, Self>) {
        self.repository
            .update(cx, RepositoryState::end_operation_flow);
    }

    fn footer(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let label = match self.results {
            Results::CreateBranch => vec![text(create_branch_button_text())],
            Results::Branches => cherry_pick_button_text(
                self.commit_count,
                self.selected.as_ref().map(|branch| branch.name.as_str()),
            ),
        };
        let tooltip = same_branch_tooltip(self.selected.as_ref(), &self.step.current_branch);
        let entity = cx.weak_entity();
        submit_button(
            label,
            availability_of(self.can_start()),
            tooltip,
            Rc::new(move |_window, cx| {
                entity.update(cx, Self::submit).ok();
            }),
        )
    }
}

impl PopupDialog for CherryPickChooseBranchDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.filter_list
            .update(cx, |list, cx| list.focus_filter(window, cx));
    }
}

impl Render for CherryPickChooseBranchDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let title = target_branch_dialog_title(self.commit_count);
        self.shell
            .dialog("cherry-pick", title.clone())
            .title_content(div().truncate().font_weight(FontWeight::BOLD).child(title))
            .header_separator(HeaderSeparator::None)
            .width(metrics::CHERRY_PICK_DIALOG_WIDTH)
            .on_submit(action(cx, |this, _, cx| this.submit(cx)))
            .on_dismissed(action(cx, |this, _, cx| this.dismiss(cx)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .m(-tokens.spacing_double)
                    .h(metrics::BRANCH_LIST_HEIGHT)
                    .child(self.filter_list.clone()),
            )
            .footer(self.footer(cx))
    }
}
