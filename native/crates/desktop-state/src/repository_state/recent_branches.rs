use desktop_models::Branch;

use super::RepositoryState;

impl RepositoryState {
    pub fn recent_branches(&self) -> &[Branch] {
        &self.recent_branches
    }
}
