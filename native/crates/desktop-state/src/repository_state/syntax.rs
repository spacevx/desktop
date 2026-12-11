use std::sync::Arc;

use desktop_models::{CommittedFileChange, Diff, WorkingDirectoryFileChange};
use gpui_kit::{App, AppContext, Context, Task};

use super::RepositoryState;
use crate::{
    DiffSyntax,
    syntax_highlighting::{
        HighlightContents, LineFilters, highlight_version, line_filters,
        load_committed_highlight_contents, load_highlight_contents,
    },
};

struct HighlightJob {
    file: WorkingDirectoryFileChange,
    contents: HighlightContents,
    filters: LineFilters,
}

impl HighlightJob {
    fn old_path(&self) -> &str {
        self.file.status.old_path().unwrap_or(&self.file.path)
    }
}

impl RepositoryState {
    pub fn load_committed_syntax(
        &self,
        file: CommittedFileChange,
        diff: &Diff,
        cx: &App,
    ) -> Task<Option<DiffSyntax>> {
        let Some(filters) = diff.as_text().map(line_filters) else {
            return Task::ready(None);
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        cx.background_spawn(async move {
            let contents = load_committed_highlight_contents(&git, &repository, &file).await;
            let old_path = file.status.old_path().unwrap_or(&file.path);
            let old = highlight_version(old_path, contents.old.as_deref(), &filters.old);
            let new = highlight_version(&file.path, contents.new.as_deref(), &filters.new);
            Some(DiffSyntax::new(old, new))
        })
    }

    pub(super) fn load_syntax(&mut self, cx: &mut Context<'_, Self>) {
        if self.changes.syntax().is_some() {
            return;
        }
        let file = self.changes.selected_file().cloned();
        let diff = self.changes.diff().cloned();
        let (Some(file), Some(diff)) = (file, diff) else {
            self.syntax_task = None;
            return;
        };
        let Some(filters) = diff.as_text().map(line_filters) else {
            self.syntax_task = None;
            return;
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work = cx.background_spawn(async move {
            let contents = load_highlight_contents(&git, &repository, &file).await;
            HighlightJob {
                file,
                contents,
                filters,
            }
        });
        self.syntax_task = Some(cx.spawn(async move |this, cx| {
            let job = Arc::new(work.await);
            let old_job = Arc::clone(&job);
            let old = cx.background_spawn(async move {
                highlight_version(
                    old_job.old_path(),
                    old_job.contents.old.as_deref(),
                    &old_job.filters.old,
                )
            });
            let new_job = Arc::clone(&job);
            let new = cx.background_spawn(async move {
                highlight_version(
                    &new_job.file.path,
                    new_job.contents.new.as_deref(),
                    &new_job.filters.new,
                )
            });
            let syntax = DiffSyntax::new(old.await, new.await);
            let file_id = job.file.id();
            this.update(cx, |this, cx| {
                this.finish_syntax(&file_id, &diff, syntax, cx);
            })
            .ok();
        }));
    }

    fn finish_syntax(
        &mut self,
        file_id: &str,
        diff: &Arc<Diff>,
        syntax: DiffSyntax,
        cx: &mut Context<'_, Self>,
    ) {
        if self.changes.apply_syntax(file_id, diff, syntax) {
            cx.notify();
        }
    }
}
