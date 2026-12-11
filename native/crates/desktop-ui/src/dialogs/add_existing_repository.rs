use std::path::{Path, PathBuf};

use desktop_git::{GitError, RepositoryType, add_safe_directory, get_repository_type};
use desktop_kit::{
    Button, LinkButton, OkCancelButtonGroup, TextBox, Theme,
    tokens::{Tokens, dialogs as metrics},
};
use desktop_state::{AppState, Popup, Services, resolved_path, unquoted_path};
use gpui_kit::{
    AppContext, ClickEvent, Context, Div, Entity, IntoElement, ParentElement, Render, Subscription,
    Task, Window,
    base::input::{InputEvent, InputState},
    div,
    prelude::FluentBuilder,
};

use super::{
    DialogShell, PopupDialog, action,
    parts::{
        DescriptionKind, choose_directory, input_description, paragraph, reference, row, words,
    },
};

const BARE_MESSAGE: &str = "This directory appears to be a bare repository. Bare repositories are not currently supported.";

#[derive(Clone, Debug, PartialEq, Eq)]
enum PathProblem {
    NotARepository,
    Bare,
    Unsafe { path: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ValidationIntent {
    Add,
    Recheck,
}

struct Validation {
    entered: String,
    intent: ValidationIntent,
}

pub(crate) struct AddExistingRepositoryDialog {
    shell: DialogShell,
    path: Entity<InputState>,
    problem: Option<PathProblem>,
    validation: Option<Task<()>>,
    _subscription: Subscription,
}

impl AddExistingRepositoryDialog {
    pub(crate) fn new(
        popup: Popup,
        path: Option<&Path>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let initial = path.map_or_default(|path| path.to_string_lossy().into_owned());
        let path = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("repository path")
                .default_value(initial)
        });
        let subscription =
            cx.subscribe_in(&path, window, |_, _, _: &InputEvent, _, cx| cx.notify());
        Self {
            shell: DialogShell::new(popup, cx),
            path,
            problem: None,
            validation: None,
            _subscription: subscription,
        }
    }

    fn entered_path(&self, cx: &Context<'_, Self>) -> String {
        self.path.read(cx).value().to_string()
    }

    fn focus_path(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.path.update(cx, |path, cx| path.focus(window, cx));
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.validate(ValidationIntent::Add, window, cx);
    }

    fn validate(
        &mut self,
        intent: ValidationIntent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let entered = self.entered_path(cx);
        let repository_path = PathBuf::from(unquoted_path(&entered));
        if repository_path.as_os_str().is_empty() {
            self.problem = None;
            self.focus_path(window, cx);
            cx.notify();
            return;
        }
        let git = Services::get(cx).git;
        let check =
            cx.background_spawn(async move { get_repository_type(&git, &repository_path).await });
        let validation = Validation { entered, intent };
        self.validation = Some(cx.spawn_in(window, async move |this, cx| {
            let kind = check.await;
            this.update_in(cx, |this, window, cx| {
                this.finish_validation(&validation, kind, window, cx);
            })
            .ok();
        }));
    }

    fn finish_validation(
        &mut self,
        validation: &Validation,
        kind: Result<RepositoryType, GitError>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.entered_path(cx) != validation.entered {
            return;
        }
        let kind = match kind {
            Ok(kind) => kind,
            Err(error) => {
                AppState::global(cx).update(cx, |state, cx| state.report_error(error, cx));
                return;
            }
        };
        self.problem = match kind {
            RepositoryType::Regular { .. } => None,
            RepositoryType::Bare => Some(PathProblem::Bare),
            RepositoryType::Missing => Some(PathProblem::NotARepository),
            RepositoryType::Unsafe { path } => Some(PathProblem::Unsafe { path }),
        };
        cx.notify();
        match (validation.intent, self.problem.is_some()) {
            (ValidationIntent::Recheck, _) => {}
            (ValidationIntent::Add, true) => self.focus_path(window, cx),
            (ValidationIntent::Add, false) => self.add_repository(&validation.entered, cx),
        }
    }

    fn add_repository(&self, entered: &str, cx: &mut Context<'_, Self>) {
        let path = resolved_path(entered);
        self.shell.dismiss(cx);
        AppState::global(cx).update(cx, |state, cx| state.add_repositories(vec![path], cx));
    }

