mod file_row;

use std::path::PathBuf;

use desktop_kit::{
    LinkButton, OkCancelButtonGroup, Theme,
    icons::{icon, octicons},
    scroll::{ScrollbarVisibility, scrollbar},
    tokens::{Tokens, merge as metrics},
};
use desktop_models::WorkingDirectoryFileChange;
use desktop_state::{
    Integrations, ManualResolutions, MultiCommitOperationKind, Popup, RepositoryState,
    conflicted_files, conflicted_files_summary, resolution_banner_message, resolved_files,
    unmerged_files,
};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Entity, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, ScrollHandle, StatefulInteractiveElement, Styled,
    Subscription, Window, div,
};

use self::file_row::{FileRow, FileRowContext};
use super::availability_of;
use crate::{
    dialogs::{DialogShell, PopupDialog, action},
    integrations::{open_in_shell, resolved_editor},
};

const ALL_RESOLVED: &str = "All conflicts resolved";
const SHELL_LINK: &str = "Open in command line,";
const SHELL_HINT: &str = "your tool of choice, or close to resolve manually.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResolvedFilesSeen {
    Never,
    Seen,
}

struct Snapshot {
    kind: MultiCommitOperationKind,
    files: Vec<WorkingDirectoryFileChange>,
    resolutions: ManualResolutions,
    context: FileRowContext,
}

pub(crate) struct ConflictsDialog {
    shell: DialogShell,
    repository: Entity<RepositoryState>,
    resolved_seen: ResolvedFilesSeen,
    default_focus: FocusHandle,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

fn snapshot(repository: &Entity<RepositoryState>, cx: &App) -> Snapshot {
    let state = repository.read(cx);
    let operation = state.multi_commit_operation();
    let conflicts = operation.and_then(|operation| operation.step.conflicts());
    Snapshot {
        kind: operation.map_or(MultiCommitOperationKind::Merge, |operation| {
            operation.kind()
        }),
        files: state.changes().working_directory().files().to_vec(),
        resolutions: state
            .conflict_state()
            .map_or_else(ManualResolutions::new, |conflict| {
                conflict.manual_resolutions.clone()
            }),
        context: FileRowContext {
            repository: repository.clone(),
            root: state.repository().path.as_path().to_path_buf(),
            our_branch: conflicts.and_then(|step| step.our_branch.clone()),
            their_branch: conflicts.and_then(|step| step.their_branch.clone()),
            editor: resolved_editor(cx),
        },
    }
}

fn dialog_banner(message: String, tokens: &Tokens) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .p(tokens.spacing)
        .text_color(tokens.dialog_banner_success_text_color)
        .bg(tokens.dialog_banner_success_background)
        .border_t(metrics::DIALOG_BANNER_BORDER_WIDTH)
        .border_b(metrics::DIALOG_BANNER_BORDER_WIDTH)
        .border_color(tokens.dialog_banner_success_border_color)
        .child(
            icon(octicons::CHECK, metrics::DIALOG_BANNER_ICON_HEIGHT)
                .text_color(tokens.dialog_banner_success_text_color)
                .flex_none()
                .mr(tokens.spacing),
        )
        .child(div().min_w_0().child(message))
}

fn all_resolved(tokens: &Tokens) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .pt(tokens.spacing)
        .pb(tokens.spacing_double)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(metrics::GREEN_CIRCLE_SIZE)
                .rounded_full()
                .bg(tokens.color_new)
                .text_color(tokens.background_color)
                .child(
                    icon(octicons::CHECK, metrics::GREEN_CIRCLE_ICON_HEIGHT)
                        .text_color(tokens.background_color),
                ),
        )
        .child(
            div()
                .pl(tokens.spacing)
                .pt(tokens.spacing_third)
                .child(ALL_RESOLVED),
        )
        .into_any_element()
}

fn shell_link(root: PathBuf, tokens: &Tokens) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(tokens.spacing_third)
        .child(
            LinkButton::new("open-in-command-line", SHELL_LINK)
                .on_click(move |_, _, cx| open_in_shell(&root, cx)),
        )
        .child(SHELL_HINT)
        .into_any_element()
}

