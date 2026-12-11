use desktop_kit::{
    Availability, Button, ButtonSize, Checkbox, LinkButton, RadioButton, RadioGroup,
    RadioSelection, TabBar, TextBox, Theme,
    style::KitStyled,
    tokens::{Tokens, preferences as metrics},
};
use desktop_state::{GitTab, RefNameNotice, ref_name_notice};
use gpui_kit::{
    ClickEvent, Context, Div, FontWeight, ParentElement, SharedString, Styled, div,
    prelude::FluentBuilder, relative,
};

use super::{
    dialog::PreferencesDialog,
    git::IdentityEditor,
    layout::{checkbox_value, description, heading, text},
};
use crate::dialogs::parts::{
    DescriptionKind, dialog_error_content, input_description, paragraph, reference, words,
};

const GIT_MODE_DESCRIPTION: &str = "Commits use your Git name and email, including any repository-specific settings. Changes here update your global Git config, which other apps also use.";
const DESKTOP_MODE_DESCRIPTION: &str = "Commits use the identity configured for the repository's assigned account. Unassigned repositories keep using Git configuration.";
const HOOKS_DESCRIPTION: &str = "When enabled, GitHub Desktop will attempt to load environment variables from your shell when executing Git hooks. This is useful if your Git hooks depend on environment variables set in your shell configuration files, a common practice for version managers such as nvm, rbenv, asdf, etc.";
const CACHE_DESCRIPTION: &str = "Cache hook environment variables to improve performance. Disable if your hooks rely on frequently changing environment variables.";

fn identity_part(value: &str, missing: &'static str, tokens: &Tokens) -> Div {
    let part = div().min_w_0().truncate();
    if value.trim().is_empty() {
        part.italic()
            .text_color(tokens.text_secondary_color)
            .child(missing)
    } else {
        part.child(SharedString::from(value.to_owned()))
    }
}

