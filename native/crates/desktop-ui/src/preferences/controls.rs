use desktop_kit::{Select, SelectEvent};
use desktop_state::{
    DATE_FORMATS, FormatOption, HookShell, NUMBER_FORMATS, NumberFormat, Preferences, TAB_SIZES,
    TIME_FORMATS,
};
use gpui_kit::{AppContext, Context, Entity, SharedString, Subscription, Window};

use super::dialog::PreferencesDialog;

type ChangeHandler = fn(&mut PreferencesDialog, usize, &mut Context<'_, PreferencesDialog>);

const DEFAULT_TAB_SIZE_SUFFIX: &str = " (default)";

#[derive(Clone, Copy)]
pub(super) enum SelectLabel {
    Visible(&'static str),
    Hidden(&'static str),
}

pub(super) struct Controls {
    pub(super) editor: Entity<Select>,
    pub(super) shell: Entity<Select>,
    pub(super) formats: FormatSelects,
}

pub(super) fn select(
    options: Vec<String>,
    selected: Option<usize>,
    label: SelectLabel,
    window: &mut Window,
    cx: &mut Context<'_, PreferencesDialog>,
) -> Entity<Select> {
    let options = options.into_iter().map(SharedString::from).collect();
    cx.new(|cx| {
        let mut select = Select::new(options, selected, window, cx);
        match label {
            SelectLabel::Visible(label) => select.set_label(label, cx),
            SelectLabel::Hidden(label) => select.set_accessibility_label(label, cx),
        }
        select
    })
}

pub(super) fn on_change(
    select: &Entity<Select>,
    handler: ChangeHandler,
    cx: &mut Context<'_, PreferencesDialog>,
) -> Subscription {
    cx.subscribe(select, move |this, _, event: &SelectEvent, cx| {
        let SelectEvent::Changed(index) = *event;
        handler(this, index, cx);
        cx.notify();
    })
}

fn tab_size_label(size: u8) -> String {
    if size == desktop_state::DEFAULT_TAB_SIZE {
        format!("{size}{DEFAULT_TAB_SIZE_SUFFIX}")
    } else {
        size.to_string()
    }
}

fn position<T>(items: &[T], matches: impl Fn(&T) -> bool) -> Option<usize> {
    items.iter().position(matches)
}

pub(super) struct FormatSelects {
    pub(super) date_format: Entity<Select>,
    pub(super) time_format: Entity<Select>,
    pub(super) number_format: Entity<Select>,
    pub(super) tab_size: Entity<Select>,
    pub(super) hook_shell: Entity<Select>,
}

pub(super) fn format_selects(
    preferences: &Preferences,
    window: &mut Window,
    cx: &mut Context<'_, PreferencesDialog>,
) -> FormatSelects {
    let formatting = preferences.formatting;
    let dates = DATE_FORMATS.iter().map(FormatOption::label).collect();
    let times = TIME_FORMATS.iter().map(FormatOption::label).collect();
    let numbers = NUMBER_FORMATS.iter().map(NumberFormat::example).collect();
    let sizes = TAB_SIZES.iter().copied().map(tab_size_label).collect();
    let shells = HookShell::ALL
        .iter()
        .map(|shell| shell.label().to_owned())
        .collect();
    let date = position(&DATE_FORMATS, |format| {
        format.pattern == formatting.date_format
    });
    let time = position(&TIME_FORMATS, |format| {
        format.pattern == formatting.time_format
    });
    let number = position(&NUMBER_FORMATS, |format| {
        format.key == formatting.number_format
    });
    let size = position(&TAB_SIZES, |size| *size == preferences.appearance.tab_size);
    let shell = position(&HookShell::ALL, |shell| *shell == preferences.hooks.shell);
    let mut visible = |options, selected, label| {
        select(options, selected, SelectLabel::Visible(label), window, cx)
    };
    FormatSelects {
        date_format: visible(dates, date, "Date format"),
        time_format: visible(times, time, "Time format"),
        number_format: visible(numbers, number, "Number format"),
        tab_size: visible(sizes, size, "Diff tab size"),
        hook_shell: visible(shells, shell, "Shell to use when loading environment"),
    }
}

pub(super) fn format_subscriptions(
    selects: &FormatSelects,
    cx: &mut Context<'_, PreferencesDialog>,
) -> Vec<Subscription> {
    vec![
        on_change(
            &selects.date_format,
            PreferencesDialog::select_date_format,
            cx,
        ),
        on_change(
            &selects.time_format,
            PreferencesDialog::select_time_format,
            cx,
        ),
        on_change(
            &selects.number_format,
            PreferencesDialog::select_number_format,
            cx,
        ),
        on_change(&selects.tab_size, PreferencesDialog::select_tab_size, cx),
        on_change(
            &selects.hook_shell,
            PreferencesDialog::select_hook_shell,
            cx,
        ),
    ]
}

impl PreferencesDialog {
    pub(super) fn select_date_format(&mut self, index: usize, _cx: &mut Context<'_, Self>) {
        if let Some(format) = DATE_FORMATS.get(index) {
            self.draft.formatting.date_format = format.pattern;
        }
    }

    pub(super) fn select_time_format(&mut self, index: usize, _cx: &mut Context<'_, Self>) {
        if let Some(format) = TIME_FORMATS.get(index) {
            self.draft.formatting.time_format = format.pattern;
        }
    }

    pub(super) fn select_number_format(&mut self, index: usize, _cx: &mut Context<'_, Self>) {
        if let Some(format) = NUMBER_FORMATS.get(index) {
            self.draft.formatting.number_format = format.key;
        }
    }

    pub(super) fn select_tab_size(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        if let Some(size) = TAB_SIZES.get(index) {
            self.draft.appearance.tab_size = *size;
            self.preview_appearance(cx);
        }
    }

    pub(super) fn select_hook_shell(&mut self, index: usize, _cx: &mut Context<'_, Self>) {
        if let Some(shell) = HookShell::ALL.get(index) {
            self.draft.hooks.shell = *shell;
        }
    }
}