impl ConflictsDialog {
    pub(crate) fn new(
        popup: Popup,
        repository: Entity<RepositoryState>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut subscriptions = vec![cx.observe(&repository, |_, _, cx| cx.notify())];
        subscriptions.extend(
            Integrations::try_global(cx)
                .map(|integrations| cx.observe(&integrations, |_, _, cx| cx.notify())),
        );
        Self {
            shell: DialogShell::new(popup, cx),
            repository,
            resolved_seen: ResolvedFilesSeen::Never,
            default_focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    fn continue_operation(&mut self, cx: &mut Context<'_, Self>) {
        let state = self.repository.read(cx);
        let resolutions = state
            .conflict_state()
            .map_or_else(ManualResolutions::new, |conflict| {
                conflict.manual_resolutions.clone()
            });
        let files = state.changes().working_directory().files();
        if !conflicted_files(files, &resolutions).is_empty() {
            return;
        }
        self.repository
            .update(cx, RepositoryState::continue_operation);
    }

    fn request_abort(&mut self, cx: &mut Context<'_, Self>) {
        self.repository.update(cx, RepositoryState::request_abort);
    }

    fn hide(&mut self, cx: &mut Context<'_, Self>) {
        self.repository.update(cx, RepositoryState::hide_conflicts);
    }

    fn file_list(&self, snapshot: &Snapshot, tokens: &Tokens) -> AnyElement {
        let rows = unmerged_files(&snapshot.files)
            .into_iter()
            .enumerate()
            .filter_map(|(index, file)| {
                let status = *file.status.conflict()?;
                Some(FileRow {
                    index,
                    path: file.path.clone(),
                    status,
                    resolution: snapshot.resolutions.get(&file.path).copied(),
                    context: snapshot.context.clone(),
                })
            });
        div()
            .relative()
            .min_w_0()
            .child(
                div()
                    .id("unmerged-file-statuses")
                    .flex()
                    .flex_col()
                    .max_h(metrics::CONFLICTS_LIST_MAXIMUM_HEIGHT)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows),
            )
            .child(scrollbar(&self.scroll, ScrollbarVisibility::Always, tokens))
            .into_any_element()
    }

    fn content(&self, snapshot: &Snapshot, conflicted: usize, tokens: &Tokens) -> Vec<AnyElement> {
        if unmerged_files(&snapshot.files).is_empty() {
            return vec![all_resolved(tokens)];
        }
        let summary = div()
            .mb(metrics::CONFLICTS_SUMMARY_MARGIN_BOTTOM - tokens.spacing)
            .text_size(tokens.font_size_md)
            .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
            .child(conflicted_files_summary(conflicted))
            .into_any_element();
        vec![
            summary,
            self.file_list(snapshot, tokens),
            shell_link(snapshot.context.root.clone(), tokens),
        ]
    }
}

impl PopupDialog for ConflictsDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.default_focus.focus(window, cx);
    }
}

impl Render for ConflictsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let snapshot = snapshot(&self.repository, cx);
        let conflicted = conflicted_files(&snapshot.files, &snapshot.resolutions).len();
        let resolved = resolved_files(&snapshot.files, &snapshot.resolutions).len();
        if resolved > 0 {
            self.resolved_seen = ResolvedFilesSeen::Seen;
        }
        let banner = resolution_banner_message(
            resolved,
            conflicted,
            self.resolved_seen == ResolvedFilesSeen::Seen,
        )
        .map(|message| dialog_banner(message, tokens));
        let footer = OkCancelButtonGroup::new()
            .ok_text(snapshot.kind.continue_label())
            .cancel_text(snapshot.kind.abort_label())
            .ok_availability(availability_of(conflicted == 0))
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.continue_operation(cx)))
            .on_cancel(cx.listener(|this, _: &ClickEvent, _, cx| this.request_abort(cx)));
        let title = snapshot.kind.conflicts_title();
        let dialog = self
            .shell
            .dialog("conflicts-dialog", title.clone())
            .title_content(
                div()
                    .truncate()
                    .font_weight(FontWeight(f32::from(tokens.font_weight_light)))
                    .child(title),
            )
            .width(metrics::CONFLICTS_DIALOG_WIDTH)
            .on_submit(action(cx, |this, _, cx| this.continue_operation(cx)))
            .on_dismissed(action(cx, |this, _, cx| this.hide(cx)))
            .child(
                div()
                    .track_focus(&self.default_focus)
                    .flex()
                    .flex_col()
                    .gap(tokens.spacing)
                    .children(self.content(&snapshot, conflicted, tokens)),
            )
            .footer(footer);
        match banner {
            Some(banner) => dialog.banner(banner),
            None => dialog,
        }
    }
}