impl PreferencesDialog {
    fn edit_config_link(cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let link = LinkButton::new("edit-global-git-config", "edit your global Git config file")
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| Self::edit_global_config(cx)));
        paragraph(tokens)
            .mt(tokens.spacing)
            .text_size(tokens.font_size_sm)
            .text_color(tokens.text_secondary_color)
            .children(words("These preferences will"))
            .child(link)
            .child(".")
    }

    fn identity_summary(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let primary = if self.git.is_loading() {
            div().child("Loading Git configuration...")
        } else {
            let values = self.git.values(cx);
            div()
                .flex()
                .flex_row()
                .gap(tokens.spacing_half)
                .min_w_0()
                .child(
                    identity_part(&values.name, "No name", tokens)
                        .flex_none()
                        .max_w(relative(0.5))
                        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold))),
                )
                .child(
                    identity_part(&values.email, "No email", tokens)
                        .text_color(tokens.text_secondary_color),
                )
        };
        let is_expanded = self.git.identity == IdentityEditor::Expanded;
        let (label, accessibility) = if is_expanded {
            ("Done", "Done editing global Git identity")
        } else {
            ("Edit", "Edit global Git identity")
        };
        let toggle = Button::new("toggle-git-identity", label)
            .size(ButtonSize::Small)
            .minimum_width(metrics::IDENTITY_BUTTON_MINIMUM_WIDTH)
            .accessibility_label(accessibility)
            .availability(if self.git.is_loading() {
                Availability::Disabled
            } else {
                Availability::Enabled
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_identity(cx)));
        let account = div()
            .mt(tokens.spacing_third)
            .text_size(tokens.font_size_sm)
            .text_color(tokens.text_secondary_color)
            .child("Global Git configuration");
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(tokens.spacing)
            .child(div().flex_1().min_w_0().child(primary).child(account))
            .child(toggle)
    }

    fn identity_editor(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        div()
            .flex()
            .flex_col()
            .gap(tokens.spacing)
            .mt(tokens.spacing)
            .child(TextBox::new("git-config-name", &self.git.name).label("Name"))
            .child(TextBox::new("git-config-email", &self.git.email).label("Email"))
            .child(Self::edit_config_link(cx))
    }

    fn author(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let modes = RadioGroup::new("commit-identity-mode")
            .button(
                RadioButton::new("identity-mode-git", "Use Git configuration")
                    .description(GIT_MODE_DESCRIPTION)
                    .selection(RadioSelection::Selected),
            )
            .button(
                RadioButton::new(
                    "identity-mode-desktop",
                    "Use a separate identity for each account",
                )
                .description(DESKTOP_MODE_DESCRIPTION)
                .availability(Availability::Disabled),
            );
        let is_expanded = self.git.identity == IdentityEditor::Expanded;
        let identity = div()
            .p(tokens.spacing)
            .bordered(tokens.base_border)
            .rounded(tokens.border_radius)
            .when(is_expanded, |identity| {
                identity
                    .bg(tokens.box_alt_background_color)
                    .child(self.identity_summary(cx))
                    .child(self.identity_editor(cx))
            })
            .when(!is_expanded, |identity| {
                identity.child(self.identity_summary(cx))
            });
        div()
            .child(heading("Commit name and email", tokens))
            .child(div().mb(tokens.spacing).child(modes))
            .child(identity)
    }

    fn default_branch(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let notice = match ref_name_notice(&self.git.default_branch.read(cx).value()) {
            RefNameNotice::Valid => None,
            RefNameNotice::Sanitized(sanitized) => Some(input_description(
                DescriptionKind::Warning,
                tokens,
                paragraph(tokens)
                    .children(words("Will be saved as"))
                    .child(reference(sanitized, tokens))
                    .child("."),
            )),
            RefNameNotice::Invalid(proposed) => Some(input_description(
                DescriptionKind::Error,
                tokens,
                paragraph(tokens)
                    .child(reference(proposed, tokens))
                    .children(words("is not a valid name.")),
            )),
        };
        let explanation = paragraph(tokens)
            .mt(tokens.spacing)
            .text_size(tokens.font_size_sm)
            .text_color(tokens.text_secondary_color)
            .children(words("GitHub's default branch name is"))
            .child(reference("main", tokens))
            .children(words(". You may want to change it due to different workflows, or because your integrations still require the historical default branch name of"))
            .child(reference("master", tokens))
            .child(".");
        div()
            .child(heading("Default branch name for new repositories", tokens))
            .child(
                TextBox::new("default-branch-name", &self.git.default_branch)
                    .accessibility_label("Default branch name for new repositories"),
            )
            .children(notice.map(|notice| notice.mt(tokens.spacing)))
            .child(explanation)
            .child(Self::edit_config_link(cx))
    }

    fn hooks(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let hooks = self.draft.hooks;
        let enable = Checkbox::new(
            "git-hooks-env",
            "Load Git hook environment variables from shell",
        )
        .value(checkbox_value(hooks.is_enabled))
        .on_change(Self::toggle(cx, |this, is_on| {
            this.draft.hooks.is_enabled = is_on;
        }));
        let cache = Checkbox::new("git-hooks-cache", "Cache Git hook environment variables")
            .value(checkbox_value(hooks.is_cached))
            .on_change(Self::toggle(cx, |this, is_on| {
                this.draft.hooks.is_cached = is_on;
            }));
        div()
            .flex()
            .flex_col()
            .items_start()
            .child(enable)
            .child(
                description(tokens)
                    .my(tokens.spacing)
                    .child(text(HOOKS_DESCRIPTION)),
            )
            .when(hooks.is_enabled, |section| {
                section
                    .child(
                        div()
                            .w_full()
                            .mb(tokens.spacing)
                            .child(self.controls.formats.hook_shell.clone()),
                    )
                    .child(cache)
                    .child(
                        description(tokens)
                            .mt(tokens.spacing)
                            .child(text(CACHE_DESCRIPTION)),
                    )
            })
    }

    fn lock_file_error(&self, cx: &Context<'_, Self>) -> Option<Div> {
        let tokens = Theme::tokens(cx);
        let path = self.git.lock_file.as_ref()?.to_string_lossy().into_owned();
        let delete = LinkButton::new("delete-config-lock-file", "delete the lock file")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.delete_lock_file(cx)));
        let content = div()
            .flex()
            .flex_col()
            .gap(tokens.spacing)
            .child(
                paragraph(tokens)
                    .children(words("Failed to update Git configuration file. A lock file already exists at"))
                    .child(reference(path, tokens).max_w_full())
                    .child("."),
            )
            .child(
                paragraph(tokens)
                    .children(words("This can happen if another tool is currently modifying the Git configuration or if a Git process has terminated earlier without cleaning up the lock file. Do you want to"))
                    .child(delete)
                    .children(words("and try again?")),
            );
        Some(dialog_error_content(content, tokens))
    }

    pub(super) fn render_git(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let tabs = GitTab::ALL
            .iter()
            .fold(TabBar::new("git-preferences-tabs"), |bar, tab| {
                bar.tab(tab.label())
            })
            .selected_index(
                GitTab::ALL
                    .iter()
                    .position(|tab| *tab == self.git_tab)
                    .unwrap_or_default(),
            )
            .on_tab_clicked(Self::tab_handler(Self::select_git_tab, cx));
        let content = match self.git_tab {
            GitTab::Author => self.author(cx),
            GitTab::DefaultBranch => self.default_branch(cx),
            GitTab::Hooks => self.hooks(cx),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h(metrics::TAB_HEIGHT)
            .children(self.lock_file_error(cx))
            .child(tabs)
            .child(div().p(tokens.spacing_double).child(content))
    }
}