    fn trust_directory(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(PathProblem::Unsafe { path }) = self.problem.clone() else {
            return;
        };
        let git = Services::get(cx).git;
        let trust =
            cx.background_spawn(async move { add_safe_directory(&git, Path::new(&path)).await });
        self.validation = Some(cx.spawn_in(window, async move |this, cx| {
            let trusted = trust.await;
            this.update_in(cx, |this, window, cx| match trusted {
                Ok(()) => this.validate(ValidationIntent::Recheck, window, cx),
                Err(error) => {
                    AppState::global(cx).update(cx, |state, cx| state.report_error(error, cx));
                }
            })
            .ok();
        }));
    }

    fn create_instead(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let path = resolved_path(&self.entered_path(cx));
        self.shell.dismiss(cx);
        AppState::global(cx).update(cx, |state, cx| {
            state.show_popup(Popup::CreateRepository { path: Some(path) }, cx);
        });
    }

    fn choose(window: &mut Window, cx: &mut Context<'_, Self>) {
        let chosen = choose_directory(cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(path) = chosen.await else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                let path = path.to_string_lossy().into_owned();
                this.path
                    .update(cx, |input, cx| input.set_value(path, window, cx));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn unsafe_message(&self, unsafe_path: &str, tokens: &Tokens, cx: &Context<'_, Self>) -> Div {
        let entered = self.entered_path(cx).replace('\\', "/");
        let trust = LinkButton::new(
            "add-existing-repository-trust",
            "add an exception for this directory",
        )
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.trust_directory(window, cx);
        }));
        div()
            .child(
                paragraph(tokens)
                    .children(words("The Git repository"))
                    .when(entered != unsafe_path, |paragraph| {
                        paragraph
                            .child("at")
                            .child(reference(unsafe_path.to_owned(), tokens))
                    })
                    .children(words(
                        "appears to be owned by another user on your machine. Adding untrusted repositories may automatically execute files in the repository.",
                    )),
            )
            .child(
                paragraph(tokens)
                    .children(words("If you trust the owner of the directory you can"))
                    .child(trust)
                    .children(words("in order to continue.")),
            )
    }

    fn not_a_repository_message(tokens: &Tokens, cx: &Context<'_, Self>) -> Div {
        let create = LinkButton::new("add-existing-repository-create", "create a repository")
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.create_instead(window, cx);
            }));
        div()
            .child("This directory does not appear to be a Git repository.")
            .child(
                paragraph(tokens)
                    .children(words("Would you like to"))
                    .child(create)
                    .children(words("here instead?")),
            )
    }

    fn problem_description(&self, tokens: &Tokens, cx: &Context<'_, Self>) -> Option<Div> {
        if self.path.read(cx).value().is_empty() {
            return None;
        }
        let message = match self.problem.as_ref()? {
            PathProblem::Bare => div().child(BARE_MESSAGE),
            PathProblem::Unsafe { path } => self.unsafe_message(path, tokens, cx),
            PathProblem::NotARepository => Self::not_a_repository_message(tokens, cx),
        };
        Some(input_description(DescriptionKind::Error, tokens, message))
    }
}

impl PopupDialog for AddExistingRepositoryDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.focus_path(window, cx);
    }
}

impl Render for AddExistingRepositoryDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let choose = Button::new("add-existing-repository-choose", "Choose…")
            .on_click(cx.listener(|_, _: &ClickEvent, window, cx| Self::choose(window, cx)));
        let footer = OkCancelButtonGroup::new()
            .ok_text("Add repository")
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx)))
            .on_cancel(self.shell.cancellation());

        self.shell
            .dialog("add-existing-repository", "Add local repository")
            .width(metrics::ADD_EXISTING_REPOSITORY_WIDTH)
            .on_submit(action(cx, Self::submit))
            .child(
                row(tokens)
                    .child(
                        TextBox::new("add-existing-repository-path", &self.path)
                            .label("Local path"),
                    )
                    .child(choose),
            )
            .children(self.problem_description(tokens, cx))
            .footer(footer)
    }
}
