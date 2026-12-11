mod changes_filter;
mod commits;
mod confirmations;
mod dialogs;
mod force_push;
mod interface;
mod operations;
mod preferences;
mod repositories;
mod worktrees;

use std::{collections::HashMap, path::PathBuf};

use desktop_models::{ProgressStep, Repository};
use gpui_kit::{App, AppContext, Context, Entity, Global, Subscription};

pub use self::{
    changes_filter::FilteredCommitConfirmation, confirmations::DiscardOrigin,
    dialogs::CreationStatus,
};

use crate::{
    Banner, Confirmations, DiffOptions, Foldout, Integrations, Popup, RepositoryState, Services,
    Settings, StateError, Storage, last_selected_repository_id, load_confirmations,
    load_repositories, remember_selected_repository,
};

pub const DEFAULT_SIDEBAR_WIDTH: f32 = 250.0;

#[derive(Clone, Debug, PartialEq)]
pub struct CloningRepository {
    pub url: String,
    pub path: PathBuf,
    pub progress: Option<ProgressStep>,
}

struct TrackedRepository {
    state: Entity<RepositoryState>,
    _subscription: Subscription,
}

pub struct AppState {
    services: Services,
    repositories: Vec<Repository>,
    tracked: HashMap<i64, TrackedRepository>,
    selected_repository_id: Option<i64>,
    cloning: Option<CloningRepository>,
    foldout: Option<Foldout>,
    popups: Vec<Popup>,
    sidebar_width: f32,
    changes_filter: changes_filter::ChangesFilterPreferences,
    confirmations: Confirmations,
    banner: Option<Banner>,
}

struct GlobalAppState(Entity<AppState>);

impl Global for GlobalAppState {}

fn logged<T: Default>(result: Result<T, StateError>, action: &str) -> T {
    result.unwrap_or_else(|error| {
        log::error!("Could not {action}: {error}");
        T::default()
    })
}

impl AppState {
    pub fn install(cx: &mut App) -> Entity<Self> {
        DiffOptions::install(cx);
        Integrations::install(cx);
        Settings::install(cx);
        let services = Services::get(cx);
        let state = cx.new(|cx| {
            let mut state = Self::load(services);
            state.select_initial_repository(cx);
            state
        });
        cx.set_global(GlobalAppState(state.clone()));
        state
    }

    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalAppState>().0.clone()
    }

    pub fn try_global(cx: &App) -> Option<Entity<Self>> {
        cx.try_global::<GlobalAppState>()
            .map(|global| global.0.clone())
    }

    fn load(services: Services) -> Self {
        let storage = &services.storage;
        let repositories = logged(load_repositories(storage), "load the repositories");
        let selected = logged(last_selected_repository_id(storage), "read the selection");
        let sidebar_width = logged(interface::stored_sidebar_width(storage), "read the layout");
        let changes_filter = logged(
            changes_filter::ChangesFilterPreferences::load(storage),
            "read the changes filter preferences",
        );
        Self {
            repositories,
            tracked: HashMap::new(),
            selected_repository_id: selected,
            cloning: None,
            foldout: None,
            popups: Vec::new(),
            sidebar_width: sidebar_width.unwrap_or(DEFAULT_SIDEBAR_WIDTH),
            changes_filter,
            confirmations: logged(load_confirmations(storage), "read the confirmations"),
            banner: None,
            services,
        }
    }

    fn select_initial_repository(&mut self, cx: &mut Context<'_, Self>) {
        let remembered = self.selected_repository_id.filter(|id| {
            self.repositories
                .iter()
                .any(|repository| repository.id == *id)
        });
        let initial = remembered.or_else(|| self.repositories.first().map(|first| first.id));
        self.selected_repository_id = None;
        if let Some(id) = initial {
            self.select_repository(id, cx);
        }
    }

    pub const fn services(&self) -> &Services {
        &self.services
    }

    pub fn repositories(&self) -> &[Repository] {
        &self.repositories
    }

    pub const fn selected_repository_id(&self) -> Option<i64> {
        self.selected_repository_id
    }

    pub fn selected_repository(&self) -> Option<&Entity<RepositoryState>> {
        let tracked = self.tracked.get(&self.selected_repository_id?)?;
        Some(&tracked.state)
    }

    pub const fn cloning(&self) -> Option<&CloningRepository> {
        self.cloning.as_ref()
    }

    pub fn select_repository(&mut self, id: i64, cx: &mut Context<'_, Self>) {
        let Some(repository) = self
            .repositories
            .iter()
            .find(|repository| repository.id == id)
        else {
            return;
        };
        let state = self.track(repository.clone(), cx);
        state.update(cx, RepositoryState::refresh);
        if self.selected_repository_id != Some(id) {
            self.selected_repository_id = Some(id);
            self.persist(cx, move |storage| {
                remember_selected_repository(storage, Some(id))
            });
        }
        cx.notify();
    }

    pub fn refresh_selected_repository(&self, cx: &mut Context<'_, Self>) {
        if let Some(state) = self.selected_repository() {
            state.update(cx, RepositoryState::refresh);
        }
    }

    fn track(
        &mut self,
        repository: Repository,
        cx: &mut Context<'_, Self>,
    ) -> Entity<RepositoryState> {
        if let Some(tracked) = self.tracked.get(&repository.id) {
            return tracked.state.clone();
        }
        let id = repository.id;
        let services = self.services.clone();
        let state = cx.new(|_| RepositoryState::new(repository, services));
        let subscription = cx.subscribe(&state, |this, repository, event, cx| {
            this.on_repository_event(&repository, event, cx);
        });
        let tracked = TrackedRepository {
            state: state.clone(),
            _subscription: subscription,
        };
        self.tracked.insert(id, tracked);
        state
    }

    fn persist(
        &self,
        cx: &Context<'_, Self>,
        operation: impl FnOnce(&Storage) -> Result<(), StateError> + Send + 'static,
    ) {
        let storage = self.services.storage.clone();
        cx.background_spawn(async move {
            if let Err(error) = operation(&storage) {
                log::error!("Could not save the application state: {error}");
            }
        })
        .detach();
    }
}
