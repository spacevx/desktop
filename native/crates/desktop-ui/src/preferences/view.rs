use desktop_kit::{
    CheckboxValue, OkCancelButtonGroup, TabBar, TabBarKind, Theme,
    icons::{IconSymbol, octicons},
    tokens::preferences as metrics,
};
use desktop_state::PreferencesTab;
use gpui_kit::{
    App, ClickEvent, Context, Div, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use super::dialog::PreferencesDialog;
use crate::dialogs::{
    action,
    parts::{dialog_error, enabled_when},
};

const fn tab_icon(tab: PreferencesTab) -> IconSymbol {
    match tab {
        PreferencesTab::Accounts => octicons::HOME,
        PreferencesTab::Integrations => octicons::PERSON,
        PreferencesTab::Git => octicons::GIT_COMMIT,
        PreferencesTab::Appearance => octicons::PAINTBRUSH,
        PreferencesTab::Notifications => octicons::BELL,
        PreferencesTab::Prompts => octicons::QUESTION,
        PreferencesTab::Advanced => octicons::GEAR,
        PreferencesTab::Accessibility => octicons::ACCESSIBILITY,
    }
}

impl PreferencesDialog {
    pub(super) fn callback(
        cx: &Context<'_, Self>,
        handler: impl Fn(&mut Self, &mut Context<'_, Self>) + 'static,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
        let entity = cx.weak_entity();
        move |_window, cx| {
            entity.update(cx, |this, cx| handler(this, cx)).ok();
        }
    }

    pub(super) fn toggle(
        cx: &Context<'_, Self>,
        handler: impl Fn(&mut Self, bool) + 'static,
    ) -> impl Fn(CheckboxValue, &mut Window, &mut App) + 'static {
        let entity = cx.weak_entity();
        move |value, _window, cx| {
            entity
                .update(cx, |this, cx| {
                    handler(this, value == CheckboxValue::On);
                    cx.notify();
                })
                .ok();
        }
    }

    pub(super) fn tab_handler(
        handler: fn(&mut Self, usize, &mut Context<'_, Self>),
        cx: &Context<'_, Self>,
    ) -> impl Fn(usize, &mut Window, &mut App) + 'static {
        let entity = cx.weak_entity();
        move |index, _window, cx| {
            entity.update(cx, |this, cx| handler(this, index, cx)).ok();
        }
    }

    fn tabs(&self, cx: &Context<'_, Self>) -> TabBar {
        PreferencesTab::ALL
            .iter()
            .fold(
                TabBar::new("preferences-tabs").kind(TabBarKind::Vertical),
                |bar, tab| bar.tab_with_icon(tab_icon(*tab), tab.label()),
            )
            .selected_index(self.tab.index())
            .on_tab_clicked(Self::tab_handler(Self::select_tab, cx))
    }

    fn active_tab(&self, cx: &Context<'_, Self>) -> Div {
        match self.tab {
            PreferencesTab::Accounts => div().child(self.accounts.clone()),
            PreferencesTab::Integrations => self.render_integrations(cx),
            PreferencesTab::Git => self.render_git(cx),
            PreferencesTab::Appearance => self.render_appearance(cx),
            PreferencesTab::Notifications => self.render_notifications(cx),
            PreferencesTab::Prompts => self.render_prompts(cx),
            PreferencesTab::Advanced => self.render_advanced(cx),
            PreferencesTab::Accessibility => self.render_accessibility(cx),
        }
    }
}

impl Render for PreferencesDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let problem = self.git.name_problem(cx);
        let footer = OkCancelButtonGroup::new()
            .ok_text("Save")
            .ok_availability(enabled_when(problem.is_none()))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.save(window, cx)))
            .on_cancel(cx.listener(|this, _: &ClickEvent, _, cx| this.cancel(cx)));
        let maximum_height = window.viewport_size().height - metrics::VIEWPORT_MARGIN;
        let content = div()
            .id("preferences-tab-content")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .max_h(maximum_height)
            .overflow_y_scroll()
            .border_l(tokens.base_border.width)
            .border_color(tokens.base_border.color)
            .child(self.active_tab(cx));
        let tab_bar = div()
            .id("preferences-tab-bar")
            .flex_none()
            .max_h(maximum_height)
            .overflow_y_scroll()
            .child(self.tabs(cx));
        self.shell
            .dialog("preferences", "Options")
            .width(metrics::DIALOG_WIDTH)
            .on_submit(action(cx, Self::save))
            .on_dismissed(action(cx, |this, _, cx| this.cancel(cx)))
            .when_some(problem, |dialog, problem| {
                dialog.banner(dialog_error(problem, tokens))
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .m(-tokens.spacing_double)
                    .child(tab_bar)
                    .child(content),
            )
            .footer(footer)
    }
}
