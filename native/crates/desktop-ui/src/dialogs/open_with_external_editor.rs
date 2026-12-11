use std::path::PathBuf;

use desktop_kit::{OkCancelButtonGroup, Select, SelectEvent};
use desktop_state::{Integrations, OpenWithSelection, Popup, TARGET_PATH_ARGUMENT};
use gpui_kit::{
    AppContext, ClickEvent, Context, Entity, IntoElement, ParentElement, Render, SharedString,
    Subscription, Window, prelude::FluentBuilder,
};

use super::{
    DialogShell, PopupDialog, action,
    custom_integration_form::{CustomIntegrationEvent, CustomIntegrationForm},
    parts::enabled_when,
};

const FORM_ID: &str = "custom-editor-open-with";

pub(crate) struct OpenWithExternalEditorDialog {
    shell: DialogShell,
    path: PathBuf,
    selection: OpenWithSelection,
    select: Entity<Select>,
    form: Entity<CustomIntegrationForm>,
    custom_path: Option<PathBuf>,
    custom_arguments: String,
    subscriptions: Vec<Subscription>,
}

fn editor_select(
    selection: &OpenWithSelection,
    window: &mut Window,
    cx: &mut Context<'_, OpenWithExternalEditorDialog>,
) -> (Entity<Select>, Subscription) {
    let options = selection
        .options()
        .into_iter()
        .map(SharedString::from)
        .collect();
    let selected = selection.selected_index();
    let select = cx.new(|cx| {
        let mut select = Select::new(options, selected, window, cx);
        select.set_label("Select an editor", cx);
        select
    });
    let subscription = cx.subscribe(&select, |this, _, event: &SelectEvent, cx| {
        let SelectEvent::Changed(index) = *event;
        this.selection.select_index(index);
        cx.notify();
    });
    (select, subscription)
}

impl OpenWithExternalEditorDialog {
    pub(crate) fn new(
        popup: Popup,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let selection = OpenWithSelection::loading();
        let (select, select_changes) = editor_select(&selection, window, cx);
        let form =
            cx.new(|cx| CustomIntegrationForm::new(FORM_ID, "", TARGET_PATH_ARGUMENT, window, cx));
        let form_changes = cx.subscribe(&form, |this, _, event: &CustomIntegrationEvent, cx| {
            match event.clone() {
                CustomIntegrationEvent::PathChanged(path) => this.custom_path = Some(path),
                CustomIntegrationEvent::ArgumentsChanged(arguments) => {
                    this.custom_arguments = arguments;
                }
            }
            cx.notify();
        });
        let dialog = Self {
            shell: DialogShell::new(popup, cx),
            path,
            selection,
            select,
            form,
            custom_path: None,
            custom_arguments: TARGET_PATH_ARGUMENT.to_owned(),
            subscriptions: vec![select_changes, form_changes],
        };
        Self::load_editors(window, cx);
        dialog
    }

    fn load_editors(window: &mut Window, cx: &mut Context<'_, Self>) {
        let detection = Integrations::global(cx)
            .update(cx, |integrations, cx| integrations.detected_editors(cx));
        cx.spawn_in(window, async move |this, cx| {
            let editors = detection.await;
            this.update_in(cx, |this, window, cx| {
                let names = editors.iter().map(|found| found.editor.clone()).collect();
                this.selection = OpenWithSelection::detected(names);
                let (select, subscription) = editor_select(&this.selection, window, cx);
                this.select = select;
                this.subscriptions.push(subscription);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn submit(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(choice) = self
            .selection
            .choice(self.custom_path.as_ref(), &self.custom_arguments)
        else {
            return;
        };
        let path = self.path.clone();
        Integrations::global(cx).update(cx, |integrations, cx| {
            integrations.open_with_editor(path, choice, cx);
        });
        self.shell.dismiss(cx);
    }
}

impl PopupDialog for OpenWithExternalEditorDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.selection.is_custom() {
            self.form.update(cx, |form, cx| form.focus(window, cx));
        }
    }
}

impl Render for OpenWithExternalEditorDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let can_open = self
            .selection
            .choice(self.custom_path.as_ref(), &self.custom_arguments)
            .is_some();
        let footer = OkCancelButtonGroup::new()
            .ok_text("Open")
            .ok_availability(enabled_when(can_open))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx)))
            .on_cancel(self.shell.cancellation());
        self.shell
            .dialog("open-with-external-editor", "Open with…")
            .on_submit(action(cx, Self::submit))
            .child(self.select.clone())
            .when(self.selection.is_custom(), |dialog| {
                dialog.child(self.form.clone())
            })
            .footer(footer)
    }
}
