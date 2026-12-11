use std::path::{Path, PathBuf};

use desktop_git::{RepositoryIdentifier, parse_repository_identifier};
use desktop_kit::{
    Button, OkCancelButtonGroup, TextBox, Theme,
    tokens::{Tokens, dialogs as metrics},
};
use desktop_models::CloneOptions;
use desktop_state::{
    AppState, CloneDestinationProblem, Popup, Services, clone_destination_problem,
    clone_path_for_url, clone_path_in_directory, clone_url, default_directory,
};
use gpui_kit::{
    AppContext, ClickEvent, Context, Div, Entity, IntoElement, ParentElement, Render, Styled,
    Subscription, Task, Window,
    base::input::{InputEvent, InputState},
    div,
    prelude::FluentBuilder,
};

use super::{
    DialogShell, PopupDialog, action,
    parts::{choose_directory, dialog_error, enabled_when, reference, row},
};

const URL_LABEL: &str = "Repository URL or GitHub username and repository";
const URL_EXAMPLE: &str = "hubot/cool-repo";

pub(crate) struct CloneRepositoryDialog {
    shell: DialogShell,
    url: Entity<InputState>,
    path: Entity<InputState>,
    initial_path: PathBuf,
    last_identifier: Option<RepositoryIdentifier>,
    problem: Option<CloneDestinationProblem>,
    validation: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

fn initial_directory(cx: &Context<'_, CloneRepositoryDialog>) -> PathBuf {
    default_directory(&Services::get(cx).storage).unwrap_or_else(|error| {
        log::error!("cannot read the default clone directory: {error}");
        PathBuf::new()
    })
}

impl CloneRepositoryDialog {
    pub(crate) fn new(
        popup: Popup,
        url: Option<&str>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let initial_url = url.unwrap_or_default().to_owned();
        let has_initial_url = !initial_url.is_empty();
        let initial_path = initial_directory(cx);
        let shown_path = initial_path.to_string_lossy().into_owned();
        let url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("URL or username/repository")
                .default_value(initial_url)
        });
        let path = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("repository path")
                .default_value(shown_path)
        });
        let subscriptions = [
            cx.subscribe_in(&url, window, Self::url_event),
            cx.subscribe_in(&path, window, Self::path_event),
        ];
        let mut this = Self {
            shell: DialogShell::new(popup, cx),
            url,
            path,
            initial_path,
            last_identifier: None,
            problem: None,
            validation: None,
            _subscriptions: subscriptions,
        };
        if has_initial_url {
            this.url_changed(window, cx);
        }
        this
    }

    fn url_event(
        &mut self,
        _input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            InputEvent::Change => self.url_changed(window, cx),
            InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn path_event(
        &mut self,
        _input: &Entity<InputState>,
        event: &InputEvent,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            InputEvent::Change => self.validate_path(cx),
            InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn entered_path(&self, cx: &Context<'_, Self>) -> PathBuf {
        PathBuf::from(self.path.read(cx).value().as_ref())
    }

    fn url_changed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let parsed = parse_repository_identifier(&self.url.read(cx).value());
        let path = clone_path_for_url(
            &self.entered_path(cx),
            self.last_identifier.as_ref(),
            parsed.as_ref(),
        );
        self.last_identifier = parsed;
        self.set_path(&path, window, cx);
    }

    fn set_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<'_, Self>) {
        let shown = path.to_string_lossy().into_owned();
        self.path
            .update(cx, |input, cx| input.set_value(shown, window, cx));
        self.validate_path(cx);
    }

    fn validate_path(&mut self, cx: &mut Context<'_, Self>) {
        cx.notify();
        let path = self.entered_path(cx);
        if path == self.initial_path && self.url.read(cx).value().is_empty() {
            self.problem = None;
            self.validation = None;
            return;
        }
        let check = cx.background_spawn(async move { clone_destination_problem(&path) });
        self.validation = Some(cx.spawn(async move |this, cx| {
            let problem = check.await;
            this.update(cx, |this, cx| {
                this.problem = problem;
                cx.notify();
            })
            .ok();
        }));
    }

    fn can_clone(&self, cx: &Context<'_, Self>) -> bool {
        !self.url.read(cx).value().is_empty()
            && !self.path.read(cx).value().is_empty()
            && self.problem.is_none()
    }

    fn submit(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_clone(cx) {
            return;
        }
        let path = self.entered_path(cx);
        let destination = path.clone();
        let check = cx.background_spawn(async move { clone_destination_problem(&destination) });
        self.validation = Some(cx.spawn(async move |this, cx| {
            let problem = check.await;
            this.update(cx, |this, cx| this.finish_submitting(path, problem, cx))
                .ok();
        }));
    }

    fn finish_submitting(
        &mut self,
        path: PathBuf,
        problem: Option<CloneDestinationProblem>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.entered_path(cx) != path {
            return;
        }
        self.problem = problem;
        cx.notify();
        if problem.is_some() {
            return;
        }
        let url = clone_url(&self.url.read(cx).value());
        self.shell.dismiss(cx);
        AppState::global(cx).update(cx, |state, cx| {
            if let Some(parent) = path.parent() {
                state.remember_default_directory(parent.to_path_buf(), cx);
            }
            state.clone_repository(url, path, CloneOptions::default(), cx);
        });
    }

    fn choose(window: &mut Window, cx: &mut Context<'_, Self>) {
        let chosen = choose_directory(cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(directory) = chosen.await else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                let path = clone_path_in_directory(&directory, this.last_identifier.as_ref());
                this.problem = None;
                this.set_path(&path, window, cx);
            })
            .ok();
        })
        .detach();
    }

    fn url_field(&self, tokens: &Tokens) -> Div {
        let example = div()
            .flex()
            .flex_row()
            .items_center()
            .child("(")
            .child(reference(URL_EXAMPLE, tokens))
            .child(")");
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .mb(tokens.spacing_third)
                    .child(URL_LABEL)
                    .child(example),
            )
            .child(row(tokens).child(
                TextBox::new("clone-repository-url", &self.url).accessibility_label(URL_LABEL),
            ))
    }
}

impl PopupDialog for CloneRepositoryDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.url.update(cx, |url, cx| url.focus(window, cx));
    }
}

impl Render for CloneRepositoryDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let choose = Button::new("clone-repository-choose", "Choose…")
            .on_click(cx.listener(|_, _: &ClickEvent, window, cx| Self::choose(window, cx)));
        let footer = OkCancelButtonGroup::new()
            .ok_text("Clone")
            .ok_availability(enabled_when(self.can_clone(cx)))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx)))
            .on_cancel(self.shell.cancellation());
        let path_row = row(tokens)
            .child(TextBox::new("clone-repository-path", &self.path).label("Local path"))
            .child(choose);

        self.shell
            .dialog("clone-repository", "Clone a repository")
            .width(metrics::CLONE_REPOSITORY_WIDTH)
            .on_submit(action(cx, Self::submit))
            .when_some(self.problem, |dialog, problem| {
                dialog.banner(dialog_error(problem.message(), tokens))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(self.url_field(tokens))
                    .child(path_row),
            )
            .footer(footer)
    }
}
