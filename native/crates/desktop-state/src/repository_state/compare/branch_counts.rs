use desktop_models::{AheadBehind, Branch};
use gpui_kit::{AppContext, Context};

use crate::{AheadBehindKey, RepositoryState, load_branch_ahead_behind};

impl RepositoryState {
    fn ahead_behind_key(&self, branch: &Branch) -> Option<AheadBehindKey> {
        let current = self.tip.branch()?;
        Some(AheadBehindKey {
            from: current.tip.clone(),
            to: branch.tip.clone(),
        })
    }

    pub fn branch_ahead_behind(&self, branch: &Branch) -> Option<AheadBehind> {
        let key = self.ahead_behind_key(branch)?;
        self.compare.counts.get(&key)
    }

    pub fn request_branch_ahead_behind(&mut self, branch: &Branch, cx: &mut Context<'_, Self>) {
        let Some(key) = self.ahead_behind_key(branch) else {
            return;
        };
        if self.compare.counts.request(key) && !self.compare.counts.is_busy() {
            self.count_next_branch(cx);
        }
    }

    fn count_next_branch(&mut self, cx: &mut Context<'_, Self>) {
        let Some(key) = self.compare.counts.start_next() else {
            return;
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work = cx.background_spawn(async move {
            let value = load_branch_ahead_behind(&git, &repository, &key).await;
            (key, value)
        });
        self.compare.count_task = Some(cx.spawn(async move |this, cx| {
            let (key, value) = work.await;
            this.update(cx, |this, cx| {
                this.compare.counts.finish(key, value);
                this.count_next_branch(cx);
                cx.notify();
            })
            .ok();
        }));
    }
}
