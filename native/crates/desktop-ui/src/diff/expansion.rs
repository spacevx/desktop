use std::sync::Arc;

use desktop_models::{Diff, DiffHunkExpansionType};
use desktop_state::{
    DiffBody, DiffExpansion, DiffPresentation, HunkExpansion, Services, TextDiffRows,
    load_diff_file_contents,
};
use gpui_kit::{AppContext, Context};

use super::{ChangesPane, diff_menu::ExpandMenu, text_diff};

impl ChangesPane {
    pub(super) fn load_file_contents(&mut self, cx: &mut Context<'_, Self>) {
        self.expansion_task = None;
        let Some(shown) = &self.shown else {
            return;
        };
        let DiffPresentation::Text(text) =
            DiffPresentation::of(&shown.file, &shown.diff, self.large_diffs)
        else {
            return;
        };
        let text = text.clone();
        let file = shown.file.clone();
        let diff = Arc::clone(&shown.diff);
        let git = Services::get(cx).git;
        let repository = self.repository.read(cx).repository().clone();
        let work = cx.background_spawn(async move {
            let contents = load_diff_file_contents(&git, &repository, &file).await;
            let expansion = DiffExpansion::new(&text, &contents)?;
            let rows = TextDiffRows::build(expansion.text(), HunkExpansion::Enabled);
            Some((expansion, rows))
        });
        self.expansion_task = Some(cx.spawn(async move |this, cx| {
            if let Some((expansion, rows)) = work.await {
                this.update(cx, |this, cx| {
                    this.apply_expansion(&diff, expansion, rows, cx);
                })
                .ok();
            }
        }));
    }

    fn apply_expansion(
        &mut self,
        diff: &Arc<Diff>,
        expansion: DiffExpansion,
        rows: TextDiffRows,
        cx: &mut Context<'_, Self>,
    ) {
        let layout = self.interaction.options.layout;
        let Some(shown) = self
            .shown
            .as_mut()
            .filter(|shown| Arc::ptr_eq(&shown.diff, diff))
        else {
            return;
        };
        shown.body = DiffBody::Text(rows);
        shown.expansion = Some(expansion);
        let count = text_diff::row_count(&shown.body, layout);
        self.expansion_task = None;
        self.reset_rows(count, true);
        cx.notify();
    }

    fn rebuild(&mut self, expansion: DiffExpansion, cx: &mut Context<'_, Self>) {
        let Some(shown) = &self.shown else {
            return;
        };
        let diff = Arc::clone(&shown.diff);
        let work = cx.background_spawn(async move {
            let rows = TextDiffRows::build(expansion.text(), HunkExpansion::Enabled);
            (expansion, rows)
        });
        self.expansion_task = Some(cx.spawn(async move |this, cx| {
            let (expansion, rows) = work.await;
            this.update(cx, |this, cx| {
                this.apply_expansion(&diff, expansion, rows, cx);
            })
            .ok();
        }));
    }

    fn expansion(&self) -> Option<&DiffExpansion> {
        self.shown
            .as_ref()
            .and_then(|shown| shown.expansion.as_ref())
    }

    pub(super) fn expand_hunk(
        &mut self,
        hunk_index: usize,
        expansion: DiffHunkExpansionType,
        cx: &mut Context<'_, Self>,
    ) {
        let expanded = self
            .expansion()
            .and_then(|current| current.expand_hunk(hunk_index, expansion));
        if let Some(expanded) = expanded {
            self.rebuild(expanded, cx);
        }
    }

    pub(super) fn expand_whole_file(&mut self, cx: &mut Context<'_, Self>) {
        let expanded = self.expansion().and_then(DiffExpansion::expand_whole_file);
        if let Some(expanded) = expanded {
            self.rebuild(expanded, cx);
        }
    }

    pub(super) fn collapse_expanded_lines(&mut self, cx: &mut Context<'_, Self>) {
        let collapsed = self.expansion().and_then(DiffExpansion::collapse);
        if let Some(collapsed) = collapsed {
            self.rebuild(collapsed, cx);
        }
    }

    pub(super) fn expand_menu(&self) -> ExpandMenu {
        match self.expansion() {
            None => ExpandMenu::Unavailable,
            Some(expansion) if expansion.is_whole_file_expanded() => ExpandMenu::Expanded,
            Some(expansion) => ExpandMenu::Expandable {
                can_expand_whole: expansion.can_expand_whole_file(),
            },
        }
    }
}
