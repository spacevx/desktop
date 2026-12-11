use std::sync::Arc;

use desktop_git::get_history_authors;
use desktop_models::{Commit, CommitContext};
use gpui_kit::{AppContext, Context, Task};

use super::RepositoryState;
use crate::{
    Author, CoAuthorProvider, HistoryAuthorProvider, Tip, co_author_trailers, is_github_hosted,
    restore_co_authors, unknown_usernames,
};

const HISTORY_AUTHOR_LIMIT: usize = 2000;

pub(super) struct CoAuthorSlot {
    is_shown: bool,
    authors: Vec<Author>,
    provider: Arc<dyn CoAuthorProvider>,
    load: Option<Task<()>>,
}

impl Default for CoAuthorSlot {
    fn default() -> Self {
        Self {
            is_shown: false,
            authors: Vec::new(),
            provider: Arc::new(HistoryAuthorProvider::default()),
            load: None,
        }
    }
}

impl RepositoryState {
    pub fn is_co_author_input_enabled(&self) -> bool {
        is_github_hosted(&self.repository, &self.remotes)
    }

    pub const fn shows_co_authors(&self) -> bool {
        self.co_authors.is_shown
    }

    pub fn is_co_author_input_visible(&self) -> bool {
        self.co_authors.is_shown && self.is_co_author_input_enabled()
    }

    pub fn co_authors(&self) -> &[Author] {
        &self.co_authors.authors
    }

    pub fn co_author_provider(&self) -> Arc<dyn CoAuthorProvider> {
        Arc::clone(&self.co_authors.provider)
    }

    pub fn set_show_co_authors(&mut self, is_shown: bool, cx: &mut Context<'_, Self>) {
        if self.is_committing {
            return;
        }
        self.co_authors.is_shown = is_shown;
        if is_shown {
            self.load_co_author_candidates(cx);
        } else {
            self.co_authors.authors.clear();
        }
        cx.notify();
    }

    pub fn toggle_co_authors(&mut self, cx: &mut Context<'_, Self>) {
        let is_shown = !self.co_authors.is_shown;
        self.set_show_co_authors(is_shown, cx);
    }

    pub fn set_co_authors(&mut self, authors: Vec<Author>, cx: &mut Context<'_, Self>) {
        if self.is_committing || self.co_authors.authors == authors {
            return;
        }
        self.co_authors.authors = authors;
        cx.notify();
    }

    pub fn load_co_author_candidates(&mut self, cx: &mut Context<'_, Self>) {
        if matches!(self.tip, Tip::Unborn { .. }) || self.co_authors.load.is_some() {
            return;
        }
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let own_email = self
            .commit_author
            .as_ref()
            .map(|identity| identity.email.clone());
        let load = cx.background_spawn(async move {
            get_history_authors(&git, &repository, HISTORY_AUTHOR_LIMIT).await
        });
        self.co_authors.load = Some(cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(authors) => {
                        let provider = HistoryAuthorProvider::new(&authors, own_email.as_deref());
                        this.co_authors.provider = Arc::new(provider);
                    }
                    Err(error) => log::warn!("cannot list the authors of the history: {error}"),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    pub fn with_co_author_trailers(&self, mut context: CommitContext) -> CommitContext {
        if self.is_co_author_input_enabled() {
            context
                .trailers
                .extend(co_author_trailers(&self.co_authors.authors));
        }
        context
    }

    pub fn unknown_co_authors(&self) -> Vec<String> {
        if self.is_co_author_input_visible() {
            unknown_usernames(&self.co_authors.authors)
        } else {
            Vec::new()
        }
    }

    pub(super) fn restore_co_authors_from(&mut self, commit: &Commit) {
        if !self.is_co_author_input_enabled() {
            return;
        }
        let Some(restored) = restore_co_authors(commit, &self.co_authors.authors) else {
            return;
        };
        self.commit_message.description = restored.description;
        self.co_authors.authors = restored.authors;
        if !self.co_authors.authors.is_empty() {
            self.co_authors.is_shown = true;
        }
    }
}
