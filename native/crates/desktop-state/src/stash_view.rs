use std::sync::Arc;

use desktop_git::StashEntry;
use desktop_models::{CommittedFileChange, Diff};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum StashFiles {
    #[default]
    NotLoaded,
    Loading,
    Loaded(Vec<CommittedFileChange>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct StashSelection {
    file_id: Option<String>,
    diff: Option<Arc<Diff>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StashFileRequest<'a> {
    KeepCurrent,
    File(&'a str),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StashState {
    entry: Option<StashEntry>,
    files: StashFiles,
    view: Option<StashSelection>,
}

impl StashState {
    pub const fn entry(&self) -> Option<&StashEntry> {
        self.entry.as_ref()
    }

    pub const fn files(&self) -> &StashFiles {
        &self.files
    }

    pub fn loaded_files(&self) -> &[CommittedFileChange] {
        match &self.files {
            StashFiles::Loaded(files) => files,
            StashFiles::NotLoaded | StashFiles::Loading => &[],
        }
    }

    pub const fn is_shown(&self) -> bool {
        self.view.is_some()
    }

    pub fn selected_file(&self) -> Option<&CommittedFileChange> {
        let id = self.view.as_ref()?.file_id.as_deref()?;
        self.loaded_files().iter().find(|file| file.id() == id)
    }

    pub fn diff(&self) -> Option<&Arc<Diff>> {
        self.view.as_ref()?.diff.as_ref()
    }

    pub fn replace_entry(&mut self, entry: Option<StashEntry>) -> Option<String> {
        let is_same = self.entry.as_ref().map(|current| &current.stash_sha)
            == entry.as_ref().map(|next| &next.stash_sha);
        if !is_same {
            self.files = StashFiles::NotLoaded;
            self.view = match (&self.view, &entry) {
                (Some(_), Some(_)) => Some(StashSelection::default()),
                (Some(_) | None, None) | (None, Some(_)) => None,
            };
        }
        self.entry = entry;
        match (&self.entry, &self.files) {
            (Some(entry), StashFiles::NotLoaded) => {
                self.files = StashFiles::Loading;
                Some(entry.stash_sha.clone())
            }
            (Some(_), StashFiles::Loading | StashFiles::Loaded(_)) | (None, _) => None,
        }
    }

    pub fn apply_files(&mut self, stash_sha: &str, files: Vec<CommittedFileChange>) -> bool {
        let is_current = self
            .entry
            .as_ref()
            .is_some_and(|entry| entry.stash_sha == stash_sha);
        if !is_current {
            return false;
        }
        let first = files.first().map(CommittedFileChange::id);
        self.files = StashFiles::Loaded(files);
        match &mut self.view {
            Some(view) if view.file_id.is_none() => {
                view.file_id = first;
                true
            }
            Some(_) | None => false,
        }
    }

    pub fn show(&mut self, request: StashFileRequest<'_>) {
        let files = self.loaded_files();
        let has_file = |id: &str| files.iter().any(|file| file.id() == id);
        let first = files.first().map(CommittedFileChange::id);
        let current = self.view.as_ref().and_then(|view| view.file_id.clone());
        let file_id = match request {
            StashFileRequest::KeepCurrent => current.filter(|id| has_file(id)).or(first),
            StashFileRequest::File(id) => has_file(id).then(|| id.to_owned()),
        };
        self.view = Some(StashSelection {
            file_id,
            diff: None,
        });
    }

    pub fn hide(&mut self) -> bool {
        self.view.take().is_some()
    }

    pub fn apply_diff(&mut self, file_id: &str, diff: Diff) -> bool {
        match &mut self.view {
            Some(view) if view.file_id.as_deref() == Some(file_id) => {
                view.diff = Some(Arc::new(diff));
                true
            }
            Some(_) | None => false,
        }
    }
}

#[cfg(test)]
mod tests;
