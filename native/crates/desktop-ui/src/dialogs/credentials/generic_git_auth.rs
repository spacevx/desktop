use desktop_kit::{
    LinkButton, OkCancelButtonGroup, PasswordTextBox, TextBox, Theme,
    tokens::{Tokens, credentials as metrics},
};
use desktop_state::{GenericAuthenticationRequest, Popup};
use gpui_kit::{
    AppContext, ClickEvent, Context, Div, Entity, IntoElement, ParentElement, Render, Styled,
    Window, base::input::InputState, div,
};

use crate::dialogs::{
    DialogShell, PopupDialog, action,
    parts::{enabled_when, paragraph, reference, words},
};

const TITLE: &str = "Authentication failed";
const INTEGRATION_DOCS_URL: &str =
    "https://github.com/desktop/desktop/tree/development/docs/integrations";
const TOKEN_HINT: &str = "Depending on your repository's hosting service, you might need to use a Personal Access Token (PAT) as your password. Learn more about creating a PAT in our";

pub(crate) struct GenericGitAuthDialog {
    shell: DialogShell,
    request: GenericAuthenticationRequest,
    username: Entity<InputState>,
    password: Entity<InputState>,
}

fn explanation(request: &GenericAuthenticationRequest, tokens: &Tokens) -> Div {
    let target = paragraph(tokens)
        .children(words("We were unable to authenticate with"))
        .child(
            div()
                .flex()
                .flex_row()
                .min_w_0()
                .child(reference(request.remote_url.clone(), tokens))
                .child("."),
        )
        .children(words("Please enter"));
    let target = match &request.username {
        Some(username) => target
            .children(words("the password for the user"))
            .child(reference(username.clone(), tokens)),
        None => target.children(words("your username and password")),
    };
    target.children(words("to try again."))
}

fn token_hint(tokens: &Tokens) -> Div {
    let link = LinkButton::new("generic-git-auth-integration-docs", "integration docs")
        .uri(INTEGRATION_DOCS_URL);
    paragraph(tokens)
        .children(words(TOKEN_HINT))
        .child(div().flex().flex_row().child(link).child("."))
}

impl GenericGitAuthDialog {
    pub(crate) fn new(
        popup: Popup,
        request: GenericAuthenticationRequest,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let username = cx.new(|cx| InputState::new(window, cx));
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        cx.observe(&username, |_, _, cx| cx.notify()).detach();
        cx.observe(&password, |_, _, cx| cx.notify()).detach();
        Self {
            shell: DialogShell::new(popup, cx),
            request,
            username,
            password,
        }
    }

    fn login(&self, cx: &Context<'_, Self>) -> String {
        self.request
            .username
            .clone()
            .unwrap_or_else(|| self.username.read(cx).value().to_string())
    }

    fn can_save(&self, cx: &Context<'_, Self>) -> bool {
        !self.login(cx).is_empty() && !self.password.read(cx).value().is_empty()
    }

    fn save(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_save(cx) {
            return;
        }
        let password = self.password.read(cx).value().to_string();
        self.request.submit(self.login(cx), password);
        self.shell.dismiss(cx);
    }

    fn cancel(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        self.request.cancel();
        self.shell.dismiss(cx);
    }
}

impl PopupDialog for GenericGitAuthDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let input = if self.request.username.is_some() {
            &self.password
        } else {
            &self.username
        };
        input.update(cx, |input, cx| input.focus(window, cx));
    }
}

impl Render for GenericGitAuthDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let footer = OkCancelButtonGroup::new()
            .ok_availability(enabled_when(self.can_save(cx)))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.save(window, cx)))
            .on_cancel(cx.listener(|this, _: &ClickEvent, window, cx| this.cancel(window, cx)));
        let username =
            self.request.username.is_none().then(|| {
                TextBox::new("generic-git-auth-username", &self.username).label("Username")
            });
        self.shell
            .dialog("generic-git-auth", TITLE)
            .width(metrics::GENERIC_GIT_AUTH_DIALOG_WIDTH)
            .on_submit(action(cx, Self::save))
            .on_dismissed(action(cx, Self::cancel))
            .child(explanation(&self.request, tokens))
            .children(username)
            .child(
                PasswordTextBox::new("generic-git-auth-password", &self.password).label("Password"),
            )
            .child(token_hint(tokens))
            .footer(footer)
    }
}
