use std::path::Path;

use desktop_kit::{Checkbox, LinkButton, Theme};
use gpui_kit::{AppContext, Context, Div, ParentElement, Styled, div, prelude::FluentBuilder};

use super::{
    dialog::{OpenSsh, PreferencesDialog},
    layout::{checkbox_value, description, heading, section, tab_content, text},
};
use crate::dialogs::parts::{paragraph, words};

const WINDOWS_OPEN_SSH_PATH: &str = r"C:\Windows\System32\OpenSSH\ssh.exe";
const CREDENTIAL_MANAGER_URL: &str = "https://gh.io/gcm";
const NOTIFICATION_SETTINGS_URL: &str = "ms-settings:notifications";
const INDICATORS_DESCRIPTION: &str = "These icons indicate which repositories have local or remote changes, and require the periodic fetching of repositories that are not currently selected.";
const INDICATORS_PERFORMANCE: &str = "Turning this off will not stop the periodic fetching of your currently selected repository, but may improve overall app performance for users with many repositories.";
const UNDERLINE_DESCRIPTION: &str = "When enabled, GitHub Desktop will underline links in commit messages, comments, and other text fields. This can help make links easier to distinguish.";
const CHECK_MARKS_DESCRIPTION: &str = "When enabled, check marks will be displayed along side the line numbers and groups of line numbers in the diff when committing. When disabled, the line number controls will be less prominent.";

impl PreferencesDialog {
    pub(super) fn detect_open_ssh(cx: &mut Context<'_, Self>) {
        let is_supported = !cfg!(target_arch = "aarch64");
        let check = cx.background_spawn(async move {
            is_supported && Path::new(WINDOWS_OPEN_SSH_PATH).is_file()
        });
        cx.spawn(async move |this, cx| {
            let is_available = check.await;
            this.update(cx, |this, cx| {
                this.open_ssh = if is_available {
                    OpenSsh::Available
                } else {
                    OpenSsh::Unavailable
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn network(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let advanced = self.draft.advanced;
        let open_ssh = (self.open_ssh == OpenSsh::Available).then(|| {
            Checkbox::new("use-windows-open-ssh", "Use system OpenSSH (recommended)")
                .value(checkbox_value(advanced.uses_windows_open_ssh))
                .on_change(Self::toggle(cx, |this, is_on| {
                    this.draft.advanced.uses_windows_open_ssh = is_on;
                }))
        });
        let credential_manager =
            Checkbox::new("use-credential-manager", "Use Git Credential Manager")
                .value(checkbox_value(advanced.uses_credential_manager))
                .on_change(Self::toggle(cx, |this, is_on| {
                    this.draft.advanced.uses_credential_manager = is_on;
                }));
        let explanation = paragraph(tokens)
            .child("Use")
            .child(LinkButton::new("git-credential-manager", "Git Credential Manager").uri(CREDENTIAL_MANAGER_URL))
            .children(words("for private repositories outside of GitHub.com. This feature is experimental and subject to change."));
        div()
            .flex()
            .flex_col()
            .child(heading("Network and credentials", tokens))
            .children(open_ssh.map(|checkbox| section(tokens).child(checkbox)))
            .child(
                section(tokens)
                    .child(credential_manager)
                    .child(description(tokens).mt(tokens.spacing).child(explanation)),
            )
    }

    pub(super) fn render_advanced(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let indicators = Checkbox::new(
            "repository-indicators",
            "Show status icons in the repository list",
        )
        .value(checkbox_value(
            self.draft.advanced.has_repository_indicators,
        ))
        .on_change(Self::toggle(cx, |this, is_on| {
            this.draft.advanced.has_repository_indicators = is_on;
        }));
        tab_content(tokens)
            .child(
                section(tokens)
                    .child(heading("Background updates", tokens).mb_0())
                    .child(indicators)
                    .child(
                        description(tokens)
                            .mt(tokens.spacing)
                            .child(text(INDICATORS_DESCRIPTION))
                            .child(text(INDICATORS_PERFORMANCE)),
                    ),
            )
            .child(self.network(cx))
    }

    pub(super) fn render_notifications(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let is_enabled = self.draft.accessibility.has_notifications;
        let enable = Checkbox::new("enable-notifications", "Enable notifications")
            .value(checkbox_value(is_enabled))
            .on_change(Self::toggle(cx, |this, is_on| {
                this.draft.accessibility.has_notifications = is_on;
            }));
        let settings = LinkButton::new("notification-settings", "Notifications Settings")
            .uri(NOTIFICATION_SETTINGS_URL);
        let explanation = paragraph(tokens)
            .children(words("Allows the display of notifications when high-signal events take place in the current repository."))
            .when(is_enabled, |paragraph| {
                paragraph
                    .children(words("Make sure notifications are properly configured for GitHub Desktop in the"))
                    .child(settings)
                    .child(".")
            });
        tab_content(tokens).child(
            section(tokens)
                .child(heading("Notifications", tokens).mb_0())
                .child(enable)
                .child(description(tokens).mt(tokens.spacing).child(explanation)),
        )
    }

    pub(super) fn render_accessibility(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let accessibility = self.draft.accessibility;
        let underline = Checkbox::new("underline-links", "Underline links")
            .value(checkbox_value(accessibility.has_underlined_links))
            .on_change(Self::toggle(cx, |this, is_on| {
                this.draft.accessibility.has_underlined_links = is_on;
            }));
        let example = div()
            .text_color(tokens.link_button_color)
            .when(accessibility.has_underlined_links, Styled::underline)
            .child("This is an example link");
        let check_marks = Checkbox::new("diff-check-marks", "Show check marks in the diff")
            .value(checkbox_value(accessibility.has_diff_check_marks))
            .on_change(Self::toggle(cx, |this, is_on| {
                this.draft.accessibility.has_diff_check_marks = is_on;
            }));
        tab_content(tokens).child(
            section(tokens)
                .child(heading("Accessibility", tokens).mb_0())
                .child(underline)
                .child(
                    description(tokens).my(tokens.spacing).child(
                        paragraph(tokens)
                            .children(words(UNDERLINE_DESCRIPTION))
                            .child(example),
                    ),
                )
                .child(check_marks)
                .child(
                    description(tokens)
                        .mt(tokens.spacing)
                        .child(text(CHECK_MARKS_DESCRIPTION)),
                ),
        )
    }
}
