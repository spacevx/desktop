use std::path::PathBuf;

use async_channel::Receiver;
use desktop_models::{CloneOptions, ProgressStep, Repository};
use gpui_kit::{AppContext, Context};

use super::{AppState, CloningRepository};
use crate::{
    AddedRepositories, StateError, add_repositories, clone_repository, load_repositories,
    remember_selected_repository, remove_repository,
};

const CLONE_IN_PROGRESS: &str = "Another repository is already being cloned.";

type AddOutcome = Result<(AddedRepositories, Vec<Repository>), StateError>;

impl AppState {
    pub fn add_repositories(&mut self, paths: Vec<PathBuf>, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let storage = self.services.storage.clone();
        let work = cx.background_spawn(async move {
            let added = add_repositories(&git, &storage, &paths).await?;
            Ok((added, load_repositories(&storage)?))
        });
        cx.spawn(async move |this, cx| {
            let outcome: AddOutcome = work.await;
            this.update(cx, |this, cx| this.finish_adding(outcome, cx))
                .ok();
        })
        .detach();
    }

    fn finish_adding(&mut self, outcome: AddOutcome, cx: &mut Context<'_, Self>) {
        match outcome {
            Ok((added, repositories)) => {
                self.repositories = repositories;
                if let Some(message) = added.invalid_paths_message() {
                    self.report_error(StateError::Message(message), cx);
                }
                if let Some(repository) = added.repositories.last() {
                    self.select_repository(repository.id, cx);
                }
            }
            Err(error) => self.report_error(error, cx),
        }
        cx.notify();
    }

    pub fn remove_repository(&mut self, id: i64, cx: &mut Context<'_, Self>) {
        let storage = self.services.storage.clone();
        let work = cx.background_spawn(async move {
            remove_repository(&storage, id)?;
            load_repositories(&storage)
        });
        cx.spawn(async move |this, cx| {
            let outcome = work.await;
            this.update(cx, |this, cx| this.finish_removing(id, outcome, cx))
                .ok();
        })
        .detach();
    }

    fn finish_removing(
        &mut self,
        id: i64,
        outcome: Result<Vec<Repository>, StateError>,
        cx: &mut Context<'_, Self>,
    ) {
        match outcome {
            Ok(repositories) => {
                self.repositories = repositories;
                self.tracked.remove(&id);
                if self.selected_repository_id == Some(id) {
                    self.select_after_removal(cx);
                }
            }
            Err(error) => self.report_error(error, cx),
        }
        cx.notify();
    }

    fn select_after_removal(&mut self, cx: &mut Context<'_, Self>) {
        self.selected_repository_id = None;
        match self.repositories.first().map(|repository| repository.id) {
            Some(next) => self.select_repository(next, cx),
            None => self.persist(cx, |storage| remember_selected_repository(storage, None)),
        }
    }

    pub fn clone_repository(
        &mut self,
        url: String,
        path: PathBuf,
        options: CloneOptions,
        cx: &mut Context<'_, Self>,
    ) {
        if self.cloning.is_some() {
            self.report_error(StateError::Message(CLONE_IN_PROGRESS.to_owned()), cx);
            return;
        }
        self.cloning = Some(CloningRepository {
            url: url.clone(),
            path: path.clone(),
            progress: None,
        });
        cx.notify();
        let git = self.services.git.clone();
        let (sender, receiver) = async_channel::unbounded();
        let destination = path.clone();
        let work = cx.background_spawn(async move {
            clone_repository(&git, &url, &destination, &options, sender).await
        });
        Self::follow_clone_progress(receiver, cx);
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                this.cloning = None;
                match result {
                    Ok(()) => this.add_repositories(vec![path], cx),
                    Err(error) => this.report_error(error, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn follow_clone_progress(receiver: Receiver<ProgressStep>, cx: &mut Context<'_, Self>) {
        cx.spawn(async move |this, cx| {
            while let Ok(step) = receiver.recv().await {
                let updated = this.update(cx, |this, cx| {
                    if let Some(cloning) = &mut this.cloning {
                        cloning.progress = Some(step);
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }
}
