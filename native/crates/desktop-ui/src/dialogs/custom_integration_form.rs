use std::path::PathBuf;

use desktop_kit::{Button, TextBox, Theme};
use desktop_state::{
    ArgumentsProblem, INVALID_PATH_MESSAGE, arguments_problem, is_valid_custom_integration_path,
};
use gpui_kit::{
    App, AppContext, ClickEvent, Context, Entity, EventEmitter, IntoElement, ParentElement,
    PathPromptOptions, Render, SharedString, Styled, Subscription, Task, Window,
    base::input::{InputEvent, InputState},
    div,
};

use super::parts::{DescriptionKind, input_description};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CustomIntegrationEvent {
    PathChanged(PathBuf),
    ArgumentsChanged(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PathValidity {
    Unchecked,
    Valid,
    Invalid,
}

pub(crate) struct CustomIntegrationForm {
    id: &'static str,
    path: Entity<InputState>,
    arguments: Entity<InputState>,
    path_validity: PathValidity,
    arguments_problem: Option<ArgumentsProblem>,
    validation: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<CustomIntegrationEvent> for CustomIntegrationForm {}

fn choose_file(cx: &App) -> impl Future<Output = Option<PathBuf>> + use<> {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    async move { chosen.await.ok()?.ok()??.into_iter().next() }
}

impl CustomIntegrationForm {
    pub(crate) fn new(
        id: &'static str,
        path: &str,
        arguments: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let path = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Path to executable")
                .default_value(path.to_owned())
        });
        let arguments = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Command line arguments")
                .default_value(arguments.to_owned())
        });
        let path_changes = cx.subscribe_in(&path, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.validate_path(cx);
            }
        });
        let argument_changes =
            cx.subscribe_in(&arguments, window, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.validate_arguments(cx);
                }
            });
        Self {
            id,
            path,
            arguments,
            path_validity: PathValidity::Unchecked,
            arguments_problem: None,
            validation: None,
            _subscriptions: [path_changes, argument_changes],
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.path.update(cx, |path, cx| path.focus(window, cx));
    }

    fn validate_path(&mut self, cx: &mut Context<'_, Self>) {
        let path = PathBuf::from(self.path.read(cx).value().to_string());
        self.path_validity = PathValidity::Unchecked;
        let check = cx.background_spawn({
            let path = path.clone();
            async move { is_valid_custom_integration_path(&path) }
        });
        self.validation = Some(cx.spawn(async move |this, cx| {
            let is_valid = check.await;
            this.update(cx, |this, cx| {
                if is_valid {
                    this.path_validity = PathValidity::Valid;
                    cx.emit(CustomIntegrationEvent::PathChanged(path));
                } else {
                    this.path_validity = PathValidity::Invalid;
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn validate_arguments(&mut self, cx: &mut Context<'_, Self>) {
        let arguments = self.arguments.read(cx).value().to_string();
        self.arguments_problem = arguments_problem(&arguments);
        if self.arguments_problem.is_none() {
            cx.emit(CustomIntegrationEvent::ArgumentsChanged(arguments));
        }
        cx.notify();
    }

    fn choose(window: &mut Window, cx: &mut Context<'_, Self>) {
        let chosen = choose_file(cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(path) = chosen.await else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                let path = path.to_string_lossy().into_owned();
                this.path
                    .update(cx, |input, cx| input.set_value(path, window, cx));
                this.validate_path(cx);
            })
            .ok();
        })
        .detach();
    }

    fn path_error(&self) -> Option<SharedString> {
        match self.path_validity {
            PathValidity::Invalid => Some(INVALID_PATH_MESSAGE.into()),
            PathValidity::Unchecked | PathValidity::Valid => None,
        }
    }
}

impl Render for CustomIntegrationForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let choose = Button::new(SharedString::from(format!("{}-choose", self.id)), "Choose…")
            .on_click(cx.listener(|_, _: &ClickEvent, window, cx| Self::choose(window, cx)));
        let path_error = self
            .path_error()
            .map(|message| input_description(DescriptionKind::Error, tokens, message));
        let arguments_error = self
            .arguments_problem
            .map(|problem| input_description(DescriptionKind::Error, tokens, problem.message()));
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(tokens.spacing_half)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_end()
                    .gap(tokens.spacing)
                    .child(
                        TextBox::new(SharedString::from(format!("{}-path", self.id)), &self.path)
                            .label("Path"),
                    )
                    .child(choose),
            )
            .children(path_error)
            .child(
                TextBox::new(
                    SharedString::from(format!("{}-arguments", self.id)),
                    &self.arguments,
                )
                .label("Arguments"),
            )
            .children(arguments_error)
    }
}
