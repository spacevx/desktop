mod view;

use std::path::{Path, PathBuf};

use desktop_kit::{CheckboxValue, Select};
use desktop_state::{
    AppState, CreationDestination, CreationStatus, NewRepository, Popup, ReadmeChoice, Services,
    creation_destination, default_directory, repository_full_path,
};
use gpui_kit::{
    AppContext, Context, Entity, SharedString, Subscription, Task, Window,
    base::input::{InputEvent, InputState},
};

use super::{DialogShell, PopupDialog, parts::choose_directory};

const NO_TEMPLATE: &str = "None";

pub(crate) struct CreateRepositoryDialog {
    shell: DialogShell,
    name: Entity<InputState>,
    path: Entity<InputState>,
    description: Entity<InputState>,
    git_ignore: Entity<Select>,
    license: Entity<Select>,
    readme: ReadmeChoice,
    destination: CreationDestination,
    is_creating: bool,
    is_directory_writable: bool,
    has_initial_path: bool,
    destination_check: Option<Task<()>>,
    creation: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

struct InitialLocation {
    name: String,
    directory: String,
}

fn initial_location(
    initial: Option<&Path>,
    cx: &Context<'_, CreateRepositoryDialog>,
) -> InitialLocation {
    let shown =
        |path: Option<&Path>| path.map_or_default(|path| path.to_string_lossy().into_owned());
    if let Some(initial) = initial {
        return InitialLocation {
            name: shown(initial.file_name().map(Path::new)),
            directory: shown(initial.parent()),
        };
    }
    let directory = default_directory(&Services::get(cx).storage).unwrap_or_else(|error| {
        log::error!("cannot read the default repository directory: {error}");
        PathBuf::new()
    });
    InitialLocation {
        name: String::new(),
        directory: shown(Some(&directory)),
    }
}

fn template_select(
    label: &'static str,
    window: &mut Window,
    cx: &mut Context<'_, CreateRepositoryDialog>,
) -> Entity<Select> {
    cx.new(|cx| {
        let options = vec![SharedString::new_static(NO_TEMPLATE)];
        let mut select = Select::new(options, Some(0), window, cx);
        select.set_label(label, cx);
        select
    })
}

fn text_input(
    placeholder: &'static str,
    value: String,
    window: &mut Window,
    cx: &mut Context<'_, CreateRepositoryDialog>,
) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value)
    })
}

impl CreateRepositoryDialog {
    pub(crate) fn new(
        popup: Popup,
        initial: Option<&Path>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let location = initial_location(initial, cx);
        let name = text_input("repository name", location.name, window, cx);
        let path = text_input("repository path", location.directory, window, cx);
        let subscriptions = [
            cx.subscribe_in(&name, window, Self::location_event),
            cx.subscribe_in(&path, window, Self::location_event),
        ];
        let mut this = Self {
            shell: DialogShell::new(popup, cx),
            name,
            path,
            description: text_input("", String::new(), window, cx),
            git_ignore: template_select("Git ignore", window, cx),
            license: template_select("License", window, cx),
            readme: ReadmeChoice::Skip,
            destination: CreationDestination::Free,
            is_creating: false,
            is_directory_writable: true,
            has_initial_path: initial.is_some(),
            destination_check: None,
            creation: None,
            _subscriptions: subscriptions,
        };
        this.full_path_changed(cx);
        this
    }

    fn location_event(
        &mut self,
        _input: &Entity<InputState>,
        event: &InputEvent,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            InputEvent::Change => self.full_path_changed(cx),
            InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn full_path(&self, cx: &Context<'_, Self>) -> Option<PathBuf> {
        repository_full_path(&self.path.read(cx).value(), &self.name.read(cx).value())
    }

    fn full_path_changed(&mut self, cx: &mut Context<'_, Self>) {
        self.destination = CreationDestination::Free;
        self.destination_check = None;
        cx.notify();
        let Some(full_path) = self.full_path(cx) else {
            return;
        };
        let git = Services::get(cx).git;
        let check =
            cx.background_spawn(async move { creation_destination(&git, &full_path).await });
        self.destination_check = Some(cx.spawn(async move |this, cx| {
            let destination = check.await;
            this.update(cx, |this, cx| {
                this.destination = destination;
                cx.notify();
            })
            .ok();
        }));
    }

    fn can_create(&self, cx: &Context<'_, Self>) -> bool {
        self.full_path(cx).is_some()
            && !self.is_creating
            && self.destination != CreationDestination::Repository
    }

    fn set_readme(&mut self, value: CheckboxValue, cx: &mut Context<'_, Self>) {
        self.readme = match value {
            CheckboxValue::On => ReadmeChoice::Create,
            CheckboxValue::Off | CheckboxValue::Mixed => ReadmeChoice::Skip,
        };
        cx.notify();
    }

    fn submit(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_create(cx) {
            return;
        }
        let Some(path) = self.full_path(cx) else {
            return;
        };
        let new = NewRepository {
            path,
            name: self.name.read(cx).value().to_string(),
            description: self.description.read(cx).value().to_string(),
            readme: self.readme,
        };
        let directory = PathBuf::from(self.path.read(cx).value().as_ref());
        let creating =
            AppState::global(cx).update(cx, |state, cx| state.create_repository(new, cx));
        self.is_creating = true;
        cx.notify();
        self.creation = Some(cx.spawn(async move |this, cx| {
            let status = creating.await;
            this.update(cx, |this, cx| this.finish_creating(status, directory, cx))
                .ok();
        }));
    }

    fn finish_creating(
        &mut self,
        status: CreationStatus,
        directory: PathBuf,
        cx: &mut Context<'_, Self>,
    ) {
        self.is_creating = false;
        cx.notify();
        match status {
            CreationStatus::DirectoryNotWritable => self.is_directory_writable = false,
            CreationStatus::Failed => self.is_directory_writable = true,
            CreationStatus::Created => {
                if !self.has_initial_path {
                    AppState::global(cx).update(cx, |state, cx| {
                        state.remember_default_directory(directory, cx);
                    });
                }
                self.shell.dismiss(cx);
            }
        }
    }

    fn add_instead(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let path = self.full_path(cx);
        self.shell.dismiss(cx);
        if path.is_some() {
            AppState::global(cx).update(cx, |state, cx| {
                state.show_popup(Popup::AddExistingRepository { path }, cx);
            });
        }
    }

    fn choose(window: &mut Window, cx: &mut Context<'_, Self>) {
        let chosen = choose_directory(cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(directory) = chosen.await else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                let shown = directory.to_string_lossy().into_owned();
                this.path
                    .update(cx, |input, cx| input.set_value(shown, window, cx));
                this.full_path_changed(cx);
            })
            .ok();
        })
        .detach();
    }
}

impl PopupDialog for CreateRepositoryDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }
}
