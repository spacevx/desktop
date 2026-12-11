use std::sync::{Arc, Mutex, PoisonError};

use desktop_git::Git;
use desktop_storage::{Database, StorageError};
use gpui_kit::{App, Global};

use crate::StateError;

#[derive(Clone, Debug)]
pub struct Storage(Arc<Mutex<Database>>);

impl Storage {
    pub fn new(database: Database) -> Self {
        Self(Arc::new(Mutex::new(database)))
    }

    pub fn run<T>(
        &self,
        operation: impl FnOnce(&Database) -> Result<T, StorageError>,
    ) -> Result<T, StateError> {
        let database = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(operation(&database)?)
    }
}

#[derive(Clone)]
pub struct Services {
    pub git: Git,
    pub storage: Storage,
}

impl Global for Services {}

impl Services {
    pub fn install(self, cx: &mut App) {
        cx.set_global(self);
    }

    pub fn get(cx: &App) -> Self {
        cx.global::<Self>().clone()
    }
}
