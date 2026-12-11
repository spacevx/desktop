use std::path::PathBuf;

use desktop_git::{Git, RepositoryType, get_repository_type};
use desktop_models::Repository;
use gpui_kit::{AppContext, Context, Task};

use super::{AppState, CloningRepository};
use crate::{
    AddedRepositories, NewRepository, Popup, RepositoryCreation, StateError, Storage,
    add_repositories, clone_destination::cloned_repository_name, create_repository,
    load_repositories, match_existing_repository, remember_default_directory,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreationStatus {
    Created,
    DirectoryNotWritable,
    Failed,
}

struct CreatedRepository {
    warnings: Vec<StateError>,
    added: AddedRepositories,
    repositories: Vec<Repository>,
}

type CreationOutcome = Result<Option<CreatedRepository>, StateError>;

async fn create_and_add(git: Git, storage: Storage, new: NewRepository) -> CreationOutcome {
    match create_repository(&git, &new).await? {
        RepositoryCreation::DirectoryNotWritable => Ok(None),
        RepositoryCreation::Created { warnings } => {
            let added = add_repositories(&git, &storage, &[new.path]).await?;
            let repositories = load_repositories(&storage)?;
            Ok(Some(CreatedRepository {
                warnings,
                added,
                repositories,
            }))
        }
    }
}

impl CloningRepository {
    pub fn name(&self) -> &str {
        cloned_repository_name(&self.url)
    }
}

impl AppState {
    pub fn popups(&self) -> &[Popup] {
        &self.popups
    }

    pub fn dismiss_popup(&mut self, popup: &Popup, cx: &mut Context<'_, Self>) {
        let shown = self.popups.len();
        self.popups.retain(|existing| existing != popup);
        if self.popups.len() != shown {
            cx.notify();
        }
    }

    pub fn remember_default_directory(&self, directory: PathBuf, cx: &Context<'_, Self>) {
        self.persist(cx, move |storage| {
            remember_default_directory(storage, &directory)
        });
    }

    pub fn create_repository(
        &mut self,
        new: NewRepository,
        cx: &mut Context<'_, Self>,
    ) -> Task<CreationStatus> {
        let git = self.services.git.clone();
        let storage = self.services.storage.clone();
        let work = cx.background_spawn(create_and_add(git, storage, new));
        let (sender, receiver) = async_channel::bounded(1);
        cx.spawn(async move |this, cx| {
            let outcome = work.await;
            let status = this
                .update(cx, |this, cx| this.finish_creating(outcome, cx))
                .unwrap_or(CreationStatus::Failed);
            sender.try_send(status).ok();
        })
        .detach();
        cx.background_spawn(async move { receiver.recv().await.unwrap_or(CreationStatus::Failed) })
    }

    fn finish_creating(
        &mut self,
        outcome: CreationOutcome,
        cx: &mut Context<'_, Self>,
    ) -> CreationStatus {
        let created = match outcome {
            Ok(Some(created)) => created,
            Ok(None) => return CreationStatus::DirectoryNotWritable,
            Err(error) => {
                self.report_error(error, cx);
                return CreationStatus::Failed;
            }
        };
        self.repositories = created.repositories;
        for warning in created.warnings {
            self.report_error(warning, cx);
        }
        cx.notify();
        match created.added.repositories.last() {
            Some(repository) => {
                self.select_repository(repository.id, cx);
                CreationStatus::Created
            }
            None => CreationStatus::Failed,
        }
    }

    pub fn open_dropped_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<'_, Self>) {
        match paths.as_slice() {
            [] => {}
            [path] => self.open_dropped_path(path.clone(), cx),
            [_, _, ..] => self.add_repositories(paths, cx),
        }
    }

    fn open_dropped_path(&self, path: PathBuf, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let work = cx.background_spawn(async move {
            match get_repository_type(&git, &path).await {
                Ok(RepositoryType::Regular {
                    top_level_working_directory,
                    ..
                }) => top_level_working_directory,
                Ok(
                    RepositoryType::Bare | RepositoryType::Missing | RepositoryType::Unsafe { .. },
                ) => path,
                Err(error) => {
                    log::error!("Could not determine repository type: {error}");
                    path
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let path = work.await;
            this.update(cx, |this, cx| this.show_dropped_repository(path, cx))
                .ok();
        })
        .detach();
    }

    fn show_dropped_repository(&mut self, path: PathBuf, cx: &mut Context<'_, Self>) {
        let existing = match_existing_repository(&self.repositories, &path);
        match existing.map(|repository| repository.id) {
            Some(id) => self.select_repository(id, cx),
            None => self.show_popup(Popup::AddExistingRepository { path: Some(path) }, cx),
        }
    }
}
